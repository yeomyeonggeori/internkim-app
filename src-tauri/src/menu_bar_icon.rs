use objc2::{rc::Retained, AnyThread};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSBitmapFormat, NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage, NSStatusBarButton,
};
use objc2_foundation::{NSArray, NSSize};
use serde::Deserialize;
use std::{cell::RefCell, ptr};
use tauri::{image::Image, include_image, App, Listener, Runtime, Window, WindowEvent};

pub const ICON_EVENT: &str = "menu-bar://icon";
const GLYPH: Image<'_> = include_image!("plugins/desktop-control/icons/menu-bar.png");
const PIXELS_PER_POINT: f64 = 2.0;
const MARK_OVERHANG: f64 = 4.0;
const CUT_OUT_WIDTH: f64 = 1.0;
const UNREAD_DIAMETER: f64 = 8.0;
const UNREAD_COLOUR: [u8; 3] = [0x0E, 0x58, 0xB4];
const CHANNELS: usize = 4;
const BITS_PER_SAMPLE: isize = 8;

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub has_unread: bool,
}

impl Status {
    pub fn is_template(&self) -> bool {
        !self.has_unread
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    Black,
    White,
}

impl Ink {
    pub fn for_status(status: &Status, menu_bar_is_dark: bool) -> Self {
        if status.is_template() || !menu_bar_is_dark {
            return Ink::Black;
        }
        Ink::White
    }

    fn rgb(self) -> [u8; 3] {
        match self {
            Ink::Black => [0, 0, 0],
            Ink::White => [0xFF, 0xFF, 0xFF],
        }
    }
}

pub fn draw(status: &Status, ink: Ink) -> Image<'static> {
    let mut canvas = Canvas::with_glyph(&GLYPH, ink);
    if status.has_unread {
        let dot = unread_dot(canvas.width);
        canvas.cut_out(&dot.widened(points(CUT_OUT_WIDTH)));
        canvas.paint(&dot, UNREAD_COLOUR, 1.0);
    }
    canvas.into_image()
}

fn points(value: f64) -> f64 {
    value * PIXELS_PER_POINT
}

fn unread_dot(width: u32) -> Circle {
    let radius = points(UNREAD_DIAMETER) / 2.0;
    Circle {
        centre_x: f64::from(width) - radius,
        centre_y: radius,
        radius,
    }
}

struct Circle {
    centre_x: f64,
    centre_y: f64,
    radius: f64,
}

impl Circle {
    fn widened(&self, by: f64) -> Circle {
        Circle {
            radius: self.radius + by,
            ..*self
        }
    }

    fn coverage(&self, x: u32, y: u32) -> f64 {
        let distance =
            (f64::from(x) + 0.5 - self.centre_x).hypot(f64::from(y) + 0.5 - self.centre_y);
        (self.radius + 0.5 - distance).clamp(0.0, 1.0)
    }
}

struct Canvas {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Canvas {
    fn with_glyph(glyph: &Image<'_>, ink: Ink) -> Self {
        let width = glyph.width() + points(MARK_OVERHANG) as u32;
        let height = glyph.height();
        let mut rgba = vec![0; width as usize * height as usize * CHANNELS];
        let [red, green, blue] = ink.rgb();
        for (index, [_, _, _, alpha]) in glyph.rgba().as_chunks::<CHANNELS>().0.iter().enumerate() {
            let x = index % glyph.width() as usize;
            let y = index / glyph.width() as usize;
            let start = (y * width as usize + x) * CHANNELS;
            rgba[start..start + CHANNELS].copy_from_slice(&[red, green, blue, *alpha]);
        }
        Self {
            width,
            height,
            rgba,
        }
    }

    fn pixels(&self) -> impl Iterator<Item = (u32, u32, usize)> + '_ {
        (0..self.height).flat_map(move |y| {
            (0..self.width).map(move |x| (x, y, (y * self.width + x) as usize * CHANNELS))
        })
    }

    fn cut_out(&mut self, circle: &Circle) {
        let alphas: Vec<(usize, f64)> = self
            .pixels()
            .map(|(x, y, start)| (start + 3, circle.coverage(x, y)))
            .collect();
        for (alpha_index, coverage) in alphas {
            let kept = f64::from(self.rgba[alpha_index]) * (1.0 - coverage);
            self.rgba[alpha_index] = kept.round() as u8;
        }
    }

