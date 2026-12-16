use crate::motion::{shake_offset, Tween};
use crate::voice_composer::Button;
use objc2::{
    define_class, msg_send, rc::Retained, runtime::NSObject, DefinedClass, MainThreadMarker,
    MainThreadOnly,
};
use objc2_app_kit::{NSBezierPath, NSColor, NSEvent, NSImage, NSImageView, NSResponder, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::{
    cell::Cell,
    mem::discriminant,
    time::{Duration, Instant},
};

pub const SIDE: f64 = 44.0;
const CIRCLE_RADIUS: f64 = 16.0;
const SYMBOL_SIDE: f64 = 16.0;
const SYMBOL_START_SCALE: f64 = 0.8;
const RING_WIDTH: f64 = 2.5;
const TRACK_OPACITY: f64 = 0.15;
const DISABLED_OPACITY: f64 = 0.12;
const LEVEL_RING_OPACITY: f64 = 0.35;
const LEVEL_RING_GAP: f64 = 1.5;
const LEVEL_RING_REACH: f64 = 5.0;
const SHAKE_AMPLITUDE: f64 = 4.0;
const SWAP: Duration = Duration::from_millis(140);
const PROGRESS: Duration = Duration::from_millis(250);
const SHAKE: Duration = Duration::from_millis(320);
const SECONDS_PER_TURN: f64 = 1.0;

pub struct ButtonState {
    look: Cell<Button>,
    previous: Cell<Button>,
    swap: Cell<Tween>,
    progress: Cell<Tween>,
    level: Cell<f64>,
    turning_since: Cell<Instant>,
    shaking_since: Cell<Option<Instant>>,
    resting_x: f64,
    reduces_motion: bool,
    symbol: Retained<NSImageView>,
    press: Box<dyn Fn()>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimComposerButton"]
    #[ivars = ButtonState]
    pub struct CircleButton;

    impl CircleButton {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw(Instant::now());
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            (self.ivars().press)();
        }
    }
);

impl CircleButton {
    pub fn new(
        mtm: MainThreadMarker,
        origin: NSPoint,
        reduces_motion: bool,
        press: impl Fn() + 'static,
    ) -> Retained<Self> {
        let symbol = NSImageView::new(mtm);
        let this = Self::alloc(mtm).set_ivars(ButtonState {
            look: Cell::new(Button::Disabled),
            previous: Cell::new(Button::Disabled),
            swap: Cell::new(Tween::settled(1.0)),
            progress: Cell::new(Tween::settled(0.0)),
            level: Cell::new(0.0),
            turning_since: Cell::new(Instant::now()),
            shaking_since: Cell::new(None),
            resting_x: origin.x,
            reduces_motion,
            symbol: symbol.clone(),
            press: Box::new(press),
        });
        let frame = NSRect::new(origin, NSSize::new(SIDE, SIDE));
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.addSubview(&symbol);
        view.show(Button::Disabled, Instant::now());
        view
    }

