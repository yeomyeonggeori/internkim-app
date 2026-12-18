use crate::{
    menu_bar::Action,
    menu_bar_native::{
        draw_highlight, submenu_chevron, CONTENT_INSET, MENU_WIDTH, SUBMENU_SYMBOL_SIDE,
    },
    menu_bar_section_panel,
    menu_bar_sections::{BadgeVariant, Marker, Note, OpenRequest, Row, Section, Tone},
};
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject},
    DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSAccessibility, NSAttributedStringNSStringDrawing, NSAutoresizingMaskOptions, NSBezierPath,
    NSColor, NSEvent, NSFont, NSFontAttributeName, NSFontWeightMedium, NSFontWeightRegular,
    NSFontWeightSemibold, NSForegroundColorAttributeName, NSImageView, NSLineBreakMode, NSMenu,
    NSMenuItem, NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSResponder, NSView,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSPoint, NSRect, NSSize, NSString};
use std::{cell::RefCell, rc::Rc};

const HEADER_HEIGHT: f64 = 22.0;
const EMPTY_HEIGHT: f64 = 24.0;
const ROW_PADDING: f64 = 5.0;
const TITLE_LINE_HEIGHT: f64 = 16.0;
const DETAIL_GAP: f64 = 1.0;
const DETAIL_LINE_HEIGHT: f64 = 15.0;
const HEADER_FONT_SIZE: f64 = 11.0;
const TITLE_FONT_SIZE: f64 = 13.0;
const DETAIL_FONT_SIZE: f64 = 12.0;
const NOTE_FONT_SIZE: f64 = 11.0;
const MARKER_GAP: f64 = 10.0;
const NOTE_GAP: f64 = 8.0;
const DOT_DIAMETER: f64 = 8.0;
const RING_WIDTH: f64 = 1.5;
const BADGE_HEIGHT: f64 = 16.0;
const BADGE_PADDING: f64 = 6.0;
const BADGE_MIN_WIDTH: f64 = 34.0;
const BADGE_RADIUS: f64 = 6.0;
const BADGE_BORDER_WIDTH: f64 = 1.0;
const BADGE_BORDER_OPACITY: f64 = 0.5;
const BADGE_OUTLINE_OPACITY: f64 = 0.2;
const BADGE_SECONDARY_OPACITY: f64 = 0.08;
const BADGE_DESTRUCTIVE_OPACITY: f64 = 0.12;
const BADGE_HIGHLIGHTED_OPACITY: f64 = 0.25;
const BAR_WIDTH: f64 = 3.0;
const BAR_GAP: f64 = 7.0;
const TIME_WIDTH: f64 = 38.0;

enum Content {
    Header {
        section: String,
        title: String,
        see_all: Option<String>,
        has_panel: bool,
    },
    Row {
        section: String,
        row: Row,
    },
    Empty {
        text: String,
    },
}

impl Content {
    fn height(&self) -> f64 {
        match self {
            Content::Header { .. } => HEADER_HEIGHT,
            Content::Row { row, .. } => row_height(row),
            Content::Empty { .. } => EMPTY_HEIGHT,
        }
    }

    fn open_request(&self) -> Option<OpenRequest> {
        match self {
            Content::Header { section, .. } => Some(OpenRequest {
                section: section.clone(),
                row_id: None,
            }),
            Content::Row { section, row } => Some(OpenRequest {
                section: section.clone(),
                row_id: Some(row.id.clone()),
            }),
            Content::Empty { .. } => None,
        }
    }
}

struct LineState {
    content: Content,
    perform: Rc<dyn Fn(Action)>,
    chevron: Option<Retained<NSImageView>>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InternkimMenuBarSectionLineView"]
    #[ivars = LineState]
    struct SectionLineView;

    impl SectionLineView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            self.open();
        }
    }
);

