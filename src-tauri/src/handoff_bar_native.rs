use crate::handoff_bar::{
    front_window_of, origin_over, ListedWindow, Outcome, WindowBounds, Wording, HEIGHT,
};
use crate::menu_bar_native::image_of;
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, NSObjectProtocol},
    sel, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing, NSBackingStoreType, NSBezierPath, NSColor, NSEvent,
    NSFloatingWindowLevel, NSFont, NSFontAttributeName, NSFontWeightMedium,
    NSForegroundColorAttributeName, NSImageView, NSPanel, NSResponder, NSScreen, NSTextField,
    NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes,
    NSSize, NSString, NSTimer,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const FAVICON: &[u8] = include_bytes!("../icons/favicon.png");
const PADDING: f64 = 6.0;
const CAPSULE_HEIGHT: f64 = HEIGHT - PADDING * 2.0;
const FAVICON_SIDE: f64 = CAPSULE_HEIGHT;
const CAPSULE_TEXT_INSET: f64 = 12.0;
const TITLE_GAP: f64 = 8.0;
const BUTTONS_GAP: f64 = 12.0;
const BUTTON_GAP: f64 = 6.0;
const FONT_SIZE: f64 = 12.0;
const PRESSED_OPACITY: f64 = 0.7;
const FOLLOW_INTERVAL: f64 = 0.15;
const SCREEN_TOP_MARGIN: f64 = 12.0;
const ON_SCREEN_ONLY: u32 = 1 << 0;
const EXCLUDING_DESKTOP_ELEMENTS: u32 = 1 << 4;
const NO_WINDOW: u32 = 0;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> *mut NSArray;
}

struct CapsuleState {
    title: Retained<NSAttributedString>,
    fill: Retained<NSColor>,
    is_pressed: Cell<bool>,
    press: Box<dyn Fn()>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimHandoffCapsule"]
    #[ivars = CapsuleState]
    struct Capsule;

    impl Capsule {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {
            self.show_pressed(true);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.show_pressed(false);
            let point = self.convertPoint_fromView(event.locationInWindow(), None);
            if is_inside(point, self.bounds()) {
                (self.ivars().press)();
            }
        }
    }
);

impl Capsule {
    fn new(
        mtm: MainThreadMarker,
        title: &str,
        fill: Retained<NSColor>,
        text_color: &NSColor,
        press: impl Fn() + 'static,
    ) -> Retained<Self> {
        let title = styled(title, text_color);
        let width = title.size().width.ceil() + CAPSULE_TEXT_INSET * 2.0;
        let this = Self::alloc(mtm).set_ivars(CapsuleState {
            title,
            fill,
            is_pressed: Cell::new(false),
            press: Box::new(press),
        });
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, CAPSULE_HEIGHT));
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    fn show_pressed(&self, is_pressed: bool) {
        self.ivars().is_pressed.set(is_pressed);
        self.setNeedsDisplay(true);
    }

    fn draw(&self) {
        let state = self.ivars();
        let bounds = self.bounds();
        let radius = bounds.size.height / 2.0;
        let opacity = if state.is_pressed.get() {
            PRESSED_OPACITY
        } else {
            1.0
        };
        state
            .fill
            .colorWithAlphaComponent(state.fill.alphaComponent() * opacity)
            .setFill();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bounds, radius, radius).fill();
        let size = state.title.size();
        state.title.drawAtPoint(NSPoint::new(
            ((bounds.size.width - size.width) / 2.0).round(),
            ((bounds.size.height - size.height) / 2.0).round(),
        ));
    }
}

struct FollowerState;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimHandoffBarFollower"]
    #[ivars = FollowerState]
    struct Follower;

    impl Follower {
        #[unsafe(method(follow:))]
        fn follow(&self, _timer: &NSTimer) {
            follow_the_window();
        }
    }

    unsafe impl NSObjectProtocol for Follower {}
);

impl Follower {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(FollowerState);
        unsafe { msg_send![super(this), init] }
    }
}

struct Bar {
    panel: Retained<NSPanel>,
    timer: Option<Retained<NSTimer>>,
    process_id: Option<i32>,
    is_put_away: Cell<bool>,
}

