use crate::composer_button::{self, CircleButton};
use crate::motion::{follow, Tween};
use crate::voice_composer::{
    button_for, hand_off_lapsed, Activity, Ask, AskPhase, Button, Recording, Speech, HAND_OFF,
};
use crate::voice_recorder::{Recorder, CONTENT_TYPE};
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel},
    sel, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSColor, NSControlTextEditingDelegate, NSEvent,
    NSFocusRingType, NSFont, NSPanel, NSResponder, NSScreen, NSStatusWindowLevel, NSTextField,
    NSTextFieldDelegate, NSTextView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView, NSWindow, NSWindowCollectionBehavior,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{
    NSNotification, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize, NSString, NSTimer,
};
use objc2_quartz_core::CATransaction;
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

const PANEL_WIDTH: f64 = 440.0;
const PANEL_HEIGHT: f64 = 52.0;
const SCREEN_MARGIN: f64 = 24.0;
const FIELD_INSET: f64 = 20.0;
const FIELD_HEIGHT: f64 = 20.0;
const BUTTON_INSET: f64 = 4.0;
const FRAME_INTERVAL: f64 = 1.0 / 60.0;
const RISE: f64 = 8.0;
const ENTER: Duration = Duration::from_millis(200);
const EXIT: Duration = Duration::from_millis(150);
const LEVEL_RISING_SHARE: f64 = 0.5;
const LEVEL_FALLING_SHARE: f64 = 0.15;
const QUIETEST_DECIBELS: f64 = -50.0;

define_class!(
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimComposerPanel"]
    struct ComposerPanel;

    impl ComposerPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(cancelOperation:))]
        fn cancel_operation(&self, _sender: Option<&AnyObject>) {
            hide();
        }
    }
);

impl ComposerPanel {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let frame = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(PANEL_WIDTH, PANEL_HEIGHT),
        );
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let panel: Retained<Self> = unsafe {
            msg_send![
                Self::alloc(mtm),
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
        panel.setLevel(NSStatusWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Transient,
        );
        panel.setHidesOnDeactivate(false);
        panel
    }
}

struct ComposerTargetState {
    ask: Box<dyn Fn(Ask)>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimComposerTarget"]
    #[ivars = ComposerTargetState]
    struct ComposerTarget;

    impl ComposerTarget {
        #[unsafe(method(frame:))]
        fn frame(&self, _timer: &NSTimer) {
            with_composer(|composer| composer.advance(Instant::now()));
        }

        #[unsafe(method(handOffLapsed:))]
        fn hand_off_lapsed(&self, _timer: &NSTimer) {
            with_composer(|composer| composer.check_the_hand_off(Instant::now()));
        }
    }

    unsafe impl NSObjectProtocol for ComposerTarget {}

    unsafe impl NSControlTextEditingDelegate for ComposerTarget {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, _notification: &NSNotification) {
            with_composer(Composer::refresh);
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn do_command(&self, _control: &AnyObject, _text_view: &NSTextView, command: Sel) -> Bool {
            if command != sel!(insertNewline:) {
                return Bool::NO;
            }
            press();
            Bool::YES
        }
    }

    unsafe impl NSTextFieldDelegate for ComposerTarget {}
);

impl ComposerTarget {
    fn new(mtm: MainThreadMarker, ask: impl Fn(Ask) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ComposerTargetState { ask: Box::new(ask) });
        unsafe { msg_send![super(this), init] }
    }
}

struct Composer {
    mtm: MainThreadMarker,
    panel: Retained<ComposerPanel>,
    field: Retained<NSTextField>,
    button: Retained<CircleButton>,
    target: Retained<ComposerTarget>,
    activity: Cell<Activity>,
    speech: Cell<Speech>,
    takes_asks: Cell<bool>,
    is_wanted: Cell<bool>,
    handed_at: Cell<Option<Instant>>,
    unanswered_text: RefCell<Option<String>>,
    presence: Cell<Tween>,
    resting_origin: Cell<NSPoint>,
    reduces_motion: bool,
    recorder: RefCell<Option<Recorder>>,
    level: Cell<f64>,
    frames: RefCell<Option<Retained<NSTimer>>>,
}

