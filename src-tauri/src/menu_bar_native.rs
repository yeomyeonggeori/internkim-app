use crate::{
    menu_bar::{
        versions_text, worked_text, Action, Attendance, ClockKind, ComputerUse, Version, Wording,
    },
    menu_bar_icon,
    menu_bar_move_row::MoveRow,
    menu_bar_section_views,
};
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject},
    sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing, NSAutoresizingMaskOptions, NSBezierPath, NSButton, NSColor,
    NSEvent, NSFont, NSFontAttributeName, NSFontWeightRegular, NSFontWeightSemibold,
    NSForegroundColorAttributeName, NSImage, NSImageView, NSMenu, NSMenuDelegate, NSMenuItem,
    NSPasteboard, NSPasteboardTypeString, NSResponder, NSStatusBar, NSStatusItem, NSTextField,
    NSVariableStatusItemLength, NSView,
};
use objc2_foundation::{
    NSAttributedString, NSData, NSDictionary, NSMutableAttributedString, NSPoint, NSRect,
    NSRunLoop, NSRunLoopCommonModes, NSSize, NSString, NSTimer,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

const APP_ICON: &[u8] = include_bytes!("../icons/menu-bar-header.png");
const APP_ICON_SIDE: f64 = 36.0;
const SUBMENU_SYMBOL: &str = "chevron.right";
pub const MENU_WIDTH: f64 = 310.0;
pub const CONTENT_INSET: f64 = 14.0;
const HEADER_HEIGHT: f64 = 52.0;
const HEADER_TEXT_GAP: f64 = 10.0;
const STATUS_HEIGHT: f64 = 17.0;
pub(crate) const SUBMENU_SYMBOL_SIDE: f64 = 12.0;
const LABEL_GAP: f64 = 12.0;
const VERSION_ROW_HEIGHT: f64 = 20.0;
const VERSION_PADDING: f64 = 4.0;
const COPY_SYMBOL: &str = "doc.on.doc";
const COPY_BUTTON_SIDE: f64 = 24.0;
const SECONDS_BETWEEN_TICKS: f64 = 1.0;

pub const MENU_ITEM_HEIGHT: f64 = 22.0;
const HIGHLIGHT_INSET: f64 = 5.0;
const HIGHLIGHT_RADIUS: f64 = 5.0;

const PLAIN_ACTIONS: [Action; 6] = [
    Action::OpenApp,
    Action::ToggleDesktopControl,
    Action::ToggleCursor,
    Action::CheckForUpdates,
    Action::OpenSettings,
    Action::Quit,
];

struct ClockInChoices {
    location_ids: Vec<String>,
    asks_first: bool,
}

struct Worked {
    seconds: u64,
    counted_at: Instant,
}

impl Worked {
    fn seconds_now(&self) -> u64 {
        self.seconds + self.counted_at.elapsed().as_secs()
    }
}

struct TargetState {
    perform: Rc<dyn Fn(Action)>,
    on_open: Box<dyn Fn()>,
    ticker: RefCell<Option<Retained<NSTimer>>>,
    clock_in_choices: RefCell<ClockInChoices>,
    versions_text: RefCell<String>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarTarget"]
    #[ivars = TargetState]
    struct Target;

    impl Target {
        #[unsafe(method(choose:))]
        fn choose(&self, sender: &NSMenuItem) {
            if let Some(action) = plain_action_of_tag(sender.tag()) {
                (self.ivars().perform)(action);
            }
        }

        #[unsafe(method(clockIn:))]
        fn clock_in(&self, sender: &NSMenuItem) {
            let action = {
                let choices = self.ivars().clock_in_choices.borrow();
                let Some(location_id) = usize::try_from(sender.tag())
                    .ok()
                    .and_then(|index| choices.location_ids.get(index))
                else {
                    return;
                };
                Action::ClockIn {
                    location_id: location_id.clone(),
                    asks_first: choices.asks_first,
                }
            };
            (self.ivars().perform)(action);
        }

        #[unsafe(method(copyVersions:))]
        fn copy_versions(&self, sender: &NSButton) {
            let pasteboard = NSPasteboard::generalPasteboard();
            pasteboard.clearContents();
            let text = NSString::from_str(&self.ivars().versions_text.borrow());
            pasteboard.setString_forType(&text, unsafe { NSPasteboardTypeString });
            if let Some(menu) = sender.enclosingMenuItem().and_then(|item| unsafe { item.menu() }) {
                menu.cancelTracking();
            }
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _timer: &NSTimer) {
            show_worked();
        }
    }

    unsafe impl NSObjectProtocol for Target {}

    unsafe impl NSMenuDelegate for Target {
        #[unsafe(method(menuWillOpen:))]
        fn menu_will_open(&self, _menu: &NSMenu) {
            (self.ivars().on_open)();
            show_worked();
            self.start_ticking();
        }

        #[unsafe(method(menuDidClose:))]
        fn menu_did_close(&self, _menu: &NSMenu) {
            if let Some(ticker) = self.ivars().ticker.take() {
                ticker.invalidate();
            }
        }
    }
);

impl Target {
    fn start_ticking(&self) {
        let ticker = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                SECONDS_BETWEEN_TICKS,
                self,
                sel!(tick:),
                None,
                true,
            )
        };
        unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&ticker, NSRunLoopCommonModes) };
        if let Some(previous) = self.ivars().ticker.replace(Some(ticker)) {
            previous.invalidate();
        }
    }

    fn new(mtm: MainThreadMarker, state: TargetState) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(state);
        unsafe { msg_send![super(this), init] }
    }
}

