use crate::composer_button::{self, CircleButton};
use crate::motion::{follow, Tween};
use crate::voice_composer::{
    button_for, hand_off_lapsed, Activity, AnswerPlace, Ask, AskReport, Button, ComposerWording,
    Failure, Recording, Speech, Status, HAND_OFF,
};
use crate::voice_recorder::{Recorder, CONTENT_TYPE};
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel},
    sel, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSButton, NSColor, NSControlSize,
    NSControlTextEditingDelegate, NSEvent, NSFocusRingType, NSFont, NSLineBreakMode, NSPanel,
    NSProgressIndicator, NSProgressIndicatorStyle, NSResponder, NSScreen, NSStatusWindowLevel,
    NSTextField, NSTextFieldDelegate, NSTextView, NSView, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowStyleMask, NSWorkspace,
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
const COMPOSER_HEIGHT: f64 = 52.0;
const LINE_HEIGHT: f64 = 32.0;
const LINE_GAP: f64 = 6.0;
const PANEL_HEIGHT: f64 = COMPOSER_HEIGHT + LINE_GAP + LINE_HEIGHT;
const LINE_INSET: f64 = 16.0;
const LINE_ACCESSORY_WIDTH: f64 = 56.0;
const SPINNER_SIDE: f64 = 16.0;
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
    open: Box<dyn Fn(AnswerPlace)>,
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

        #[unsafe(method(retry:))]
        fn retry(&self, _sender: Option<&AnyObject>) {
            with_composer(Composer::retry);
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

    unsafe impl NSWindowDelegate for ComposerTarget {
        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _notification: &NSNotification) {
            hide();
        }
    }
);

impl ComposerTarget {
    fn new(
        mtm: MainThreadMarker,
        ask: impl Fn(Ask) + 'static,
        open: impl Fn(AnswerPlace) + 'static,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ComposerTargetState {
            ask: Box::new(ask),
            open: Box::new(open),
        });
        unsafe { msg_send![super(this), init] }
    }
}

struct StatusLine {
    surface: Retained<NSVisualEffectView>,
    label: Retained<NSTextField>,
    spinner: Retained<NSProgressIndicator>,
    retry: Retained<NSButton>,
}

impl StatusLine {
    fn new(mtm: MainThreadMarker, target: &ComposerTarget, retry_title: &str) -> Self {
        let surface = frosted_surface(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, COMPOSER_HEIGHT + LINE_GAP),
                NSSize::new(PANEL_WIDTH, LINE_HEIGHT),
            ),
        );
        let label = NSTextField::labelWithString(&NSString::new(), mtm);
        label.setFont(Some(&NSFont::systemFontOfSize(13.0)));
        label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let label_height = 17.0;
        label.setFrame(NSRect::new(
            NSPoint::new(LINE_INSET, (LINE_HEIGHT - label_height) / 2.0),
            NSSize::new(
                PANEL_WIDTH - LINE_INSET * 2.0 - LINE_ACCESSORY_WIDTH,
                label_height,
            ),
        ));
        let spinner = NSProgressIndicator::new(mtm);
        spinner.setStyle(NSProgressIndicatorStyle::Spinning);
        spinner.setControlSize(NSControlSize::Small);
        spinner.setDisplayedWhenStopped(false);
        spinner.setFrame(NSRect::new(
            NSPoint::new(
                PANEL_WIDTH - LINE_INSET - SPINNER_SIDE,
                (LINE_HEIGHT - SPINNER_SIDE) / 2.0,
            ),
            NSSize::new(SPINNER_SIDE, SPINNER_SIDE),
        ));
        let retry = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(retry_title),
                Some(target),
                Some(sel!(retry:)),
                mtm,
            )
        };
        retry.setBordered(false);
        retry.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
        retry.setContentTintColor(Some(&NSColor::controlAccentColor()));
        retry.setFrame(NSRect::new(
            NSPoint::new(
                PANEL_WIDTH - LINE_INSET - LINE_ACCESSORY_WIDTH,
                (LINE_HEIGHT - label_height - 4.0) / 2.0,
            ),
            NSSize::new(LINE_ACCESSORY_WIDTH, label_height + 4.0),
        ));
        surface.addSubview(&label);
        surface.addSubview(&spinner);
        surface.addSubview(&retry);
        surface.setAlphaValue(0.0);
        Self {
            surface,
            label,
            spinner,
            retry,
        }
    }

    fn show(&self, status: &Status, line: Option<String>) {
        if let Some(line) = line {
            self.label.setStringValue(&NSString::from_str(&line));
        }
        let is_failed = matches!(status, Status::Failed(_));
        let color = if is_failed {
            NSColor::systemRedColor()
        } else {
            NSColor::secondaryLabelColor()
        };
        self.label.setTextColor(Some(&color));
        self.retry.setHidden(!is_failed);
        if matches!(status, Status::Waiting { .. }) {
            unsafe { self.spinner.startAnimation(None) };
        } else {
            unsafe { self.spinner.stopAnimation(None) };
        }
    }
}

