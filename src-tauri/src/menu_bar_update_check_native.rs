use crate::{
    menu_bar::Action,
    menu_bar_native::{draw_highlight, CONTENT_INSET, MENU_ITEM_HEIGHT, MENU_WIDTH},
    menu_bar_section_views::{draw_in_line, truncating_text},
    menu_bar_update_check::ShownAttempt,
};
use objc2::{
    define_class, msg_send, rc::Retained, runtime::NSObject, DefinedClass, MainThreadMarker,
    MainThreadOnly,
};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSColor, NSControlSize, NSEvent, NSFont, NSProgressIndicator,
    NSProgressIndicatorStyle, NSResponder, NSTextAlignment, NSTextField, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const SPINNER_SIDE: f64 = 16.0;
const FINDING_WIDTH: f64 = 160.0;
const FINDING_HEIGHT: f64 = 16.0;
const FINDING_FONT_SIZE: f64 = 12.0;

struct RowState {
    title: &'static str,
    perform: Rc<dyn Fn(Action)>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarUpdateCheckRowView"]
    #[ivars = RowState]
    struct UpdateCheckRowView;

    impl UpdateCheckRowView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            (self.ivars().perform)(Action::CheckForUpdatesInMenu);
        }
    }
);

impl UpdateCheckRowView {
    fn new(
        mtm: MainThreadMarker,
        title: &'static str,
        perform: Rc<dyn Fn(Action)>,
    ) -> Retained<Self> {
        let frame = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(MENU_WIDTH, MENU_ITEM_HEIGHT),
        );
        let this = Self::alloc(mtm).set_ivars(RowState { title, perform });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        view
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let is_highlighted = self
            .enclosingMenuItem()
            .is_some_and(|item| item.isHighlighted());
        if is_highlighted {
            draw_highlight(bounds);
        }
        let color = if is_highlighted {
            NSColor::selectedMenuItemTextColor()
        } else {
            NSColor::labelColor()
        };
        let title = truncating_text(self.ivars().title, &NSFont::menuFontOfSize(0.0), &color);
        let width = bounds.size.width - 2.0 * CONTENT_INSET;
        draw_in_line(&title, CONTENT_INSET, width, 0.0, bounds.size.height);
    }
}

pub fn update_check_view(
    mtm: MainThreadMarker,
    title: &'static str,
    perform: Rc<dyn Fn(Action)>,
) -> Retained<NSView> {
    let view = Retained::into_super(UpdateCheckRowView::new(mtm, title, perform));
    place_status_in(mtm, &view, MENU_ITEM_HEIGHT);
    view
}

struct Status {
    spinner: Retained<NSProgressIndicator>,
    finding: Retained<NSTextField>,
    shown: Cell<ShownAttempt>,
}

impl Status {
    fn new(mtm: MainThreadMarker) -> Self {
        Self {
            spinner: spinner(mtm),
            finding: finding_label(mtm),
            shown: Cell::new(ShownAttempt::idle()),
        }
    }

    fn place_in(&self, view: &NSView, height: f64) {
        self.spinner.setFrame(NSRect::new(
            NSPoint::new(
                MENU_WIDTH - CONTENT_INSET - SPINNER_SIDE,
                (height - SPINNER_SIDE) / 2.0,
            ),
            NSSize::new(SPINNER_SIDE, SPINNER_SIDE),
        ));
        self.finding.setFrame(NSRect::new(
            NSPoint::new(
                MENU_WIDTH - CONTENT_INSET - FINDING_WIDTH,
                (height - FINDING_HEIGHT) / 2.0,
            ),
            NSSize::new(FINDING_WIDTH, FINDING_HEIGHT),
        ));
        view.addSubview(&self.finding);
        view.addSubview(&self.spinner);
        if self.shown.get().is_checking() {
            unsafe { self.spinner.startAnimation(None) };
        }
    }

    fn show_checking(&self, attempt: u64) {
        self.shown.set(ShownAttempt::checking(attempt));
        self.finding.setStringValue(&NSString::new());
        unsafe { self.spinner.startAnimation(None) };
    }

    fn show_finding(&self, attempt: u64, text: Option<String>) {
        let Some(shown) = self.shown.get().found(attempt) else {
            return;
        };
        self.shown.set(shown);
        unsafe { self.spinner.stopAnimation(None) };
        let text = text.unwrap_or_default();
        self.finding.setStringValue(&NSString::from_str(&text));
    }

    fn clear_finding(&self) {
        self.finding.setStringValue(&NSString::new());
    }
}

thread_local! {
    static STATUS: RefCell<Option<Status>> = const { RefCell::new(None) };
}

fn place_status_in(mtm: MainThreadMarker, view: &NSView, height: f64) {
    STATUS.with_borrow_mut(|slot| {
        slot.get_or_insert_with(|| Status::new(mtm))
            .place_in(view, height)
    });
}

pub fn show_checking(attempt: u64) {
    STATUS.with_borrow(|slot| {
        if let Some(status) = slot {
            status.show_checking(attempt);
        }
    });
}

pub fn show_finding(attempt: u64, text: Option<String>) {
    STATUS.with_borrow(|slot| {
        if let Some(status) = slot {
            status.show_finding(attempt, text);
        }
    });
}

pub fn clear_finding() {
    STATUS.with_borrow(|slot| {
        if let Some(status) = slot {
            status.clear_finding();
        }
    });
}

fn spinner(mtm: MainThreadMarker) -> Retained<NSProgressIndicator> {
    let spinner = NSProgressIndicator::new(mtm);
    spinner.setStyle(NSProgressIndicatorStyle::Spinning);
    spinner.setControlSize(NSControlSize::Small);
    spinner.setIndeterminate(true);
    spinner.setDisplayedWhenStopped(false);
    spinner.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
    spinner
}

fn finding_label(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::new(), mtm);
    label.setFont(Some(&NSFont::systemFontOfSize(FINDING_FONT_SIZE)));
    label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    label.setAlignment(NSTextAlignment::Right);
    label.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
    label
}