struct MenuBar {
    _status_item: Retained<NSStatusItem>,
    target: Retained<Target>,
    header: Retained<HeaderView>,
    toggle: Retained<NSMenuItem>,
    cursor_toggle: Retained<NSMenuItem>,
    clock_in: Retained<NSMenuItem>,
    clock_out: Retained<NSMenuItem>,
    clock_out_view: Retained<ClockOutView>,
    move_row: MoveRow,
    clock_separator: Retained<NSMenuItem>,
    versions: Retained<NSMenuItem>,
    update_check: Retained<NSMenuItem>,
    worked: RefCell<Option<Worked>>,
    wording: Wording,
}

thread_local! {
    static MENU_BAR: RefCell<Option<MenuBar>> = const { RefCell::new(None) };
}

pub fn install(
    wording: Wording,
    versions: Vec<Version>,
    computer_use: ComputerUse,
    perform: impl Fn(Action) + 'static,
    on_open: impl Fn() + 'static,
) {
    let Some(mtm) = MainThreadMarker::new() else {
        return eprintln!("the menu bar was not built: setup ran off the main thread");
    };
    let perform: Rc<dyn Fn(Action)> = Rc::new(perform);
    let target = Target::new(
        mtm,
        TargetState {
            perform: perform.clone(),
            on_open: Box::new(on_open),
            ticker: RefCell::new(None),
            clock_in_choices: RefCell::new(ClockInChoices {
                location_ids: Vec::new(),
                asks_first: false,
            }),
            versions_text: RefCell::new(versions_text(&versions)),
        },
    );
    let header_view = HeaderView::new(mtm, wording, computer_use.is_allowed, target.clone());
    let header = titled_item(mtm, wording.name);
    header.setView(Some(&header_view));
    let toggle = action_item(
        mtm,
        &target,
        toggle_title(wording, computer_use.is_allowed),
        Action::ToggleDesktopControl,
        "",
    );
    let cursor_toggle = action_item(
        mtm,
        &target,
        cursor_toggle_title(wording, computer_use.is_cursor_hidden),
        Action::ToggleCursor,
        "",
    );
    cursor_toggle.setHidden(!computer_use.is_allowed);
    let toggles = [&*toggle, &*cursor_toggle];
    header.setSubmenu(Some(&header_submenu(mtm, &target, wording, toggles)));
    let clock_in = titled_item(mtm, wording.clock_in);
    let clock_out_view = ClockOutView::new(mtm, wording.clock_out, target.clone());
    let clock_out = titled_item(mtm, wording.clock_out);
    clock_out.setView(Some(&clock_out_view));
    let move_row = MoveRow::new(mtm, wording.change_location, perform.clone());
    let clock_separator = NSMenuItem::separatorItem(mtm);
    let versions_item = NSMenuItem::new(mtm);
    versions_item.setView(Some(&versions_view(mtm, &target, wording, &versions)));
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    menu.setDelegate(Some(ProtocolObject::from_ref(&*target)));
    menu.addItem(&header);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.addItem(&clock_in);
    menu.addItem(move_row.item());
    menu.addItem(&clock_out);
    menu.addItem(&clock_separator);
    menu.addItem(&versions_item);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    let update_check = action_item(
        mtm,
        &target,
        wording.check_for_updates,
        Action::CheckForUpdates,
        "",
    );
    menu.addItem(&update_check);
    menu.addItem(&action_item(
        mtm,
        &target,
        wording.settings,
        Action::OpenSettings,
        ",",
    ));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.addItem(&action_item(mtm, &target, wording.quit, Action::Quit, "q"));
    menu_bar_section_views::install(menu.clone(), clock_separator.clone(), perform);
    let status_item = status_item_with(mtm, &menu, wording);
    let menu_bar = MenuBar {
        _status_item: status_item,
        target,
        header: header_view,
        toggle,
        cursor_toggle,
        clock_in,
        clock_out,
        clock_out_view,
        move_row,
        clock_separator,
        versions: versions_item,
        update_check,
        worked: RefCell::new(None),
        wording,
    };
    lay_out_attendance(mtm, &menu_bar, None);
    MENU_BAR.with_borrow_mut(|slot| *slot = Some(menu_bar));
}