impl SectionLineView {
    fn new(mtm: MainThreadMarker, content: Content, perform: Rc<dyn Fn(Action)>) -> Retained<Self> {
        let frame = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(MENU_WIDTH, content.height()),
        );
        let chevron = matches!(
            content,
            Content::Header {
                has_panel: true,
                ..
            }
        )
        .then(|| submenu_chevron(mtm, content.height()))
        .flatten();
        let this = Self::alloc(mtm).set_ivars(LineState {
            content,
            perform,
            chevron: chevron.clone(),
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        if let Some(chevron) = &chevron {
            view.addSubview(chevron);
        }
        view
    }

    fn open(&self) {
        let Some(request) = self.ivars().content.open_request() else {
            return;
        };
        if let Some(menu) = self
            .enclosingMenuItem()
            .and_then(|item| unsafe { item.menu() })
        {
            menu.cancelTracking();
        }
        (self.ivars().perform)(Action::OpenSection(request));
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let is_highlighted = self
            .enclosingMenuItem()
            .is_some_and(|item| item.isHighlighted());
        if is_highlighted {
            draw_highlight(bounds);
        }
        let palette = Palette { is_highlighted };
        let width = bounds.size.width;
        if let Some(chevron) = &self.ivars().chevron {
            chevron.setContentTintColor(Some(&palette.secondary()));
        }
        match &self.ivars().content {
            Content::Header {
                title,
                see_all,
                has_panel,
                ..
            } => {
                let chevron_room = if *has_panel {
                    SUBMENU_SYMBOL_SIDE + NOTE_GAP
                } else {
                    0.0
                };
                let right = width - CONTENT_INSET - chevron_room;
                draw_header(title, see_all.as_deref(), right, &palette)
            }
            Content::Row { row, .. } => draw_row(row, width, bounds.size.height, &palette),
            Content::Empty { text } => draw_empty(text, width, &palette),
        }
    }
}

pub(crate) struct Palette {
    pub(crate) is_highlighted: bool,
}

impl Palette {
    fn or_selected(&self, color: Retained<NSColor>) -> Retained<NSColor> {
        if self.is_highlighted {
            return NSColor::selectedMenuItemTextColor();
        }
        color
    }

    fn label(&self) -> Retained<NSColor> {
        self.or_selected(NSColor::labelColor())
    }

    fn secondary(&self) -> Retained<NSColor> {
        self.or_selected(NSColor::secondaryLabelColor())
    }

    fn accent(&self) -> Retained<NSColor> {
        self.or_selected(NSColor::systemBlueColor())
    }

    fn tone(&self, tone: Tone) -> Retained<NSColor> {
        self.or_selected(match tone {
            Tone::Quiet => NSColor::secondaryLabelColor(),
            Tone::Accent => NSColor::systemBlueColor(),
            Tone::Urgent => NSColor::systemRedColor(),
        })
    }

    fn badge(&self, tone: Tone, variant: Option<BadgeVariant>) -> BadgePaint {
        if self.is_highlighted {
            return self.highlighted_badge(variant);
        }
        let label = NSColor::labelColor();
        let red = NSColor::systemRedColor();
        match variant {
            None => BadgePaint::outlined(self.tone(tone), BADGE_BORDER_OPACITY),
            Some(BadgeVariant::Outline) => BadgePaint::outlined(label, BADGE_OUTLINE_OPACITY),
            Some(BadgeVariant::Default) => BadgePaint {
                text: NSColor::textBackgroundColor(),
                fill: Some(label),
                border: None,
            },
            Some(BadgeVariant::Secondary) => BadgePaint::tinted(label, BADGE_SECONDARY_OPACITY),
            Some(BadgeVariant::Destructive) => BadgePaint::tinted(red, BADGE_DESTRUCTIVE_OPACITY),
        }
    }

    fn highlighted_badge(&self, variant: Option<BadgeVariant>) -> BadgePaint {
        let selected = NSColor::selectedMenuItemTextColor();
        match variant {
            None | Some(BadgeVariant::Outline) => {
                BadgePaint::outlined(selected, BADGE_BORDER_OPACITY)
            }
            Some(_) => BadgePaint::tinted(selected, BADGE_HIGHLIGHTED_OPACITY),
        }
    }

    fn time(&self, tone: Tone) -> Retained<NSColor> {
        match tone {
            Tone::Quiet => self.label(),
            _ => self.tone(tone),
        }
    }

    fn bar(&self, tone: Tone) -> Retained<NSColor> {
        match tone {
            Tone::Quiet => self.or_selected(NSColor::tertiaryLabelColor()),
            _ => self.tone(tone),
        }
    }
}

struct BadgePaint {
    text: Retained<NSColor>,
    fill: Option<Retained<NSColor>>,
    border: Option<Retained<NSColor>>,
}

impl BadgePaint {
    fn outlined(color: Retained<NSColor>, border_opacity: f64) -> Self {
        Self {
            border: Some(color.colorWithAlphaComponent(border_opacity)),
            fill: None,
            text: color,
        }
    }