    fn paint(&mut self, circle: &Circle, rgb: [u8; 3], opacity: f64) {
        let coverages: Vec<(usize, f64)> = self
            .pixels()
            .map(|(x, y, start)| (start, circle.coverage(x, y) * opacity))
            .collect();
        for (start, alpha) in coverages {
            blend_over(&mut self.rgba[start..start + CHANNELS], rgb, alpha);
        }
    }

    fn into_image(self) -> Image<'static> {
        Image::new_owned(self.rgba, self.width, self.height)
    }
}

fn blend_over(pixel: &mut [u8], rgb: [u8; 3], alpha: f64) {
    if alpha <= 0.0 {
        return;
    }
    let below = f64::from(pixel[3]) / 255.0;
    let combined = alpha + below * (1.0 - alpha);
    for channel in 0..3 {
        let mixed = (f64::from(rgb[channel]) * alpha
            + f64::from(pixel[channel]) * below * (1.0 - alpha))
            / combined;
        pixel[channel] = mixed.round() as u8;
    }
    pixel[3] = (combined * 255.0).round() as u8;
}

struct MenuBarIcon {
    button: Retained<NSStatusBarButton>,
    status: Status,
    drawn: Option<(Status, Ink)>,
}

impl MenuBarIcon {
    fn redraw(&mut self) {
        let ink = Ink::for_status(&self.status, is_dark(&self.button.effectiveAppearance()));
        if self.drawn == Some((self.status, ink)) {
            return;
        }
        let Some(image) = native_image_of(&draw(&self.status, ink)) else {
            return eprintln!("the menu bar icon could not be drawn");
        };
        image.setTemplate(self.status.is_template());
        self.button.setImage(Some(&image));
        self.drawn = Some((self.status, ink));
    }

    fn replace_status(&mut self, status: Status) {
        if self.status == status {
            return;
        }
        self.status = status;
        self.redraw();
    }
}

thread_local! {
    static MENU_BAR_ICON: RefCell<Option<MenuBarIcon>> = const { RefCell::new(None) };
}

pub fn install(button: Retained<NSStatusBarButton>) {
    let mut icon = MenuBarIcon {
        button,
        status: Status::default(),
        drawn: None,
    };
    icon.redraw();
    MENU_BAR_ICON.with_borrow_mut(|slot| *slot = Some(icon));
}

pub fn follow_the_page<R: Runtime>(app: &App<R>) {
    let handle = app.handle().clone();
    app.listen_any(ICON_EVENT, move |event| {
        let Ok(status) = serde_json::from_str::<Status>(event.payload()) else {
            return eprintln!(
                "the page sent a menu bar icon the menu bar cannot read: {}",
                event.payload()
            );
        };
        let shown = handle.run_on_main_thread(move || show(status));
        if let Err(error) = shown {
            eprintln!("the menu bar icon kept its old marks: {error}");
        }
    });
}

pub fn redraw_on_appearance_change<R: Runtime>(_window: &Window<R>, event: &WindowEvent) {
    if !matches!(event, WindowEvent::ThemeChanged(_)) {
        return;
    }
    with_icon(MenuBarIcon::redraw);
}

fn show(status: Status) {
    with_icon(|icon| icon.replace_status(status));
}

fn with_icon(change: impl FnOnce(&mut MenuBarIcon)) {
    MENU_BAR_ICON.with_borrow_mut(|slot| {
        if let Some(icon) = slot {
            change(icon);
        }
    });
}

fn is_dark(appearance: &NSAppearance) -> bool {
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    let candidates = NSArray::from_slice(&[light, dark]);
    appearance
        .bestMatchFromAppearancesWithNames(&candidates)
        .is_some_and(|best| &*best == dark)
}