pub fn show_update_check(title: &str, is_enabled: bool) {
    MENU_BAR.with_borrow(|slot| {
        let Some(menu_bar) = slot else {
            return;
        };
        menu_bar.update_check.setTitle(&NSString::from_str(title));
        menu_bar.update_check.setEnabled(is_enabled);
    });
}

pub fn show_computer_use(computer_use: ComputerUse) {
    MENU_BAR.with_borrow(|slot| {
        let Some(menu_bar) = slot else {
            return;
        };
        menu_bar.header.show_allowed(computer_use.is_allowed);
        menu_bar.toggle.setTitle(&NSString::from_str(toggle_title(
            menu_bar.wording,
            computer_use.is_allowed,
        )));
        menu_bar
            .cursor_toggle
            .setTitle(&NSString::from_str(cursor_toggle_title(
                menu_bar.wording,
                computer_use.is_cursor_hidden,
            )));
        menu_bar.cursor_toggle.setHidden(!computer_use.is_allowed);
    });
}

pub fn show_versions(versions: Vec<Version>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    MENU_BAR.with_borrow(|slot| {
        let Some(menu_bar) = slot else {
            return;
        };
        *menu_bar.target.ivars().versions_text.borrow_mut() = versions_text(&versions);
        let view = versions_view(mtm, &menu_bar.target, menu_bar.wording, &versions);
        menu_bar.versions.setView(Some(&view));
    });
}

pub fn show_attendance(attendance: Option<Attendance>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    MENU_BAR.with_borrow(|slot| {
        if let Some(menu_bar) = slot {
            lay_out_attendance(mtm, menu_bar, attendance);
        }
    });
}

