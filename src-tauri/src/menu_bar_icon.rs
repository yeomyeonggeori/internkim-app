use objc2::{
    define_class, msg_send, rc::Retained, runtime::NSObject, sel, AnyThread, MainThreadMarker,
    MainThreadOnly,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSBitmapFormat, NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage, NSStatusBarButton,
    NSWorkspace,
};
use objc2_foundation::{NSArray, NSRunLoop, NSRunLoopCommonModes, NSSize, NSTimer};
use serde::Deserialize;
use std::{cell::RefCell, ptr};
use tauri::{image::Image, include_image, App, Listener, Runtime, Window, WindowEvent};

pub const ICON_EVENT: &str = "menu-bar://icon";
const WORKING_DOT_COUNT: usize = 3;
const GLYPH: Image<'_> = include_image!("plugins/desktop-control/icons/menu-bar.png");
const PIXELS_PER_POINT: f64 = 2.0;
const MARK_OVERHANG: f64 = 4.0;
const CUT_OUT_WIDTH: f64 = 1.0;
const UNREAD_DIAMETER: f64 = 8.0;
const WORKING_DOT_DIAMETER: f64 = 3.0;
const WORKING_DOT_GAP: f64 = 1.5;
const UNREAD_COLOUR: [u8; 3] = [0x0E, 0x58, 0xB4];
const DIMMED_DOT_OPACITY: f64 = 0.35;
const CHANNELS: usize = 4;
const BITS_PER_SAMPLE: isize = 8;
const SECONDS_BETWEEN_FRAMES: f64 = 0.4;

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub has_unread: bool,
    pub is_working: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Look {
    pub has_unread: bool,
    pub working: Option<Working>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Working {
    Pulse { lit_dot: usize },
    Steady,
}

impl Status {
    pub fn look(&self, frame: usize, reduce_motion: bool) -> Look {
        Look {
            has_unread: self.has_unread,
            working: self.working(frame, reduce_motion),
        }
    }

    fn working(&self, frame: usize, reduce_motion: bool) -> Option<Working> {
        if !self.is_working {
            return None;
        }
        if reduce_motion {
            return Some(Working::Steady);
        }
        Some(Working::Pulse {
            lit_dot: frame % WORKING_DOT_COUNT,
        })
    }
}

impl Look {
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
    pub fn for_look(look: &Look, menu_bar_is_dark: bool) -> Self {
        if look.is_template() || !menu_bar_is_dark {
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

pub fn draw(look: &Look, ink: Ink) -> Image<'static> {
    let mut canvas = Canvas::with_glyph(&GLYPH, ink);
    if look.has_unread {
        let dot = unread_dot(canvas.width);
        canvas.cut_out(&dot.widened(points(CUT_OUT_WIDTH)));
        canvas.paint(&dot, UNREAD_COLOUR, 1.0);
    }
    if let Some(working) = look.working {
        let dots = working_dots(canvas.width, canvas.height);
        for dot in &dots {
            canvas.cut_out(&dot.widened(points(CUT_OUT_WIDTH)));
        }
        for (index, dot) in dots.iter().enumerate() {
            canvas.paint(dot, ink.rgb(), opacity_of(working, index));
        }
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

fn working_dots(width: u32, height: u32) -> Vec<Circle> {
    let radius = points(WORKING_DOT_DIAMETER) / 2.0;
    let spacing = points(WORKING_DOT_DIAMETER + WORKING_DOT_GAP);
    let rightmost = f64::from(width) - radius;
    (0..WORKING_DOT_COUNT)
        .map(|index| Circle {
            centre_x: rightmost - spacing * (WORKING_DOT_COUNT - 1 - index) as f64,
            centre_y: f64::from(height) - radius,
            radius,
        })
        .collect()
}

fn opacity_of(working: Working, index: usize) -> f64 {
    match working {
        Working::Pulse { lit_dot } if lit_dot != index => DIMMED_DOT_OPACITY,
        _ => 1.0,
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

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarIconTicker"]
    struct IconTicker;

    impl IconTicker {
        #[unsafe(method(tick:))]
        fn tick(&self, _timer: &NSTimer) {
            advance_a_frame();
        }
    }
);

impl IconTicker {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

struct MenuBarIcon {
    button: Retained<NSStatusBarButton>,
    ticker: Retained<IconTicker>,
    timer: Option<Retained<NSTimer>>,
    status: Status,
    frame: usize,
    drawn: Option<(Look, Ink)>,
}

impl MenuBarIcon {
    fn redraw(&mut self) {
        let look = self.status.look(self.frame, reduces_motion());
        let ink = Ink::for_look(&look, is_dark(&self.button.effectiveAppearance()));
        if self.drawn == Some((look, ink)) {
            return;
        }
        let Some(image) = native_image_of(&draw(&look, ink)) else {
            return eprintln!("the menu bar icon could not be drawn");
        };
        image.setTemplate(look.is_template());
        self.button.setImage(Some(&image));
        self.drawn = Some((look, ink));
    }

    fn replace_status(&mut self, status: Status) {
        if self.status == status {
            return;
        }
        let was_working = self.status.is_working;
        self.status = status;
        if was_working != status.is_working {
            self.frame = 0;
            self.keep_time(status.is_working);
        }
        self.redraw();
    }

    fn keep_time(&mut self, is_working: bool) {
        if let Some(timer) = self.timer.take() {
            timer.invalidate();
        }
        if !is_working {
            return;
        }
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                SECONDS_BETWEEN_FRAMES,
                &self.ticker,
                sel!(tick:),
                None,
                true,
            )
        };
        unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        self.timer = Some(timer);
    }
}

thread_local! {
    static MENU_BAR_ICON: RefCell<Option<MenuBarIcon>> = const { RefCell::new(None) };
}

pub fn install(mtm: MainThreadMarker, button: Retained<NSStatusBarButton>) {
    let mut icon = MenuBarIcon {
        button,
        ticker: IconTicker::new(mtm),
        timer: None,
        status: Status::default(),
        frame: 0,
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

fn advance_a_frame() {
    with_icon(|icon| {
        icon.frame = icon.frame.wrapping_add(1);
        icon.redraw();
    });
}

fn with_icon(change: impl FnOnce(&mut MenuBarIcon)) {
    MENU_BAR_ICON.with_borrow_mut(|slot| {
        if let Some(icon) = slot {
            change(icon);
        }
    });
}

fn reduces_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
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
    const WORKING_CENTRES: [(u32, u32); WORKING_DOT_COUNT] = [(22, 32), (31, 32), (40, 32)];

    fn pixel(image: &Image<'_>, (x, y): (u32, u32)) -> [u8; 4] {
        let start = (y * image.width() + x) as usize * CHANNELS;
        let mut found = [0; 4];
        found.copy_from_slice(&image.rgba()[start..start + CHANNELS]);
        found
    }

    fn glyph_alpha((x, y): (u32, u32)) -> u8 {
        GLYPH.rgba()[(y * GLYPH.width() + x) as usize * CHANNELS + 3]
    }

    fn look(has_unread: bool, working: Option<Working>) -> Look {
        Look {
            has_unread,
            working,
        }
    }

    fn status(has_unread: bool, is_working: bool) -> Status {
        Status {
            has_unread,
            is_working,
        }
    }

    #[test]
    fn the_page_sends_camel_case_fields() {
        let sent: Status = serde_json::from_str(r#"{"hasUnread":true,"isWorking":false}"#).unwrap();
        assert_eq!(sent, status(true, false));
    }

    #[test]
    fn nothing_to_show_is_a_plain_template() {
        let look = status(false, false).look(7, false);
        assert_eq!(look, Look::default());
        assert!(look.is_template());
    }

    #[test]
    fn unread_needs_colour_so_it_is_not_a_template() {
        let look = status(true, false).look(0, false);
        assert!(look.has_unread);
        assert!(!look.is_template());
    }

    #[test]
    fn working_alone_stays_a_template() {
        assert!(status(false, true).look(0, false).is_template());
    }

    #[test]
    fn working_lights_one_dot_after_another() {
        let lit: Vec<Option<Working>> = (0..4)
            .map(|frame| status(false, true).look(frame, false).working)
            .collect();
        assert_eq!(
            lit,
            vec![
                Some(Working::Pulse { lit_dot: 0 }),
                Some(Working::Pulse { lit_dot: 1 }),
                Some(Working::Pulse { lit_dot: 2 }),
                Some(Working::Pulse { lit_dot: 0 }),
            ]
        );
    }

    #[test]
    fn reduce_motion_holds_the_dots_still() {
        assert_eq!(
            status(false, true).look(1, true).working,
            Some(Working::Steady)
        );
    }

    #[test]
    fn every_look_has_the_same_size_so_the_item_never_jumps() {
        let looks = [
            look(false, None),
            look(true, None),
            look(false, Some(Working::Steady)),
            look(true, Some(Working::Pulse { lit_dot: 2 })),
        ];
        for each in looks {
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
        let image = draw(&Look::default(), Ink::Black);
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
        let image = draw(&look(true, None), Ink::Black);
        assert_eq!(pixel(&image, UNREAD_CENTRE), [0x0E, 0x58, 0xB4, 255]);
        assert!(pixel(&image, UNREAD_RING)[3] < 8);
    }

    #[test]
    fn working_lights_one_dot_and_dims_the_others() {
        let image = draw(
            &look(false, Some(Working::Pulse { lit_dot: 1 })),
            Ink::Black,
        );
        let alphas: Vec<u8> = WORKING_CENTRES
            .iter()
            .map(|at| pixel(&image, *at)[3])
            .collect();
        assert_eq!(alphas, vec![89, 255, 89]);
    }

    #[test]
    fn steady_dots_are_all_lit() {
        let image = draw(&look(false, Some(Working::Steady)), Ink::Black);
        for at in WORKING_CENTRES {
            assert_eq!(pixel(&image, at)[3], 255);
        }
    }

    #[test]
    fn no_working_dots_without_work() {
        let image = draw(&look(true, None), Ink::Black);
        assert_eq!(pixel(&image, WORKING_CENTRES[2])[3], 0);
    }

    #[test]
    fn a_coloured_icon_takes_white_ink_on_a_dark_menu_bar() {
        let coloured = look(true, None);
        assert_eq!(Ink::for_look(&coloured, true), Ink::White);
        assert_eq!(Ink::for_look(&coloured, false), Ink::Black);
        let image = draw(&coloured, Ink::White);
        let inked = (5, 14);
        assert_eq!(pixel(&image, inked), [255, 255, 255, glyph_alpha(inked)]);
    }

    #[test]
    fn a_template_is_always_drawn_in_black() {
        assert_eq!(
            Ink::for_look(&look(false, Some(Working::Steady)), true),
            Ink::Black
        );
    }
}