impl Bar {
    fn follow(&self, mtm: MainThreadMarker) {
        let Some(process_id) = self.process_id else {
            return;
        };
        if self.is_put_away.get() {
            return;
        }
        match window_in_front_of(process_id) {
            Some(window) => self.show_over(mtm, window),
            None => self.panel.orderOut(None),
        }
    }

    fn show_over(&self, mtm: MainThreadMarker, window: WindowBounds) {
        let Some(primary) = NSScreen::screens(mtm).firstObject() else {
            return;
        };
        let width = self.panel.frame().size.width;
        let (left, bottom) = origin_over(window, width, primary.frame().size.height);
        self.panel.setFrameOrigin(NSPoint::new(left, bottom));
        if !self.panel.isVisible() {
            self.panel.orderFrontRegardless();
        }
    }
}

thread_local! {
    static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

pub fn show(wording: Wording, process_id: Option<i32>, finish: impl Fn(Outcome) + 'static) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    hide();
    let surface = contents(mtm, wording, Rc::new(finish));
    let size = surface.frame().size;
    let panel = floating_panel(mtm, NSRect::new(NSPoint::new(0.0, 0.0), size));
    panel.setContentView(Some(&surface));
    let timer = process_id.map(|_| follow_every_moment(mtm));
    let bar = Bar {
        panel,
        timer,
        process_id,
        is_put_away: Cell::new(false),
    };
    if process_id.is_none() {
        bar.panel.setFrameOrigin(top_of_the_screen(mtm, size));
        bar.panel.orderFrontRegardless();
    }
    BAR.with_borrow_mut(|slot| *slot = Some(bar));
    follow_the_window();
}

pub fn hide() {
    if let Some(bar) = BAR.with_borrow_mut(Option::take) {
        if let Some(timer) = &bar.timer {
            timer.invalidate();
        }
        bar.panel.orderOut(None);
    }
}

fn put_away() {
    BAR.with_borrow(|slot| {
        if let Some(bar) = slot {
            bar.is_put_away.set(true);
            bar.panel.orderOut(None);
        }
    });
}

fn follow_the_window() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    BAR.with_borrow(|slot| {
        if let Some(bar) = slot {
            bar.follow(mtm);
        }
    });
}

fn follow_every_moment(mtm: MainThreadMarker) -> Retained<NSTimer> {
    let follower = Follower::new(mtm);
    let timer = unsafe {
        NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
            FOLLOW_INTERVAL,
            &follower,
            sel!(follow:),
            None,
            true,
        )
    };
    unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
    timer
}

fn window_in_front_of(process_id: i32) -> Option<WindowBounds> {
    let front = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    if front.processIdentifier() != process_id {
        return None;
    }
    front_window_of(&listed_windows(), process_id)
}

fn listed_windows() -> Vec<ListedWindow> {
    let listed = unsafe {
        CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDING_DESKTOP_ELEMENTS, NO_WINDOW)
    };
    let Some(listed) = (unsafe { Retained::from_raw(listed) }) else {
        return Vec::new();
    };
    (0..listed.count())
        .filter_map(|index| listed_window(&listed.objectAtIndex(index)))
        .collect()
}

fn listed_window(entry: &AnyObject) -> Option<ListedWindow> {
    let bounds = value_in(entry, "kCGWindowBounds")?;
    Some(ListedWindow {
        process_id: number_in(entry, "kCGWindowOwnerPID")? as i32,
        layer: number_in(entry, "kCGWindowLayer")? as i64,
        bounds: WindowBounds {
            left: number_in(&bounds, "X")?,
            top: number_in(&bounds, "Y")?,
            width: number_in(&bounds, "Width")?,
            height: number_in(&bounds, "Height")?,
        },
    })
}

fn value_in(dictionary: &AnyObject, key: &str) -> Option<Retained<AnyObject>> {
    let key = NSString::from_str(key);
    unsafe { msg_send![dictionary, objectForKey: &*key] }
}

fn number_in(dictionary: &AnyObject, key: &str) -> Option<f64> {
    let value = value_in(dictionary, key)?;
    Some(unsafe { msg_send![&*value, doubleValue] })
}