fn lay_out_attendance(mtm: MainThreadMarker, menu_bar: &MenuBar, attendance: Option<Attendance>) {
    let next_kind = attendance.as_ref().map(|known| &known.next_kind);
    menu_bar
        .clock_in
        .setHidden(next_kind != Some(&ClockKind::ClockIn));
    menu_bar
        .clock_out
        .setHidden(next_kind != Some(&ClockKind::ClockOut));
    menu_bar.clock_separator.setHidden(next_kind.is_none());
    menu_bar.move_row.show(mtm, attendance.as_ref());
    *menu_bar.worked.borrow_mut() = attendance
        .as_ref()
        .filter(|known| known.next_kind == ClockKind::ClockOut)
        .and_then(|known| known.worked_seconds)
        .map(|seconds| Worked {
            seconds,
            counted_at: Instant::now(),
        });
    show_worked_in(menu_bar);
    let Some(attendance) = attendance else {
        return;
    };
    let location_ids = clock_in_location_ids(&attendance);
    let submenu = (attendance.locations.len() > 1)
        .then(|| locations_submenu(mtm, &menu_bar.target, &attendance));
    menu_bar.clock_in.setSubmenu(submenu.as_deref());
    if submenu.is_none() {
        unsafe {
            menu_bar.clock_in.setTarget(Some(&menu_bar.target));
            menu_bar.clock_in.setAction(Some(sel!(clockIn:)));
        }
        menu_bar.clock_in.setTag(0);
    }
    *menu_bar.target.ivars().clock_in_choices.borrow_mut() = ClockInChoices {
        location_ids,
        asks_first: attendance.asks_first,
    };
}

fn show_worked() {
    MENU_BAR.with_borrow(|slot| {
        if let Some(menu_bar) = slot {
            show_worked_in(menu_bar);
        }
    });
    menu_bar_section_views::redraw_timers();
}

fn show_worked_in(menu_bar: &MenuBar) {
    let worked = menu_bar
        .worked
        .borrow()
        .as_ref()
        .map(|worked| worked_text(worked.seconds_now()));
    menu_bar.clock_out_view.show_worked(worked);
}

struct ClockOutState {
    title: &'static str,
    worked: RefCell<Option<String>>,
    target: Retained<Target>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimClockOutView"]
    #[ivars = ClockOutState]
    struct ClockOutView;

    impl ClockOutView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            if let Some(menu) = self.enclosingMenuItem().and_then(|item| unsafe { item.menu() }) {
                menu.cancelTracking();
            }
            (self.ivars().target.ivars().perform)(Action::ClockOut);
        }
    }
);

impl ClockOutView {
    fn new(mtm: MainThreadMarker, title: &'static str, target: Retained<Target>) -> Retained<Self> {
        let frame = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(MENU_WIDTH, MENU_ITEM_HEIGHT),
        );
        let this = Self::alloc(mtm).set_ivars(ClockOutState {
            title,
            worked: RefCell::new(None),
            target,
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        view
    }

    fn show_worked(&self, worked: Option<String>) {
        *self.ivars().worked.borrow_mut() = worked;
        self.setNeedsDisplay(true);
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let is_highlighted = self
            .enclosingMenuItem()
            .is_some_and(|item| item.isHighlighted());
        if is_highlighted {
            draw_highlight(bounds);
        }
        let (title_color, worked_color) = if is_highlighted {
            (
                NSColor::selectedMenuItemTextColor(),
                NSColor::selectedMenuItemTextColor(),
            )
        } else {
            (NSColor::labelColor(), NSColor::secondaryLabelColor())
        };
        let title = styled(
            self.ivars().title,
            &NSFont::menuFontOfSize(0.0),
            &title_color,
        );
        draw_centered(&title, CONTENT_INSET, bounds);
        if let Some(worked) = self.ivars().worked.borrow().as_deref() {
            let font =
                NSFont::monospacedDigitSystemFontOfSize_weight(NSFont::systemFontSize(), unsafe {
                    NSFontWeightRegular
                });
            let worked = styled(worked, &font, &worked_color);
            let x = bounds.size.width - CONTENT_INSET - worked.size().width;
            draw_centered(&worked, x, bounds);
        }
    }
}

pub fn draw_highlight(bounds: NSRect) {
    let inset = NSRect::new(
        NSPoint::new(HIGHLIGHT_INSET, 0.0),
        NSSize::new(
            bounds.size.width - 2.0 * HIGHLIGHT_INSET,
            bounds.size.height,
        ),
    );
    NSColor::selectedContentBackgroundColor().setFill();
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
        inset,
        HIGHLIGHT_RADIUS,
        HIGHLIGHT_RADIUS,
    )
    .fill();
}