thread_local! {
    static COMPOSER: RefCell<Option<Composer>> = const { RefCell::new(None) };
}

fn with_composer(action: impl FnOnce(&Composer)) {
    COMPOSER.with_borrow(|slot| {
        if let Some(composer) = slot {
            action(composer);
        }
    });
}

pub fn install(mtm: MainThreadMarker, placeholder: &str, ask: impl Fn(Ask) + 'static) {
    let reduces_motion = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
    let panel = ComposerPanel::new(mtm);
    let target = ComposerTarget::new(mtm, ask);
    let surface = frosted_surface(mtm);
    let field = text_field(mtm, placeholder, &target);
    surface.addSubview(&field);
    let button_origin = NSPoint::new(
        PANEL_WIDTH - BUTTON_INSET - composer_button::SIDE,
        (PANEL_HEIGHT - composer_button::SIDE) / 2.0,
    );
    let button = CircleButton::new(mtm, button_origin, reduces_motion, press);
    surface.addSubview(&button);
    panel.setContentView(Some(&surface));
    let composer = Composer {
        mtm,
        panel,
        field,
        button,
        target,
        activity: Cell::new(Activity::Idle),
        speech: Cell::new(Speech::Unavailable),
        takes_asks: Cell::new(false),
        is_wanted: Cell::new(false),
        handed_at: Cell::new(None),
        unanswered_text: RefCell::new(None),
        presence: Cell::new(Tween::settled(0.0)),
        resting_origin: Cell::new(NSPoint::new(0.0, 0.0)),
        reduces_motion,
        recorder: RefCell::new(None),
        level: Cell::new(0.0),
        frames: RefCell::new(None),
    };
    composer.refresh();
    COMPOSER.with_borrow_mut(|slot| *slot = Some(composer));
}

fn frosted_surface(mtm: MainThreadMarker) -> Retained<NSVisualEffectView> {
    let frame = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(PANEL_WIDTH, PANEL_HEIGHT),
    );
    let surface = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), frame);
    surface.setMaterial(NSVisualEffectMaterial::HUDWindow);
    surface.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    surface.setState(NSVisualEffectState::Active);
    surface.setWantsLayer(true);
    if let Some(layer) = surface.layer() {
        layer.setCornerRadius(PANEL_HEIGHT / 2.0);
        layer.setMasksToBounds(true);
    }
    surface
}

fn text_field(
    mtm: MainThreadMarker,
    placeholder: &str,
    target: &ComposerTarget,
) -> Retained<NSTextField> {
    let field = NSTextField::textFieldWithString(&NSString::new(), mtm);
    field.setBezeled(false);
    field.setBordered(false);
    field.setDrawsBackground(false);
    field.setFocusRingType(NSFocusRingType::None);
    field.setFont(Some(&NSFont::systemFontOfSize(15.0)));
    field.setPlaceholderString(Some(&NSString::from_str(placeholder)));
    unsafe { field.setDelegate(Some(ProtocolObject::from_ref(target))) };
    let width = PANEL_WIDTH - FIELD_INSET - composer_button::SIDE - BUTTON_INSET * 2.0;
    field.setFrame(NSRect::new(
        NSPoint::new(FIELD_INSET, (PANEL_HEIGHT - FIELD_HEIGHT) / 2.0),
        NSSize::new(width, FIELD_HEIGHT),
    ));
    field
}

impl Composer {
    fn text(&self) -> String {
        self.field.stringValue().to_string().trim().to_string()
    }

    fn refresh(&self) {
        let look = button_for(
            self.activity.get(),
            !self.text().is_empty(),
            self.speech.get(),
        );
        self.button.show(look, Instant::now());
        self.keep_drawing();
    }

    fn become_active(&self, activity: Activity) {
        self.activity.set(activity);
        self.refresh();
    }