fn floating_panel(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSPanel> {
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let panel: Retained<NSPanel> = unsafe {
        msg_send![
            NSPanel::alloc(mtm),
            initWithContentRect: frame,
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: false
        ]
    };
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(true);
    panel.setLevel(NSFloatingWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    panel.setHidesOnDeactivate(false);
    panel
}

fn contents(
    mtm: MainThreadMarker,
    wording: Wording,
    finish: Rc<dyn Fn(Outcome)>,
) -> Retained<NSVisualEffectView> {
    let favicon = NSImageView::new(mtm);
    favicon.setImage(image_of(FAVICON, FAVICON_SIDE).as_deref());
    favicon.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(FAVICON_SIDE, FAVICON_SIDE),
    ));
    let title = NSTextField::labelWithString(&NSString::from_str(wording.title), mtm);
    title.setFont(Some(&NSFont::systemFontOfSize(FONT_SIZE)));
    title.sizeToFit();
    let stop = Capsule::new(
        mtm,
        wording.stop,
        NSColor::labelColor().colorWithAlphaComponent(0.12),
        &NSColor::labelColor(),
        pressing(&finish, Outcome::Abandoned),
    );
    let done = Capsule::new(
        mtm,
        wording.done,
        agent_blue(),
        &NSColor::whiteColor(),
        pressing(&finish, Outcome::Done),
    );
    let pieces: [(&NSView, f64); 4] = [
        (&favicon, TITLE_GAP),
        (&title, BUTTONS_GAP),
        (&stop, BUTTON_GAP),
        (&done, PADDING),
    ];
    let width = PADDING
        + pieces
            .iter()
            .map(|(piece, gap)| piece.frame().size.width + gap)
            .sum::<f64>();
    let surface = frosted_surface(
        mtm,
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, HEIGHT)),
    );
    let mut left = PADDING;
    for (piece, gap) in pieces {
        let size = piece.frame().size;
        piece.setFrameOrigin(NSPoint::new(left, ((HEIGHT - size.height) / 2.0).round()));
        surface.addSubview(piece);
        left += size.width + gap;
    }
    surface
}

fn pressing(finish: &Rc<dyn Fn(Outcome)>, outcome: Outcome) -> impl Fn() + 'static {
    let finish = Rc::clone(finish);
    move || {
        finish(outcome);
        put_away();
    }
}

fn styled(text: &str, color: &NSColor) -> Retained<NSAttributedString> {
    let font = unsafe { NSFont::systemFontOfSize_weight(FONT_SIZE, NSFontWeightMedium) };
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let values: [&AnyObject; 2] = [&font, color];
    let attributes = NSDictionary::from_slices(&keys, &values);
    unsafe { NSAttributedString::new_with_attributes(&NSString::from_str(text), &attributes) }
}

fn agent_blue() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(14.0 / 255.0, 89.0 / 255.0, 179.0 / 255.0, 1.0)
}

fn top_of_the_screen(mtm: MainThreadMarker, size: NSSize) -> NSPoint {
    let Some(screen) = NSScreen::mainScreen(mtm) else {
        return NSPoint::new(0.0, 0.0);
    };
    let visible = screen.visibleFrame();
    NSPoint::new(
        visible.origin.x + (visible.size.width - size.width) / 2.0,
        visible.origin.y + visible.size.height - size.height - SCREEN_TOP_MARGIN,
    )
}

fn is_inside(point: NSPoint, bounds: NSRect) -> bool {
    point.x >= bounds.origin.x
        && point.y >= bounds.origin.y
        && point.x <= bounds.origin.x + bounds.size.width
        && point.y <= bounds.origin.y + bounds.size.height
}

fn frosted_surface(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSVisualEffectView> {
    let surface = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), frame);
    surface.setMaterial(NSVisualEffectMaterial::HUDWindow);
    surface.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    surface.setState(NSVisualEffectState::Active);
    surface.setWantsLayer(true);
    if let Some(layer) = surface.layer() {
        layer.setCornerRadius(frame.size.height / 2.0);
        layer.setMasksToBounds(true);
    }
    surface
}
