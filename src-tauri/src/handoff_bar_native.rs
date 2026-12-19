use crate::handoff_bar::{origin_over, Outcome, Wording, HEIGHT};
use crate::voice_composer_native::frosted_surface;
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, NSObjectProtocol, Sel},
    sel, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSControlSize, NSFloatingWindowLevel, NSFont, NSImage,
    NSImageView, NSPanel, NSScreen, NSTextField, NSView, NSVisualEffectView,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;
use tauri_plugin_desktop_control::WindowBounds;

const LEADING_INSET: f64 = 12.0;
const TRAILING_INSET: f64 = 4.0;
const GAP: f64 = 8.0;
const DOT_SIDE: f64 = 8.0;
const SCREEN_TOP_MARGIN: f64 = 12.0;
const FONT_SIZE: f64 = 12.0;

struct BarTargetState {
    finish: Box<dyn Fn(Outcome)>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimHandoffBarTarget"]
    #[ivars = BarTargetState]
    struct BarTarget;

    impl BarTarget {
        #[unsafe(method(done:))]
        fn done(&self, _sender: Option<&AnyObject>) {
            self.press(Outcome::Done);
        }

        #[unsafe(method(stop:))]
        fn stop(&self, _sender: Option<&AnyObject>) {
            self.press(Outcome::Abandoned);
        }
    }

    unsafe impl NSObjectProtocol for BarTarget {}
);

impl BarTarget {
    fn new(mtm: MainThreadMarker, finish: impl Fn(Outcome) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(BarTargetState {
            finish: Box::new(finish),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn press(&self, outcome: Outcome) {
        (self.ivars().finish)(outcome);
        put_away();
    }
}

struct Bar {
    panel: Retained<NSPanel>,
    _target: Retained<BarTarget>,
}

thread_local! {
    static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

pub fn show(wording: Wording, window: Option<WindowBounds>, finish: impl Fn(Outcome) + 'static) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    hide();
    let target = BarTarget::new(mtm, finish);
    let surface = contents(mtm, wording, &target);
    let size = surface.frame().size;
    let panel = floating_panel(mtm, NSRect::new(placed(mtm, window, size), size));
    panel.setContentView(Some(&surface));
    panel.orderFrontRegardless();
    BAR.with_borrow_mut(|slot| {
        *slot = Some(Bar {
            panel,
            _target: target,
        })
    });
}

pub fn hide() {
    if let Some(bar) = BAR.with_borrow_mut(Option::take) {
        bar.panel.orderOut(None);
    }
}

fn put_away() {
    BAR.with_borrow(|slot| {
        if let Some(bar) = slot {
            bar.panel.orderOut(None);
        }
    });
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
    target: &BarTarget,
) -> Retained<NSVisualEffectView> {
    let dot = agent_dot(mtm);
    let label = NSTextField::labelWithString(&NSString::from_str(wording.title), mtm);
    label.setFont(Some(&NSFont::systemFontOfSize(FONT_SIZE)));
    label.sizeToFit();
    let stop = button(mtm, wording.stop, target, sel!(stop:));
    let done = button(mtm, wording.done, target, sel!(done:));
    done.setBezelColor(Some(&agent_blue()));
    let pieces: [&NSView; 4] = [&dot, &label, &stop, &done];
    let width = LEADING_INSET
        + pieces
            .iter()
            .map(|piece| piece.frame().size.width)
            .sum::<f64>()
        + GAP * 3.0
        + TRAILING_INSET;
    let surface = frosted_surface(
        mtm,
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, HEIGHT)),
    );
    let mut left = LEADING_INSET;
    for piece in pieces {
        let size = piece.frame().size;
        piece.setFrameOrigin(NSPoint::new(left, ((HEIGHT - size.height) / 2.0).round()));
        surface.addSubview(piece);
        left += size.width + GAP;
    }
    surface
}

fn agent_dot(mtm: MainThreadMarker) -> Retained<NSImageView> {
    let dot = NSImageView::new(mtm);
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str("circle.fill"),
        None,
    );
    dot.setImage(image.as_deref());
    dot.setContentTintColor(Some(&agent_blue()));
    dot.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(DOT_SIDE, DOT_SIDE),
    ));
    dot
}

fn button(
    mtm: MainThreadMarker,
    title: &str,
    target: &BarTarget,
    action: Sel,
) -> Retained<NSButton> {
    let button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(action),
            mtm,
        )
    };
    button.setControlSize(NSControlSize::Small);
    button.setFont(Some(&NSFont::systemFontOfSize(FONT_SIZE)));
    button.sizeToFit();
    button
}

fn agent_blue() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(14.0 / 255.0, 89.0 / 255.0, 179.0 / 255.0, 1.0)
}

fn placed(mtm: MainThreadMarker, window: Option<WindowBounds>, size: NSSize) -> NSPoint {
    let screens = NSScreen::screens(mtm);
    let Some(primary) = screens.firstObject() else {
        return NSPoint::new(0.0, 0.0);
    };
    if let Some(window) = window {
        let (left, bottom) = origin_over(window, size.width, primary.frame().size.height);
        return NSPoint::new(left, bottom);
    }
    let visible = NSScreen::mainScreen(mtm).unwrap_or(primary).visibleFrame();
    NSPoint::new(
        visible.origin.x + (visible.size.width - size.width) / 2.0,
        visible.origin.y + visible.size.height - size.height - SCREEN_TOP_MARGIN,
    )
}
