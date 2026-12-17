use crate::{
    menu_bar::{Action, Attendance, ClockKind, Location},
    menu_bar_native::{draw_highlight, CONTENT_INSET, MENU_WIDTH},
    menu_bar_section_views::{draw_in_line, font_of, truncating_text, Weight},
};
use objc2::{
    define_class, msg_send, rc::Retained, runtime::NSObject, sel, DefinedClass, MainThreadMarker,
    MainThreadOnly,
};
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing, NSAutoresizingMaskOptions, NSBezierPath, NSColor,
    NSLineCapStyle, NSLineJoinStyle, NSMenu, NSMenuItem, NSResponder, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::{cell::RefCell, rc::Rc};

const ROW_HEIGHT: f64 = 22.0;
const FONT_SIZE: f64 = 13.0;
const CHEVRON_WIDTH: f64 = 4.0;
const CHEVRON_HALF_HEIGHT: f64 = 4.0;
const CHEVRON_LINE_WIDTH: f64 = 1.6;
const CHEVRON_GAP: f64 = 8.0;
const NAME_GAP: f64 = 12.0;

#[derive(Debug, Clone, PartialEq, Eq)]
struct MoveChoices {
    current_name: String,
    destinations: Vec<Location>,
}

fn move_choices(attendance: Option<&Attendance>) -> Option<MoveChoices> {
    let attendance = attendance?;
    if attendance.next_kind != ClockKind::ClockOut {
        return None;
    }
    let current_id = attendance.current_location_id.as_deref()?;
    let current = attendance
        .locations
        .iter()
        .find(|location| location.id == current_id)?;
    let destinations: Vec<Location> = attendance
        .locations
        .iter()
        .filter(|location| location.id != current_id)
        .cloned()
        .collect();
    if destinations.is_empty() {
        return None;
    }
    Some(MoveChoices {
        current_name: current.name.clone(),
        destinations,
    })
}

struct MoveTargetState {
    perform: Rc<dyn Fn(Action)>,
    destination_ids: RefCell<Vec<String>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarMoveTarget"]
    #[ivars = MoveTargetState]
    struct MoveTarget;

    impl MoveTarget {
        #[unsafe(method(moveTo:))]
        fn move_to(&self, sender: &NSMenuItem) {
            let location_id = {
                let destination_ids = self.ivars().destination_ids.borrow();
                let Some(location_id) = usize::try_from(sender.tag())
                    .ok()
                    .and_then(|index| destination_ids.get(index))
                else {
                    return;
                };
                location_id.clone()
            };
            (self.ivars().perform)(Action::ClockIn {
                location_id,
                asks_first: false,
            });
        }
    }
);

impl MoveTarget {
    fn new(mtm: MainThreadMarker, perform: Rc<dyn Fn(Action)>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(MoveTargetState {
            perform,
            destination_ids: RefCell::new(Vec::new()),
        });
        unsafe { msg_send![super(this), init] }
    }
}

struct MoveRowState {
    title: &'static str,
    current_name: RefCell<String>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarMoveRowView"]
    #[ivars = MoveRowState]
    struct MoveRowView;

    impl MoveRowView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }
    }
);