    fn tinted(color: Retained<NSColor>, fill_opacity: f64) -> Self {
        Self {
            fill: Some(color.colorWithAlphaComponent(fill_opacity)),
            border: None,
            text: color,
        }
    }
}

struct SectionMenu {
    menu: Retained<NSMenu>,
    anchor: Retained<NSMenuItem>,
    perform: Rc<dyn Fn(Action)>,
    open_in_app: &'static str,
    shown: Vec<Section>,
    items: Vec<Retained<NSMenuItem>>,
}

impl SectionMenu {
    fn replace(&mut self, mtm: MainThreadMarker, sections: Vec<Section>) {
        if self.shown == sections {
            return;
        }
        for item in self.items.drain(..) {
            self.menu.removeItem(&item);
        }
        let first = self.menu.indexOfItem(&self.anchor) + 1;
        let items: Vec<Retained<NSMenuItem>> = sections
            .iter()
            .flat_map(|section| items_of(mtm, section, self.open_in_app, &self.perform))
            .collect();
        for (offset, item) in (0..).zip(&items) {
            self.menu.insertItem_atIndex(item, first + offset);
        }
        self.items = items;
        self.shown = sections;
    }
}

thread_local! {
    static SECTION_MENU: RefCell<Option<SectionMenu>> = const { RefCell::new(None) };
}

pub fn install(
    menu: Retained<NSMenu>,
    anchor: Retained<NSMenuItem>,
    perform: Rc<dyn Fn(Action)>,
    open_in_app: &'static str,
) {
    SECTION_MENU.with_borrow_mut(|slot| {
        *slot = Some(SectionMenu {
            menu,
            anchor,
            perform,
            open_in_app,
            shown: Vec::new(),
            items: Vec::new(),
        });
    });
}

pub fn show(sections: Vec<Section>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(sections) = menu_bar_section_panel::sections_to_apply(sections) else {
        return;
    };
    SECTION_MENU.with_borrow_mut(|slot| {
        if let Some(section_menu) = slot {
            section_menu.replace(mtm, sections);
        }
    });
}

fn items_of(
    mtm: MainThreadMarker,
    section: &Section,
    open_in_app: &'static str,
    perform: &Rc<dyn Fn(Action)>,
) -> Vec<Retained<NSMenuItem>> {
    let has_panel = menu_bar_section_panel::has_panel(section);
    let header = Content::Header {
        section: section.id.clone(),
        title: section.title.clone(),
        see_all: section.see_all.clone(),
        has_panel,
    };
    let rows = section.rows.iter().map(|row| {
        let content = Content::Row {
            section: section.id.clone(),
            row: row.clone(),
        };
        line_item(mtm, row_label(row), content, perform)
    });
    let empty = section
        .empty_text
        .as_ref()
        .filter(|_| section.rows.is_empty())
        .map(|text| {
            let content = Content::Empty { text: text.clone() };
            line_item(mtm, text, content, perform)
        });
    let header = line_item(mtm, &section.title, header, perform);
    if has_panel {
        menu_bar_section_panel::attach(mtm, &header, section, open_in_app, perform);
    }
    std::iter::once(header)
        .chain(rows)
        .chain(empty)
        .chain(std::iter::once(NSMenuItem::separatorItem(mtm)))
        .collect()
}

fn line_item(
    mtm: MainThreadMarker,
    title: &str,
    content: Content,
    perform: &Rc<dyn Fn(Action)>,
) -> Retained<NSMenuItem> {
    let is_clickable = content.open_request().is_some();
    let view = SectionLineView::new(mtm, content, perform.clone());
    let item = NSMenuItem::new(mtm);
    item.setAccessibilityLabel(Some(&NSString::from_str(title)));
    item.setEnabled(is_clickable);
    item.setView(Some(&view));
    item
}

pub(crate) fn row_label(row: &Row) -> &str {
    &row.title
}

pub(crate) fn row_height(row: &Row) -> f64 {
    let detail = if row.detail.is_some() {
        DETAIL_GAP + DETAIL_LINE_HEIGHT
    } else {
        0.0
    };
    ROW_PADDING * 2.0 + TITLE_LINE_HEIGHT + detail
}

fn draw_header(title: &str, see_all: Option<&str>, right: f64, palette: &Palette) {
    let see_all_left = see_all.map_or(right + NOTE_GAP, |see_all| {
        let text = truncating_text(
            see_all,
            &font_of(HEADER_FONT_SIZE, Weight::Regular),
            &palette.accent(),
        );
        let left = right - text.size().width;
        draw_in_line(&text, left, text.size().width, 0.0, HEADER_HEIGHT);
        left
    });
    let title = truncating_text(
        title,
        &font_of(HEADER_FONT_SIZE, Weight::Semibold),
        &palette.secondary(),
    );
    let title_width = see_all_left - NOTE_GAP - CONTENT_INSET;
    draw_in_line(&title, CONTENT_INSET, title_width, 0.0, HEADER_HEIGHT);
}

pub(crate) fn draw_row(row: &Row, width: f64, height: f64, palette: &Palette) {
    let marker_width = draw_marker(&row.marker, row.is_strong, height, palette);
    let text_left = CONTENT_INSET + marker_width + MARKER_GAP;
    let note_left = row
        .note
        .as_ref()
        .map_or(width - CONTENT_INSET + NOTE_GAP, |note| {
            draw_note(note, width, palette)
        });
    let weight = if row.is_strong {
        Weight::Semibold
    } else {
        Weight::Regular
    };
    let title = truncating_text(
        &row.title,
        &font_of(TITLE_FONT_SIZE, weight),
        &palette.label(),
    );
    let title_width = note_left - NOTE_GAP - text_left;
    draw_in_line(
        &title,
        text_left,
        title_width,
        ROW_PADDING,
        TITLE_LINE_HEIGHT,
    );
    let Some(detail) = row.detail.as_deref() else {
        return;
    };
    let detail = truncating_text(
        detail,
        &font_of(DETAIL_FONT_SIZE, Weight::Regular),
        &palette.secondary(),
    );
    let detail_top = ROW_PADDING + TITLE_LINE_HEIGHT + DETAIL_GAP;
    let detail_width = width - CONTENT_INSET - text_left;
    draw_in_line(
        &detail,
        text_left,
        detail_width,
        detail_top,
        DETAIL_LINE_HEIGHT,
    );
}

fn draw_note(note: &Note, width: f64, palette: &Palette) -> f64 {
    let text = truncating_text(
        &note.text,
        &font_of(NOTE_FONT_SIZE, Weight::Regular),
        &palette.tone(note.tone),
    );
    let left = width - CONTENT_INSET - text.size().width;
    draw_in_line(
        &text,
        left,
        text.size().width,
        ROW_PADDING,
        TITLE_LINE_HEIGHT,
    );
    left
}

fn draw_empty(text: &str, width: f64, palette: &Palette) {
    let text = truncating_text(
        text,
        &font_of(DETAIL_FONT_SIZE, Weight::Regular),
        &palette.secondary(),
    );
    let text_width = width - 2.0 * CONTENT_INSET;
    draw_in_line(&text, CONTENT_INSET, text_width, 0.0, EMPTY_HEIGHT);
}

fn draw_marker(marker: &Marker, is_strong: bool, height: f64, palette: &Palette) -> f64 {
    match marker {
        Marker::Dot { is_filled } => draw_dot(*is_filled, palette),
        Marker::Badge {
            text,
            tone,
            variant,
        } => draw_badge(text, &palette.badge(*tone, *variant)),
        Marker::Time { text, tone } => draw_time(text, *tone, is_strong, height, palette),
    }
}

fn draw_dot(is_filled: bool, palette: &Palette) -> f64 {
    let top = ROW_PADDING + (TITLE_LINE_HEIGHT - DOT_DIAMETER) / 2.0;
    let color = palette.accent();
    if is_filled {
        let rect = rect_of(CONTENT_INSET, top, DOT_DIAMETER, DOT_DIAMETER);
        color.setFill();
        NSBezierPath::bezierPathWithOvalInRect(rect).fill();
        return DOT_DIAMETER;
    }
    let half_ring = RING_WIDTH / 2.0;
    let side = DOT_DIAMETER - RING_WIDTH;
    let ring = NSBezierPath::bezierPathWithOvalInRect(rect_of(
        CONTENT_INSET + half_ring,
        top + half_ring,
        side,
        side,
    ));
    ring.setLineWidth(RING_WIDTH);
    color.setStroke();
    ring.stroke();
    DOT_DIAMETER
}

fn draw_badge(text: &str, paint: &BadgePaint) -> f64 {
    let text = truncating_text(text, &font_of(NOTE_FONT_SIZE, Weight::Medium), &paint.text);
    let text_width = text.size().width;
    let badge_width = (text_width + 2.0 * BADGE_PADDING).max(BADGE_MIN_WIDTH);
    let top = ROW_PADDING + (TITLE_LINE_HEIGHT - BADGE_HEIGHT) / 2.0;
    if let Some(fill) = &paint.fill {
        let shape = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            rect_of(CONTENT_INSET, top, badge_width, BADGE_HEIGHT),
            BADGE_RADIUS,
            BADGE_RADIUS,
        );
        fill.setFill();
        shape.fill();
    }
    if let Some(border) = &paint.border {
        let half_border = BADGE_BORDER_WIDTH / 2.0;
        let outline = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            rect_of(
                CONTENT_INSET + half_border,
                top + half_border,
                badge_width - BADGE_BORDER_WIDTH,
                BADGE_HEIGHT - BADGE_BORDER_WIDTH,
            ),
            BADGE_RADIUS,
            BADGE_RADIUS,
        );
        outline.setLineWidth(BADGE_BORDER_WIDTH);
        border.setStroke();
        outline.stroke();
    }
    let text_left = CONTENT_INSET + (badge_width - text_width) / 2.0;
    draw_in_line(&text, text_left, text_width, top, BADGE_HEIGHT);
    badge_width
}