fn styled(text: &str, font: &NSFont, color: &NSColor) -> Retained<NSAttributedString> {
    let styled = NSMutableAttributedString::new();
    append(&styled, text, font, color);
    Retained::into_super(styled)
}

fn draw_centered(text: &NSAttributedString, x: f64, bounds: NSRect) {
    let y = (bounds.size.height - text.size().height) / 2.0;
    text.drawAtPoint(NSPoint::new(x, y));
}

fn clock_in_location_ids(attendance: &Attendance) -> Vec<String> {
    if attendance.locations.is_empty() {
        return vec![String::new()];
    }
    attendance
        .locations
        .iter()
        .map(|location| location.id.clone())
        .collect()
}

fn locations_submenu(
    mtm: MainThreadMarker,
    target: &Target,
    attendance: &Attendance,
) -> Retained<NSMenu> {
    let submenu = NSMenu::new(mtm);
    submenu.setAutoenablesItems(false);
    for (index, location) in attendance.locations.iter().enumerate() {
        let item = titled_item(mtm, &location.name);
        unsafe {
            item.setTarget(Some(target));
            item.setAction(Some(sel!(clockIn:)));
        }
        item.setTag(isize::try_from(index).unwrap_or(-1));
        submenu.addItem(&item);
    }
    submenu
}

fn plain_action_of_tag(tag: isize) -> Option<Action> {
    PLAIN_ACTIONS.get(usize::try_from(tag).ok()?).cloned()
}

fn tag_of(action: &Action) -> isize {
    PLAIN_ACTIONS
        .iter()
        .position(|candidate| candidate == action)
        .and_then(|index| isize::try_from(index).ok())
        .unwrap_or(-1)
}

fn toggle_title(wording: Wording, is_allowed: bool) -> &'static str {
    if is_allowed {
        wording.turn_off_computer_use
    } else {
        wording.turn_on_computer_use
    }
}

fn cursor_toggle_title(wording: Wording, is_cursor_hidden: bool) -> &'static str {
    if is_cursor_hidden {
        wording.show_cursor
    } else {
        wording.hide_cursor
    }
}

fn status_item_with(
    mtm: MainThreadMarker,
    menu: &NSMenu,
    wording: Wording,
) -> Retained<NSStatusItem> {
    let status_item =
        NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    if let Some(button) = status_item.button(mtm) {
        button.setToolTip(Some(&NSString::from_str(wording.name)));
        menu_bar_icon::install(button);
    }
    status_item.setMenu(Some(menu));
    status_item
}

struct HeaderState {
    wording: Wording,
    is_allowed: Cell<bool>,
    icon: Option<Retained<NSImage>>,
    chevron: Option<Retained<NSImageView>>,
    target: Retained<Target>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarHeaderView"]
    #[ivars = HeaderState]
    struct HeaderView;

    impl HeaderView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            if let Some(menu) = self.enclosingMenuItem().and_then(|item| unsafe { item.menu() }) {
                menu.cancelTracking();
            }
            (self.ivars().target.ivars().perform)(Action::OpenApp);
        }
    }
);

