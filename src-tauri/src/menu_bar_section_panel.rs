use crate::{
    menu_bar::Action,
    menu_bar_native::{draw_highlight, MENU_WIDTH},
    menu_bar_section_views::{draw_row, row_height, Palette},
    menu_bar_sections::{OpenRequest, Row, Section},
};
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol},
    sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSEvent, NSMenu, NSMenuItem, NSResponder, NSScrollView,
    NSTrackingArea, NSTrackingAreaOptions, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::{cell::Cell, rc::Rc};

const MAX_LIST_HEIGHT: f64 = 400.0;

pub fn has_panel(section: &Section) -> bool {
    section.see_all.is_some() && !section.all_rows.is_empty()
}

pub fn attach(
    mtm: MainThreadMarker,
    header: &NSMenuItem,
    section: &Section,
    open_in_app: &'static str,
    perform: &Rc<dyn Fn(Action)>,
) {
    if !has_panel(section) {
        return;
    }
    header.setSubmenu(Some(&panel_menu(mtm, section, open_in_app, perform)));
    header.setEnabled(true);
}

fn panel_menu(
    mtm: MainThreadMarker,
    section: &Section,
    open_in_app: &'static str,
    perform: &Rc<dyn Fn(Action)>,
) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    menu.addItem(&list_item(mtm, section, perform));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.addItem(&open_in_app_item(mtm, section, open_in_app, perform));
    menu
}

fn list_item(
    mtm: MainThreadMarker,
    section: &Section,
    perform: &Rc<dyn Fn(Action)>,
) -> Retained<NSMenuItem> {
    let frame = rect_of(0.0, MENU_WIDTH, list_height(&section.all_rows));
    let scroll_view = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
    scroll_view.setHasVerticalScroller(true);
    scroll_view.setDrawsBackground(false);
    scroll_view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    let width = scroll_view.contentSize().width;
    scroll_view.setDocumentView(Some(&list_view(mtm, section, width, perform)));
    let item = NSMenuItem::new(mtm);
    item.setTitle(&NSString::from_str(&section.title));
    item.setEnabled(true);
    item.setView(Some(&scroll_view));
    item
}

fn list_view(
    mtm: MainThreadMarker,
    section: &Section,
    width: f64,
    perform: &Rc<dyn Fn(Action)>,
) -> Retained<ListView> {
    let list = ListView::new(mtm, rect_of(0.0, width, content_height(&section.all_rows)));
    let mut top = 0.0;
    for row in &section.all_rows {
        let height = row_height(row);
        let request = row_request(&section.id, row);
        let view = RowView::new(
            mtm,
            rect_of(top, width, height),
            row.clone(),
            request,
            perform.clone(),
        );
        list.addSubview(&view);
        top += height;
    }
    list
}

fn open_in_app_item(
    mtm: MainThreadMarker,
    section: &Section,
    open_in_app: &'static str,
    perform: &Rc<dyn Fn(Action)>,
) -> Retained<NSMenuItem> {
    let opener = SectionOpener::new(mtm, section_request(&section.id), perform.clone());
    let item = NSMenuItem::new(mtm);
    item.setTitle(&NSString::from_str(open_in_app));
    item.setEnabled(true);
    unsafe {
        item.setTarget(Some(&opener));
        item.setAction(Some(sel!(open:)));
        item.setRepresentedObject(Some(&opener));
    }
    item
}

fn content_height(rows: &[Row]) -> f64 {
    rows.iter().map(row_height).sum()
}

fn list_height(rows: &[Row]) -> f64 {
    content_height(rows).min(MAX_LIST_HEIGHT)
}

fn row_request(section: &str, row: &Row) -> OpenRequest {
    OpenRequest {
        section: section.to_string(),
        row_id: Some(row.id.clone()),
    }
}

fn section_request(section: &str) -> OpenRequest {
    OpenRequest {
        section: section.to_string(),
        row_id: None,
    }
}

fn rect_of(top: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(0.0, top), NSSize::new(width, height))
}

fn root_menu_of(view: &NSView) -> Option<Retained<NSMenu>> {
    let mut menu = view
        .enclosingMenuItem()
        .and_then(|item| unsafe { item.menu() })?;
    while let Some(parent) = unsafe { menu.supermenu() } {
        menu = parent;
    }
    Some(menu)
}

struct OpenerState {
    request: OpenRequest,
    perform: Rc<dyn Fn(Action)>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarSectionOpener"]
    #[ivars = OpenerState]
    struct SectionOpener;