    pub fn show(&self, look: Button, now: Instant) {
        let state = self.ivars();
        if let Button::Preparing(fraction) = look {
            state
                .progress
                .set(state.progress.get().toward(fraction, PROGRESS, now));
        }
        let current = state.look.get();
        state.look.set(look);
        if discriminant(&current) == discriminant(&look) {
            return self.setNeedsDisplay(true);
        }
        state.previous.set(current);
        state.swap.set(Tween::settled(0.0).toward(1.0, SWAP, now));
        if look == Button::Waiting {
            state.turning_since.set(now);
        }
        if look == Button::Failed && !state.reduces_motion {
            state.shaking_since.set(Some(now));
        }
        let (name, tint) = symbol_of(look);
        let image = name.and_then(|name| {
            NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(name),
                None,
            )
        });
        state.symbol.setImage(image.as_deref());
        state.symbol.setContentTintColor(Some(&tint));
        self.place_symbol(now);
        self.setNeedsDisplay(true);
    }

    pub fn hear(&self, level: f64) {
        self.ivars().level.set(level);
    }

    pub fn advance(&self, now: Instant) -> bool {
        self.place_symbol(now);
        let is_shaking = self.place_while_shaking(now);
        self.setNeedsDisplay(true);
        let state = self.ivars();
        let keeps_moving = matches!(state.look.get(), Button::Waiting | Button::Stop);
        keeps_moving
            || is_shaking
            || state.swap.get().is_moving(now)
            || state.progress.get().is_moving(now)
    }

    fn place_symbol(&self, now: Instant) {
        let state = self.ivars();
        let shown = state.swap.get().value(now);
        let scale = if state.reduces_motion {
            1.0
        } else {
            SYMBOL_START_SCALE + (1.0 - SYMBOL_START_SCALE) * shown
        };
        let side = SYMBOL_SIDE * scale;
        let corner = (SIDE - side) / 2.0;
        state.symbol.setFrame(NSRect::new(
            NSPoint::new(corner, corner),
            NSSize::new(side, side),
        ));
        state.symbol.setAlphaValue(shown);
    }

    fn place_while_shaking(&self, now: Instant) -> bool {
        let state = self.ivars();
        let Some(since) = state.shaking_since.get() else {
            return false;
        };
        let progress = now.saturating_duration_since(since).as_secs_f64() / SHAKE.as_secs_f64();
        let offset = shake_offset(progress, SHAKE_AMPLITUDE);
        let origin = self.frame().origin;
        self.setFrameOrigin(NSPoint::new(state.resting_x + offset, origin.y));
        if progress >= 1.0 {
            state.shaking_since.set(None);
        }
        progress < 1.0
    }

    fn draw(&self, now: Instant) {
        let state = self.ivars();
        let center = NSPoint::new(SIDE / 2.0, SIDE / 2.0);
        let shown = state.swap.get().value(now);
        if let Some((color, opacity)) = fill_of(state.previous.get()) {
            fill_circle(center, &color, opacity * (1.0 - shown));
        }
        if let Some((color, opacity)) = fill_of(state.look.get()) {
            fill_circle(center, &color, opacity * shown);
        }
        match state.look.get() {
            Button::Preparing(_) => {
                stroke_arc(
                    center,
                    CIRCLE_RADIUS,
                    0.0,
                    360.0,
                    &NSColor::labelColor(),
                    TRACK_OPACITY * shown,
                );
                let sweep = state.progress.get().value(now) * 360.0;
                stroke_arc(
                    center,
                    CIRCLE_RADIUS,
                    0.0,
                    sweep,
                    &NSColor::labelColor(),
                    shown,
                );
            }
            Button::Waiting => {
                stroke_arc(
                    center,
                    CIRCLE_RADIUS,
                    0.0,
                    360.0,
                    &NSColor::labelColor(),
                    TRACK_OPACITY * shown,
                );
                let turned = now
                    .saturating_duration_since(state.turning_since.get())
                    .as_secs_f64();
                let start = (turned / SECONDS_PER_TURN).fract() * 360.0;
                stroke_arc(
                    center,
                    CIRCLE_RADIUS,
                    start,
                    100.0,
                    &NSColor::labelColor(),
                    shown,
                );
            }
            Button::Stop if !state.reduces_motion => {
                let radius = CIRCLE_RADIUS + LEVEL_RING_GAP + state.level.get() * LEVEL_RING_REACH;
                stroke_arc(
                    center,
                    radius,
                    0.0,
                    360.0,
                    &NSColor::systemRedColor(),
                    LEVEL_RING_OPACITY * shown,
                );
            }
            _ => {}
        }
    }
}

fn symbol_of(look: Button) -> (Option<&'static str>, Retained<NSColor>) {
    match look {
        Button::Microphone => (Some("mic.fill"), NSColor::windowBackgroundColor()),
        Button::Send => (Some("arrow.up"), NSColor::windowBackgroundColor()),
        Button::Stop => (Some("stop.fill"), NSColor::whiteColor()),
        Button::Failed => (Some("exclamationmark"), NSColor::whiteColor()),
        Button::Disabled => (Some("arrow.up"), NSColor::tertiaryLabelColor()),
        Button::Preparing(_) => (Some("mic.fill"), NSColor::tertiaryLabelColor()),
        Button::Waiting => (None, NSColor::labelColor()),
    }
}

fn fill_of(look: Button) -> Option<(Retained<NSColor>, f64)> {
    match look {
        Button::Microphone | Button::Send => Some((NSColor::labelColor(), 1.0)),
        Button::Stop => Some((NSColor::systemRedColor(), 1.0)),
        Button::Failed => Some((NSColor::systemOrangeColor(), 1.0)),
        Button::Disabled => Some((NSColor::labelColor(), DISABLED_OPACITY)),
        Button::Preparing(_) | Button::Waiting => None,
    }
}

fn fill_circle(center: NSPoint, color: &NSColor, opacity: f64) {
    if opacity <= 0.0 {
        return;
    }
    let square = NSRect::new(
        NSPoint::new(center.x - CIRCLE_RADIUS, center.y - CIRCLE_RADIUS),
        NSSize::new(CIRCLE_RADIUS * 2.0, CIRCLE_RADIUS * 2.0),
    );
    color.colorWithAlphaComponent(opacity).setFill();
    NSBezierPath::bezierPathWithOvalInRect(square).fill();
}

fn stroke_arc(
    center: NSPoint,
    radius: f64,
    from_top: f64,
    sweep: f64,
    color: &NSColor,
    opacity: f64,
) {
    if opacity <= 0.0 || sweep <= 0.0 {
        return;
    }
    let path = NSBezierPath::bezierPath();
    let start = 90.0 - from_top;
    path.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(
        center,
        radius,
        start,
        start - sweep.min(360.0),
        true,
    );
    path.setLineWidth(RING_WIDTH);
    color.colorWithAlphaComponent(opacity).setStroke();
    path.stroke();
}