impl HeaderView {
    fn new(
        mtm: MainThreadMarker,
        wording: Wording,
        is_allowed: bool,
        target: Retained<Target>,
    ) -> Retained<Self> {
        let frame = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(MENU_WIDTH, HEADER_HEIGHT),
        );
        let chevron = submenu_chevron(mtm, HEADER_HEIGHT);
        let this = Self::alloc(mtm).set_ivars(HeaderState {
            wording,
            is_allowed: Cell::new(is_allowed),
            icon: image_of(APP_ICON, APP_ICON_SIDE),
            chevron: chevron.clone(),
            target,
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        if let Some(chevron) = &chevron {
            view.addSubview(chevron);
        }
        view
    }

    fn show_allowed(&self, is_allowed: bool) {
        self.ivars().is_allowed.set(is_allowed);
        self.setNeedsDisplay(true);
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let is_highlighted = self
            .enclosingMenuItem()
            .is_some_and(|item| item.isHighlighted());
        if is_highlighted {
            draw_highlight(bounds);
        }
        let state = self.ivars();
        if let Some(icon) = &state.icon {
            let y = (bounds.size.height - APP_ICON_SIDE) / 2.0;
            icon.drawInRect(NSRect::new(
                NSPoint::new(CONTENT_INSET, y),
                NSSize::new(APP_ICON_SIDE, APP_ICON_SIDE),
            ));
        }
        let (name_color, status_color) = if is_highlighted {
            (
                NSColor::selectedMenuItemTextColor(),
                NSColor::selectedMenuItemTextColor(),
            )
        } else {
            (NSColor::labelColor(), NSColor::secondaryLabelColor())
        };
        let text_x = CONTENT_INSET + APP_ICON_SIDE + HEADER_TEXT_GAP;
        let middle = bounds.size.height / 2.0;
        let name_font = NSFont::systemFontOfSize_weight(13.0, unsafe { NSFontWeightSemibold });
        styled(state.wording.name, &name_font, &name_color)
            .drawAtPoint(NSPoint::new(text_x, middle));
        status_text(state.wording, state.is_allowed.get(), &status_color)
            .drawAtPoint(NSPoint::new(text_x, middle - STATUS_HEIGHT));
        if let Some(chevron) = &state.chevron {
            chevron.setContentTintColor(Some(&status_color));
        }
    }
}

pub(crate) fn submenu_chevron(
    mtm: MainThreadMarker,
    row_height: f64,
) -> Option<Retained<NSImageView>> {
    let symbol = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(SUBMENU_SYMBOL),
        None,
    )?;
    let chevron = NSImageView::imageViewWithImage(&symbol, mtm);
    chevron.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
    let x = MENU_WIDTH - CONTENT_INSET - SUBMENU_SYMBOL_SIDE;
    let y = (row_height - SUBMENU_SYMBOL_SIDE) / 2.0;
    chevron.setFrame(NSRect::new(
        NSPoint::new(x, y),
        NSSize::new(SUBMENU_SYMBOL_SIDE, SUBMENU_SYMBOL_SIDE),
    ));
    chevron.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
    Some(chevron)
}

fn status_text(
    wording: Wording,
    is_allowed: bool,
    color: &NSColor,
) -> Retained<NSAttributedString> {
    let (dot_color, status) = if is_allowed {
        (NSColor::systemGreenColor(), wording.computer_use_on)
    } else {
        (NSColor::tertiaryLabelColor(), wording.computer_use_off)
    };
    let text = NSMutableAttributedString::new();
    append(&text, "● ", &NSFont::systemFontOfSize(9.0), &dot_color);
    append(&text, status, &NSFont::systemFontOfSize(12.0), color);
    Retained::into_super(text)
}

fn append(title: &NSMutableAttributedString, text: &str, font: &NSFont, color: &NSColor) {
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let values: [&AnyObject; 2] = [font, color];
    let attributes = NSDictionary::from_slices(&keys, &values);
    let piece =
        unsafe { NSAttributedString::new_with_attributes(&NSString::from_str(text), &attributes) };
    title.appendAttributedString(&piece);
}

fn header_submenu(
    mtm: MainThreadMarker,
    target: &Target,
    wording: Wording,
    toggles: [&NSMenuItem; 2],
) -> Retained<NSMenu> {
    let submenu = NSMenu::new(mtm);
    submenu.setAutoenablesItems(false);
    submenu.addItem(&action_item(mtm, target, wording.open, Action::OpenApp, ""));
    submenu.addItem(&NSMenuItem::separatorItem(mtm));
    for toggle in toggles {
        submenu.addItem(toggle);
    }
    submenu
}

fn titled_item(mtm: MainThreadMarker, title: &str) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(mtm);
    item.setTitle(&NSString::from_str(title));
    item.setEnabled(true);
    item
}

fn action_item(
    mtm: MainThreadMarker,
    target: &Target,
    title: &str,
    action: Action,
    key: &str,
) -> Retained<NSMenuItem> {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            Some(sel!(choose:)),
            &NSString::from_str(key),
        )
    };
    unsafe { item.setTarget(Some(target)) };
    item.setTag(tag_of(&action));
    item.setEnabled(true);
    item
}