    fn ask(&self, ask: Ask) {
        self.handed_at.set(Some(Instant::now()));
        self.become_active(Activity::Working);
        self.watch_the_hand_off();
        (self.target.ivars().ask)(ask);
    }

    fn watch_the_hand_off(&self) {
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                HAND_OFF.as_secs_f64() + FRAME_INTERVAL,
                &self.target,
                sel!(handOffLapsed:),
                None,
                false,
            )
        };
        unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
    }

    fn check_the_hand_off(&self, now: Instant) {
        if !hand_off_lapsed(self.handed_at.get(), now) {
            return;
        }
        eprintln!("the page did not take what was asked within {HAND_OFF:?}");
        self.fail();
    }

    fn fail(&self) {
        self.handed_at.set(None);
        if let Some(text) = self.unanswered_text.borrow_mut().take() {
            self.field.setStringValue(&NSString::from_str(&text));
        }
        self.become_active(Activity::Failed);
    }

    fn take_the_answer(&self) {
        self.handed_at.set(None);
        self.unanswered_text.borrow_mut().take();
        self.become_active(Activity::Idle);
        self.disappear();
    }

    fn press(&self) {
        match button_for(
            self.activity.get(),
            !self.text().is_empty(),
            self.speech.get(),
        ) {
            Button::Send => self.send_text(),
            Button::Microphone => self.start_recording(),
            Button::Stop => self.send_recording(),
            Button::Failed => self.become_active(Activity::Idle),
            Button::Waiting | Button::Preparing(_) | Button::Disabled => {}
        }
    }

    fn send_text(&self) {
        let text = self.text();
        *self.unanswered_text.borrow_mut() = Some(text.clone());
        self.field.setStringValue(&NSString::new());
        self.ask(Ask::Text { text });
    }

    fn start_recording(&self) {
        match Recorder::start() {
            Ok(recorder) => {
                *self.recorder.borrow_mut() = Some(recorder);
                self.level.set(0.0);
                self.become_active(Activity::Recording);
            }
            Err(error) => {
                eprintln!("the voice composer did not record: {error}");
                self.become_active(Activity::Failed);
            }
        }
    }

    fn send_recording(&self) {
        let Some(recorder) = self.recorder.borrow_mut().take() else {
            return self.become_active(Activity::Idle);
        };
        match recorder.finish() {
            Ok(content_base64) => self.ask(Ask::Recording {
                recording: Recording {
                    content_base64,
                    content_type: CONTENT_TYPE,
                },
            }),
            Err(error) => {
                eprintln!("the voice composer lost its recording: {error}");
                self.become_active(Activity::Failed);
            }
        }
    }

    fn is_busy(&self) -> bool {
        matches!(self.activity.get(), Activity::Recording | Activity::Working)
    }

    fn appear(&self) {
        if !self.takes_asks.get() || !self.is_wanted.get() {
            return;
        }
        let now = Instant::now();
        let presence = self.presence.get();
        if self.panel.isVisible() && presence.target() == 1.0 {
            return;
        }
        if !self.panel.isVisible() {
            self.rest_on_screen();
            self.panel.setAlphaValue(0.0);
            self.panel.orderFrontRegardless();
        }
        self.presence.set(presence.toward(1.0, ENTER, now));
        self.keep_drawing();
        self.advance(now);
    }

    fn disappear(&self) {
        let now = Instant::now();
        self.presence
            .set(self.presence.get().toward(0.0, EXIT, now));
        self.keep_drawing();
    }

    fn rest_on_screen(&self) {
        let Some(screen) = NSScreen::mainScreen(self.mtm) else {
            return;
        };
        let visible = screen.visibleFrame();
        self.resting_origin.set(NSPoint::new(
            visible.origin.x + visible.size.width - PANEL_WIDTH - SCREEN_MARGIN,
            visible.origin.y + SCREEN_MARGIN,
        ));
    }

    fn advance(&self, now: Instant) {
        let is_settling = self.place_while_settling(now);
        if let Some(recorder) = self.recorder.borrow().as_ref() {
            let heard = loudness_of(recorder.decibels());
            self.level.set(follow(
                self.level.get(),
                heard,
                LEVEL_RISING_SHARE,
                LEVEL_FALLING_SHARE,
            ));
            self.button.hear(self.level.get());
        }
        let is_moving = self.button.advance(now);
        self.panel.displayIfNeeded();
        CATransaction::flush();
        if !is_settling && !is_moving {
            self.stop_drawing();
        }
    }

    fn place_while_settling(&self, now: Instant) -> bool {
        let presence = self.presence.get();
        let shown = presence.value(now);
        let rise = if self.reduces_motion {
            0.0
        } else {
            (1.0 - shown) * RISE
        };
        let resting = self.resting_origin.get();
        self.panel
            .setFrameOrigin(NSPoint::new(resting.x, resting.y - rise));
        self.panel.setAlphaValue(shown);
        let is_settling = presence.is_moving(now);
        if !is_settling && presence.target() == 0.0 && self.panel.isVisible() {
            self.panel.orderOut(None);
        }
        is_settling
    }

    fn keep_drawing(&self) {
        let mut frames = self.frames.borrow_mut();
        if frames.is_some() {
            return;
        }
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                FRAME_INTERVAL,
                &self.target,
                sel!(frame:),
                None,
                true,
            )
        };
        unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        *frames = Some(timer);
    }

    fn stop_drawing(&self) {
        if let Some(timer) = self.frames.borrow_mut().take() {
            timer.invalidate();
        }
    }

    fn holds_the_pointer(&self) -> bool {
        let pointer = NSEvent::mouseLocation();
        let frame = self.panel.frame();
        pointer.x >= frame.origin.x
            && pointer.x <= frame.origin.x + frame.size.width
            && pointer.y >= frame.origin.y
            && pointer.y <= frame.origin.y + frame.size.height
    }

    fn take_the_keyboard(&self) {
        NSApplication::sharedApplication(self.mtm).activate();
        self.panel.makeKeyAndOrderFront(None);
        self.panel.makeFirstResponder(Some(&self.field));
    }
}