fn draw_time(text: &str, tone: Tone, is_strong: bool, height: f64, palette: &Palette) -> f64 {
    let bar = rect_of(
        CONTENT_INSET,
        ROW_PADDING,
        BAR_WIDTH,
        height - 2.0 * ROW_PADDING,
    );
    palette.bar(tone).setFill();
    let radius = BAR_WIDTH / 2.0;
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bar, radius, radius).fill();
    let weight = if is_strong {
        unsafe { NSFontWeightSemibold }
    } else {
        unsafe { NSFontWeightRegular }
    };
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(TITLE_FONT_SIZE, weight);
    let text = truncating_text(text, &font, &palette.time(tone));
    let text_left = CONTENT_INSET + BAR_WIDTH + BAR_GAP;
    draw_in_line(&text, text_left, TIME_WIDTH, ROW_PADDING, TITLE_LINE_HEIGHT);
    BAR_WIDTH + BAR_GAP + TIME_WIDTH
}

#[derive(Clone, Copy)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
}

pub fn font_of(size: f64, weight: Weight) -> Retained<NSFont> {
    let weight = unsafe {
        match weight {
            Weight::Regular => NSFontWeightRegular,
            Weight::Medium => NSFontWeightMedium,
            Weight::Semibold => NSFontWeightSemibold,
        }
    };
    NSFont::systemFontOfSize_weight(size, weight)
}