    impl SectionOpener {
        #[unsafe(method(open:))]
        fn open(&self, _sender: &NSMenuItem) {
            (self.ivars().perform)(Action::OpenSection(self.ivars().request.clone()));
        }
    }

    unsafe impl NSObjectProtocol for SectionOpener {}
);

impl SectionOpener {
    fn new(
        mtm: MainThreadMarker,
        request: OpenRequest,
        perform: Rc<dyn Fn(Action)>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(OpenerState { request, perform });
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarSectionPanelList"]
    struct ListView;

    impl ListView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(viewDidMoveToWindow))]
        fn view_did_move_to_window(&self) {
            self.scrollPoint(NSPoint::new(0.0, 0.0));
        }
    }
);

impl ListView {
    fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        view
    }
}

struct RowState {
    row: Row,
    request: OpenRequest,
    perform: Rc<dyn Fn(Action)>,
    is_hovered: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarSectionPanelRow"]
    #[ivars = RowState]
    struct RowView;

    impl RowView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            self.show_hovered(true);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.show_hovered(false);
        }

        #[unsafe(method(viewDidMoveToWindow))]
        fn view_did_move_to_window(&self) {
            self.show_hovered(false);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            self.open();
        }
    }
);

impl RowView {
    fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        row: Row,
        request: OpenRequest,
        perform: Rc<dyn Fn(Action)>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RowState {
            row,
            request,
            perform,
            is_hovered: Cell::new(false),
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        view.addTrackingArea(&hover_area(&view));
        view
    }

    fn show_hovered(&self, is_hovered: bool) {
        if self.ivars().is_hovered.replace(is_hovered) != is_hovered {
            self.setNeedsDisplay(true);
        }
    }

    fn open(&self) {
        self.show_hovered(false);
        if let Some(menu) = root_menu_of(self) {
            menu.cancelTracking();
        }
        (self.ivars().perform)(Action::OpenSection(self.ivars().request.clone()));
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let is_highlighted = self.ivars().is_hovered.get();
        if is_highlighted {
            draw_highlight(bounds);
        }
        draw_row(
            &self.ivars().row,
            bounds.size.width,
            bounds.size.height,
            &Palette { is_highlighted },
        );
    }
}

fn hover_area(owner: &RowView) -> Retained<NSTrackingArea> {
    let options = NSTrackingAreaOptions::MouseEnteredAndExited
        | NSTrackingAreaOptions::ActiveAlways
        | NSTrackingAreaOptions::InVisibleRect;
    unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            owner.bounds(),
            options,
            Some(owner),
            None,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_bar_sections::Marker;

    fn row(id: &str) -> Row {
        Row {
            id: id.into(),
            marker: Marker::Dot { is_filled: false },
            title: "분기 예산 검토".into(),
            is_strong: false,
            note: None,
            detail: None,
        }
    }

    fn rows(count: usize) -> Vec<Row> {
        (0..count)
            .map(|index| row(&format!("task-{index}")))
            .collect()
    }

    fn section(see_all: Option<&str>, all_rows: Vec<Row>) -> Section {
        Section {
            id: "work".into(),
            title: "이번 주 내 업무".into(),
            see_all: see_all.map(str::to_string),
            empty_text: None,
            rows: Vec::new(),
            all_rows,
        }
    }

    #[test]
    fn a_panel_needs_a_see_all_label_and_rows_to_show() {
        assert!(has_panel(&section(Some("모두 보기"), rows(1))));
        assert!(!has_panel(&section(None, rows(1))));
        assert!(!has_panel(&section(Some("모두 보기"), Vec::new())));
    }

    #[test]
    fn the_list_grows_with_its_rows_until_it_scrolls() {
        let one_row = row_height(&row("task-1"));
        assert_eq!(list_height(&rows(1)), one_row);
        assert_eq!(list_height(&rows(15)), 15.0 * one_row);
        assert!(15.0 * one_row <= MAX_LIST_HEIGHT);
        assert!(16.0 * one_row > MAX_LIST_HEIGHT);
        assert_eq!(list_height(&rows(16)), MAX_LIST_HEIGHT);
        assert_eq!(list_height(&rows(40)), MAX_LIST_HEIGHT);
    }

    #[test]
    fn a_panel_row_opens_itself_and_the_bottom_item_opens_its_section() {
        assert_eq!(
            row_request("work", &row("task-7")),
            OpenRequest {
                section: "work".into(),
                row_id: Some("task-7".into())
            }
        );
        assert_eq!(
            section_request("work"),
            OpenRequest {
                section: "work".into(),
                row_id: None
            }
        );
    }
}