struct Composer {
    mtm: MainThreadMarker,
    panel: Retained<ComposerPanel>,
    field: Retained<NSTextField>,
    button: Retained<CircleButton>,
    target: Retained<ComposerTarget>,
    line: StatusLine,
    wording: ComposerWording,
    activity: Cell<Activity>,
    speech: Cell<Speech>,
    status: RefCell<Status>,
    takes_asks: Cell<bool>,
    is_wanted: Cell<bool>,
    handed_at: Cell<Option<Instant>>,
    unanswered_text: RefCell<Option<String>>,
    last_ask: RefCell<Option<Ask>>,
    presence: Cell<Tween>,
    line_presence: Cell<Tween>,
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

pub fn install(
    mtm: MainThreadMarker,
    wording: ComposerWording,
    ask: impl Fn(Ask) + 'static,
    open: impl Fn(AnswerPlace) + 'static,
) {
    let reduces_motion = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
    let panel = ComposerPanel::new(mtm);
    let target = ComposerTarget::new(mtm, ask, open);
    panel.setDelegate(Some(ProtocolObject::from_ref(&*target)));
    let root = NSView::initWithFrame(
        NSView::alloc(mtm),
        NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(PANEL_WIDTH, PANEL_HEIGHT),
        ),
    );
    let surface = frosted_surface(
        mtm,
        NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(PANEL_WIDTH, COMPOSER_HEIGHT),
        ),
    );
    let field = text_field(mtm, wording.placeholder, &target);
    surface.addSubview(&field);
    let button_origin = NSPoint::new(
        PANEL_WIDTH - BUTTON_INSET - composer_button::SIDE,
        (COMPOSER_HEIGHT - composer_button::SIDE) / 2.0,
    );
    let button = CircleButton::new(mtm, button_origin, reduces_motion, press);
    surface.addSubview(&button);
    let line = StatusLine::new(mtm, &target, wording.retry);
    root.addSubview(&surface);
    root.addSubview(&line.surface);
    panel.setContentView(Some(&root));
    let composer = Composer {
        mtm,
        panel,
        field,
        button,
        target,
        line,
        wording,
        activity: Cell::new(Activity::Idle),
        speech: Cell::new(Speech::Unavailable),
        status: RefCell::new(Status::Quiet),
        takes_asks: Cell::new(false),
        is_wanted: Cell::new(false),
        handed_at: Cell::new(None),
        unanswered_text: RefCell::new(None),
        last_ask: RefCell::new(None),
        presence: Cell::new(Tween::settled(0.0)),
        line_presence: Cell::new(Tween::settled(0.0)),
        resting_origin: Cell::new(NSPoint::new(0.0, 0.0)),
        reduces_motion,
        recorder: RefCell::new(None),
        level: Cell::new(0.0),
        frames: RefCell::new(None),
    };
    composer.refresh();
    COMPOSER.with_borrow_mut(|slot| *slot = Some(composer));
}

pub(crate) fn frosted_surface(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSVisualEffectView> {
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
        NSPoint::new(FIELD_INSET, (COMPOSER_HEIGHT - FIELD_HEIGHT) / 2.0),
        NSSize::new(width, FIELD_HEIGHT),
    ));
    field
}