fn native_image_of(picture: &Image<'_>) -> Option<Retained<NSImage>> {
    let width = isize::try_from(picture.width()).ok()?;
    let height = isize::try_from(picture.height()).ok()?;
    let bytes_per_row = width * CHANNELS as isize;
    let representation = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            ptr::null_mut(),
            width,
            height,
            BITS_PER_SAMPLE,
            CHANNELS as isize,
            true,
            false,
            NSDeviceRGBColorSpace,
            NSBitmapFormat::AlphaNonpremultiplied,
            bytes_per_row,
            BITS_PER_SAMPLE * CHANNELS as isize,
        )
    }?;
    let destination = representation.bitmapData();
    if destination.is_null() {
        return None;
    }
    let pixels = picture.rgba();
    unsafe { ptr::copy_nonoverlapping(pixels.as_ptr(), destination, pixels.len()) };
    let size = NSSize::new(
        f64::from(picture.width()) / PIXELS_PER_POINT,
        f64::from(picture.height()) / PIXELS_PER_POINT,
    );
    representation.setSize(size);
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(&representation);
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNREAD_CENTRE: (u32, u32) = (35, 7);
    const UNREAD_RING: (u32, u32) = (26, 7);

    fn pixel(image: &Image<'_>, (x, y): (u32, u32)) -> [u8; 4] {
        let start = (y * image.width() + x) as usize * CHANNELS;
        let mut found = [0; 4];
        found.copy_from_slice(&image.rgba()[start..start + CHANNELS]);
        found
    }

    fn glyph_alpha((x, y): (u32, u32)) -> u8 {
        GLYPH.rgba()[(y * GLYPH.width() + x) as usize * CHANNELS + 3]
    }

    fn status(has_unread: bool) -> Status {
        Status { has_unread }
    }

    #[test]
    fn the_page_sends_camel_case_fields_and_an_older_page_may_still_say_it_is_working() {
        let sent: Status = serde_json::from_str(r#"{"hasUnread":true}"#).unwrap();
        assert_eq!(sent, status(true));
        let older: Status =
            serde_json::from_str(r#"{"hasUnread":false,"isWorking":true}"#).unwrap();
        assert_eq!(older, status(false));
    }

    #[test]
    fn nothing_to_show_is_a_plain_template() {
        assert!(status(false).is_template());
    }

    #[test]
    fn unread_needs_colour_so_it_is_not_a_template() {
        assert!(!status(true).is_template());
    }

    #[test]
    fn both_looks_have_the_same_size_so_the_item_never_jumps() {
        for each in [status(false), status(true)] {
            let image = draw(&each, Ink::Black);
            assert_eq!((image.width(), image.height()), (44, 36));
        }
    }

    #[test]
    fn the_glyph_is_eighteen_points_high() {
        assert_eq!(f64::from(GLYPH.height()), points(18.0));
    }

    #[test]
    fn a_plain_icon_is_the_glyph_and_nothing_beside_it() {
        let image = draw(&status(false), Ink::Black);
        assert!(glyph_alpha(UNREAD_RING) > 128);
        assert_eq!(
            pixel(&image, UNREAD_RING),
            [0, 0, 0, glyph_alpha(UNREAD_RING)]
        );
        let overhang_is_empty = (GLYPH.width()..image.width())
            .flat_map(|x| (0..image.height()).map(move |y| (x, y)))
            .all(|at| pixel(&image, at)[3] == 0);
        assert!(overhang_is_empty);
    }

    #[test]
    fn unread_is_a_blue_dot_cut_out_of_the_glyph() {
        let image = draw(&status(true), Ink::Black);
        assert_eq!(pixel(&image, UNREAD_CENTRE), [0x0E, 0x58, 0xB4, 255]);
        assert!(pixel(&image, UNREAD_RING)[3] < 8);
    }

    #[test]
    fn a_coloured_icon_takes_white_ink_on_a_dark_menu_bar() {
        let coloured = status(true);
        assert_eq!(Ink::for_status(&coloured, true), Ink::White);
        assert_eq!(Ink::for_status(&coloured, false), Ink::Black);
        let image = draw(&coloured, Ink::White);
        let inked = (5, 14);
        assert_eq!(pixel(&image, inked), [255, 255, 255, glyph_alpha(inked)]);
    }

    #[test]
    fn a_template_is_always_drawn_in_black() {
        assert_eq!(Ink::for_status(&status(false), true), Ink::Black);
    }
}