fn versions_view(
    mtm: MainThreadMarker,
    target: &Target,
    wording: Wording,
    versions: &[Version],
) -> Retained<NSView> {
    let rows = versions.len() as f64;
    let height = rows * VERSION_ROW_HEIGHT + VERSION_PADDING * 2.0;
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(MENU_WIDTH, height));
    let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
    view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    let labels: Vec<_> = versions
        .iter()
        .map(|version| label_of(mtm, version.label))
        .collect();
    let value_x = CONTENT_INSET + widest(&labels) + LABEL_GAP;
    let value_width = MENU_WIDTH - value_x - COPY_BUTTON_SIDE - CONTENT_INSET;
    for (index, (version, label)) in versions.iter().zip(&labels).enumerate() {
        let row_from_bottom = rows - 1.0 - index as f64;
        let y = VERSION_PADDING + row_from_bottom * VERSION_ROW_HEIGHT;
        place(label, CONTENT_INSET, y, value_x - CONTENT_INSET);
        view.addSubview(label);
        let value = label_of(mtm, &version.number);
        place(&value, value_x, y, value_width);
        view.addSubview(&value);
    }
    if let Some(button) = copy_button(mtm, target, wording, height) {
        view.addSubview(&button);
    }
    view
}

fn copy_button(
    mtm: MainThreadMarker,
    target: &Target,
    wording: Wording,
    row_height: f64,
) -> Option<Retained<NSButton>> {
    let description = NSString::from_str(wording.copy);
    let symbol = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(COPY_SYMBOL),
        Some(&description),
    )?;
    let button = unsafe {
        NSButton::buttonWithImage_target_action(
            &symbol,
            Some(target),
            Some(sel!(copyVersions:)),
            mtm,
        )
    };
    button.setBordered(false);
    button.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
    button.setToolTip(Some(&description));
    let x = MENU_WIDTH - CONTENT_INSET - COPY_BUTTON_SIDE;
    let y = (row_height - COPY_BUTTON_SIDE) / 2.0;
    button.setFrame(NSRect::new(
        NSPoint::new(x, y),
        NSSize::new(COPY_BUTTON_SIDE, COPY_BUTTON_SIDE),
    ));
    button.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
    Some(button)
}

fn label_of(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    label.setFont(Some(&NSFont::systemFontOfSize(13.0)));
    label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    label
}

fn widest(labels: &[Retained<NSTextField>]) -> f64 {
    labels
        .iter()
        .map(|label| label.intrinsicContentSize().width)
        .fold(0.0, f64::max)
}

fn place(label: &NSTextField, x: f64, y: f64, width: f64) {
    label.setFrame(NSRect::new(
        NSPoint::new(x, y),
        NSSize::new(width, VERSION_ROW_HEIGHT - 2.0),
    ));
}

pub(crate) fn image_of(bytes: &[u8], side: f64) -> Option<Retained<NSImage>> {
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))?;
    image.setSize(NSSize::new(side, side));
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_bar::Location;

    #[test]
    fn every_plain_action_survives_its_round_trip_through_a_tag() {
        for action in PLAIN_ACTIONS {
            assert_eq!(plain_action_of_tag(tag_of(&action)), Some(action));
        }
        assert_eq!(plain_action_of_tag(-1), None);
        assert_eq!(plain_action_of_tag(PLAIN_ACTIONS.len() as isize), None);
    }

    #[test]
    fn a_company_without_places_still_clocks_in_once() {
        let attendance = |locations: Vec<Location>| Attendance {
            next_kind: ClockKind::ClockIn,
            locations,
            asks_first: false,
            worked_seconds: None,
            current_location_id: None,
        };
        assert_eq!(
            clock_in_location_ids(&attendance(Vec::new())),
            vec![String::new()]
        );
        let office = Location {
            id: "office".into(),
            name: "Office".into(),
        };
        assert_eq!(
            clock_in_location_ids(&attendance(vec![office])),
            vec!["office".to_string()]
        );
    }
}