impl Composer {
    fn text(&self) -> String {
        let text = match self.field.currentEditor() {
            Some(editor) => editor.string(),
            None => self.field.stringValue(),
        };
        text.to_string().trim().to_string()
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

    fn show_status(&self, status: Status) {
        let line = self.wording.line_of(&status);
        let target = if line.is_some() { 1.0 } else { 0.0 };
        self.line.show(&status, line);
        *self.status.borrow_mut() = status;
        let now = Instant::now();
        let duration = if target == 1.0 { ENTER } else { EXIT };
        self.line_presence
            .set(self.line_presence.get().toward(target, duration, now));
        self.keep_drawing();
    }

    fn ask(&self, ask: Ask) {
        self.handed_at.set(Some(Instant::now()));
        self.show_status(Status::Waiting {
            question: ask.question(),
        });
        *self.last_ask.borrow_mut() = Some(ask.clone());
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
        self.fail(Failure::PageSilent);
    }

    fn take_the_report(&self, report: AskReport) {
        match report {
            AskReport::Working { question } => {
                self.handed_at.set(None);
                if question.is_some() {
                    self.show_status(Status::Waiting { question });
                }
            }
            AskReport::Failed { failure } => self.fail(failure),
            AskReport::Answered { answer } => self.take_the_answer(answer),
        }
    }

    fn fail(&self, failure: Failure) {
        self.handed_at.set(None);
        if let Some(text) = self.unanswered_text.borrow_mut().take() {
            self.field.setStringValue(&NSString::from_str(&text));
            self.refresh();
        }
        self.show_status(Status::Failed(failure));
    }

    fn take_the_answer(&self, answer: AnswerPlace) {
        self.handed_at.set(None);
        self.unanswered_text.borrow_mut().take();
        self.last_ask.borrow_mut().take();
        self.show_status(Status::Quiet);
        if !self.is_shown() {
            return;
        }
        (self.target.ivars().open)(answer);
        self.is_wanted.set(false);
        self.disappear();
    }

    fn retry(&self) {
        if !self.text().is_empty() {
            return self.send_text();
        }
        let last_ask = self.last_ask.borrow().clone();
        if let Some(ask) = last_ask {
            self.ask(ask);
        }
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
            Button::Preparing(_) | Button::Disabled => {}
        }
    }

    fn send_text(&self) {
        let text = self.text();
        *self.unanswered_text.borrow_mut() = Some(text.clone());
        self.field.setStringValue(&NSString::new());
        self.refresh();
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
                self.show_status(Status::Failed(Failure::NoMicrophone));
            }
        }
    }

    fn send_recording(&self) {
        self.become_active(Activity::Idle);
        let Some(recorder) = self.recorder.borrow_mut().take() else {
            return;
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
                self.show_status(Status::Failed(Failure::NotHeard));
            }
        }
    }

    fn is_recording(&self) -> bool {
        self.activity.get() == Activity::Recording
    }

    fn is_shown(&self) -> bool {
        self.panel.isVisible() && self.presence.get().target() == 1.0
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
        let line_presence = self.line_presence.get();
        self.line.surface.setAlphaValue(line_presence.value(now));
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
        if !is_settling && !is_moving && !line_presence.is_moving(now) {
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
        let application = NSApplication::sharedApplication(self.mtm);
        #[allow(deprecated)]
        application.activateIgnoringOtherApps(true);
        self.panel.makeKeyAndOrderFront(None);
        self.panel.makeFirstResponder(Some(&self.field));
    }

    fn step_away(&self) {
        if self.is_recording() {
            return;
        }
        self.is_wanted.set(false);
        self.disappear();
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
        composer.step_away();
    });
}

pub fn hide() {
    with_composer(Composer::step_away);
}

pub fn show_page(takes_asks: bool, speech_readiness: Option<f64>) {
    with_composer(|composer| {
        composer.takes_asks.set(takes_asks);
        composer.speech.set(Speech::of(speech_readiness));
        composer.refresh();
        if takes_asks {
            return composer.appear();
        }
        composer.step_away();
    });
}

pub fn show_report(report: AskReport) {
    with_composer(|composer| composer.take_the_report(report));
}