pub fn truncating_text(text: &str, font: &NSFont, color: &NSColor) -> Retained<NSAttributedString> {
    let paragraph = NSMutableParagraphStyle::new();
    paragraph.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    let keys = unsafe {
        [
            NSFontAttributeName,
            NSForegroundColorAttributeName,
            NSParagraphStyleAttributeName,
        ]
    };
    let values: [&AnyObject; 3] = [font, color, &paragraph];
    let attributes = NSDictionary::from_slices(&keys, &values);
    unsafe { NSAttributedString::new_with_attributes(&NSString::from_str(text), &attributes) }
}

pub fn draw_in_line(text: &NSAttributedString, left: f64, width: f64, top: f64, line_height: f64) {
    if width <= 0.0 {
        return;
    }
    let text_height = text.size().height;
    let y = top + (line_height - text_height) / 2.0;
    text.drawInRect(rect_of(left, y, width, text_height));
}

fn rect_of(left: f64, top: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(left, top), NSSize::new(width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(detail: Option<&str>) -> Row {
        Row {
            id: "task-1".into(),
            marker: Marker::Dot { is_filled: false },
            title: "분기 예산 검토".into(),
            is_strong: false,
            note: None,
            detail: detail.map(str::to_string),
        }
    }

    #[test]
    fn a_detail_adds_a_second_line() {
        assert_eq!(row_height(&row(None)), 26.0);
        assert_eq!(row_height(&row(Some("금요일"))), 42.0);
    }

    #[test]
    fn a_header_opens_its_section_and_a_row_opens_itself() {
        let header = Content::Header {
            section: "work".into(),
            title: "이번 주 내 업무".into(),
            see_all: None,
            has_panel: false,
        };
        assert_eq!(
            header.open_request(),
            Some(OpenRequest {
                section: "work".into(),
                row_id: None
            })
        );
        let line = Content::Row {
            section: "work".into(),
            row: row(None),
        };
        assert_eq!(
            line.open_request(),
            Some(OpenRequest {
                section: "work".into(),
                row_id: Some("task-1".into())
            })
        );
        let empty = Content::Empty {
            text: "남은 업무가 없어요".into(),
        };
        assert_eq!(empty.open_request(), None);
    }

    #[test]
    fn a_header_with_a_panel_still_opens_its_section() {
        let header = Content::Header {
            section: "work".into(),
            title: "이번 주 내 업무".into(),
            see_all: Some("모두 보기".into()),
            has_panel: true,
        };
        assert_eq!(
            header.open_request(),
            Some(OpenRequest {
                section: "work".into(),
                row_id: None
            })
        );
    }
}