fn loudness_of(decibels: f64) -> f64 {
    ((decibels - QUIETEST_DECIBELS) / -QUIETEST_DECIBELS).clamp(0.0, 1.0)
}

fn press() {
    with_composer(Composer::press);
}

pub fn appear_with_menu() {
    with_composer(|composer| {
        composer.is_wanted.set(true);
        composer.appear();
    });
}

pub fn menu_closed() {
    with_composer(|composer| {
        if composer.holds_the_pointer() {
            return composer.take_the_keyboard();
        }
        if !composer.is_busy() {
            composer.is_wanted.set(false);
            composer.disappear();
        }
    });
}

pub fn hide() {
    with_composer(|composer| {
        if composer.is_busy() {
            return;
        }
        composer.become_active(Activity::Idle);
        composer.is_wanted.set(false);
        composer.disappear();
    });
}

pub fn show_page(takes_asks: bool, speech_readiness: Option<f64>) {
    with_composer(|composer| {
        composer.takes_asks.set(takes_asks);
        composer.speech.set(Speech::of(speech_readiness));
        composer.refresh();
        if takes_asks {
            return composer.appear();
        }
        if !composer.is_busy() {
            composer.disappear();
        }
    });
}

pub fn show_phase(phase: AskPhase) {
    with_composer(|composer| match phase {
        AskPhase::Working => {
            composer.handed_at.set(None);
            composer.become_active(Activity::Working);
        }
        AskPhase::Failed => composer.fail(),
        AskPhase::Answered => composer.take_the_answer(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_spans_the_speaking_range() {
        assert_eq!(loudness_of(-160.0), 0.0);
        assert_eq!(loudness_of(-25.0), 0.5);
        assert_eq!(loudness_of(0.0), 1.0);
    }
}