impl MoveRowView {
    fn new(mtm: MainThreadMarker, title: &'static str) -> Retained<Self> {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(MENU_WIDTH, ROW_HEIGHT));
        let this = Self::alloc(mtm).set_ivars(MoveRowState {
            title,
            current_name: RefCell::new(String::new()),
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        view
    }

    fn show_current_name(&self, current_name: &str) {
        *self.ivars().current_name.borrow_mut() = current_name.to_string();
        self.setNeedsDisplay(true);
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let width = bounds.size.width;
        let is_highlighted = self
            .enclosingMenuItem()
            .is_some_and(|item| item.isHighlighted());
        if is_highlighted {
            draw_highlight(bounds);
        }
        let (title_color, name_color) = if is_highlighted {
            (
                NSColor::selectedMenuItemTextColor(),
                NSColor::selectedMenuItemTextColor(),
            )
        } else {
            (NSColor::labelColor(), NSColor::secondaryLabelColor())
        };
        let chevron_left = width - CONTENT_INSET - CHEVRON_WIDTH;
        draw_chevron(chevron_left, &name_color);
        let font = font_of(FONT_SIZE, Weight::Regular);
        let title = truncating_text(self.ivars().title, &font, &title_color);
        let title_width = title.size().width;
        draw_in_line(&title, CONTENT_INSET, title_width, 0.0, ROW_HEIGHT);
        let name = truncating_text(&self.ivars().current_name.borrow(), &font, &name_color);
        let name_room = chevron_left - CHEVRON_GAP - (CONTENT_INSET + title_width + NAME_GAP);
        let name_width = name.size().width.min(name_room);
        let name_left = chevron_left - CHEVRON_GAP - name_width;
        draw_in_line(&name, name_left, name_width, 0.0, ROW_HEIGHT);
    }
}

fn draw_chevron(left: f64, color: &NSColor) {
    let middle = ROW_HEIGHT / 2.0;
    let path = NSBezierPath::bezierPath();
    path.moveToPoint(NSPoint::new(left, middle - CHEVRON_HALF_HEIGHT));
    path.lineToPoint(NSPoint::new(left + CHEVRON_WIDTH, middle));
    path.lineToPoint(NSPoint::new(left, middle + CHEVRON_HALF_HEIGHT));
    path.setLineWidth(CHEVRON_LINE_WIDTH);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    color.setStroke();
    path.stroke();
}

pub struct MoveRow {
    item: Retained<NSMenuItem>,
    view: Retained<MoveRowView>,
    target: Retained<MoveTarget>,
    shown: RefCell<Option<MoveChoices>>,
}

impl MoveRow {
    pub fn new(mtm: MainThreadMarker, title: &'static str, perform: Rc<dyn Fn(Action)>) -> Self {
        let view = MoveRowView::new(mtm, title);
        let item = NSMenuItem::new(mtm);
        item.setTitle(&NSString::from_str(title));
        item.setEnabled(true);
        item.setView(Some(&view));
        item.setHidden(true);
        Self {
            item,
            view,
            target: MoveTarget::new(mtm, perform),
            shown: RefCell::new(None),
        }
    }

    pub fn item(&self) -> &NSMenuItem {
        &self.item
    }

    pub fn show(&self, mtm: MainThreadMarker, attendance: Option<&Attendance>) {
        let choices = move_choices(attendance);
        if *self.shown.borrow() == choices {
            return;
        }
        self.item.setHidden(choices.is_none());
        if let Some(choices) = &choices {
            self.view.show_current_name(&choices.current_name);
            self.item
                .setSubmenu(Some(&self.destinations_submenu(mtm, &choices.destinations)));
            *self.target.ivars().destination_ids.borrow_mut() = choices
                .destinations
                .iter()
                .map(|location| location.id.clone())
                .collect();
        }
        *self.shown.borrow_mut() = choices;
    }

    fn destinations_submenu(
        &self,
        mtm: MainThreadMarker,
        destinations: &[Location],
    ) -> Retained<NSMenu> {
        let submenu = NSMenu::new(mtm);
        submenu.setAutoenablesItems(false);
        for (index, location) in destinations.iter().enumerate() {
            let item = NSMenuItem::new(mtm);
            item.setTitle(&NSString::from_str(&location.name));
            item.setEnabled(true);
            unsafe {
                item.setTarget(Some(&self.target));
                item.setAction(Some(sel!(moveTo:)));
            }
            item.setTag(isize::try_from(index).unwrap_or(-1));
            submenu.addItem(&item);
        }
        submenu
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(id: &str, name: &str) -> Location {
        Location {
            id: id.into(),
            name: name.into(),
        }
    }

    fn attendance(
        next_kind: ClockKind,
        current: Option<&str>,
        places: Vec<Location>,
    ) -> Attendance {
        Attendance {
            next_kind,
            locations: places,
            asks_first: true,
            worked_seconds: None,
            current_location_id: current.map(str::to_string),
        }
    }

    fn two_places() -> Vec<Location> {
        vec![place("office", "본사"), place("home", "재택")]
    }

    #[test]
    fn a_person_at_work_can_move_to_any_other_place() {
        let working = attendance(ClockKind::ClockOut, Some("office"), two_places());
        assert_eq!(
            move_choices(Some(&working)),
            Some(MoveChoices {
                current_name: "본사".into(),
                destinations: vec![place("home", "재택")],
            })
        );
    }

    #[test]
    fn no_move_without_a_known_place_and_another_one() {
        let not_working = attendance(ClockKind::ClockIn, Some("office"), two_places());
        assert_eq!(move_choices(Some(&not_working)), None);
        let unknown = attendance(ClockKind::ClockOut, None, two_places());
        assert_eq!(move_choices(Some(&unknown)), None);
        let gone = attendance(ClockKind::ClockOut, Some("branch"), two_places());
        assert_eq!(move_choices(Some(&gone)), None);
        let alone = attendance(
            ClockKind::ClockOut,
            Some("office"),
            vec![place("office", "본사")],
        );
        assert_eq!(move_choices(Some(&alone)), None);
        assert_eq!(move_choices(None), None);
    }
}
