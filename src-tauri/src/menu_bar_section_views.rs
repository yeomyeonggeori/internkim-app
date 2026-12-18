use crate::{
    menu_bar::{worked_text, Action},
    menu_bar_native::{draw_highlight, CONTENT_INSET, MENU_WIDTH},
    menu_bar_sections::{BadgeVariant, Icon, Marker, OpenRequest, Row, Section, StopRequest, Tone},
};
use objc2::{
    define_class, msg_send,
    rc::{Retained, Weak},
    runtime::{AnyObject, NSObject},
    DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSAccessibility, NSAttributedStringNSStringDrawing, NSAutoresizingMaskOptions, NSBezierPath,
    NSColor, NSCompositingOperation, NSControlSize, NSEvent, NSFont, NSFontAttributeName,
    NSFontWeightRegular, NSFontWeightSemibold, NSForegroundColorAttributeName, NSImage,
    NSImageSymbolConfiguration, NSLineBreakMode, NSMenu, NSMenuItem, NSMutableParagraphStyle,
    NSParagraphStyleAttributeName, NSProgressIndicator, NSProgressIndicatorStyle, NSResponder,
    NSView,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSPoint, NSRect, NSSize, NSString};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

const HEADER_HEIGHT: f64 = 22.0;
const EMPTY_HEIGHT: f64 = 24.0;
const ROW_PADDING: f64 = 3.0;
const TITLE_LINE_HEIGHT: f64 = 16.0;
const DETAIL_GAP: f64 = 1.0;
const DETAIL_LINE_HEIGHT: f64 = 15.0;
const HEADER_FONT_SIZE: f64 = 11.0;
const TITLE_FONT_SIZE: f64 = 13.0;
const DETAIL_FONT_SIZE: f64 = 12.0;
const NOTE_FONT_SIZE: f64 = 11.0;
const MARKER_GAP: f64 = 10.0;
const NOTE_GAP: f64 = 8.0;
const BAR_WIDTH: f64 = 3.0;
const BAR_GAP: f64 = 7.0;
const TIME_WIDTH: f64 = 38.0;
const ICON_WIDTH: f64 = 14.0;
const ICON_POINT_SIZE: f64 = 11.0;
const STOP_POINT_SIZE: f64 = 13.0;
const STOP_TARGET_WIDTH: f64 = 28.0;
const STOP_SYMBOL: &str = "stop.circle.fill";

enum Content {
    Header { title: String },
    Row { section: String, row: Row },
    More { section: String, label: String },
    Empty { text: String },
}

impl Content {
    fn is_timed(&self) -> bool {
        matches!(self, Content::Row { row, .. } if row.started_at.is_some())
    }

    fn height(&self) -> f64 {
        match self {
            Content::Header { .. } => HEADER_HEIGHT,
            Content::Row { row, .. } => row_height(row),
            Content::More { .. } => ROW_PADDING * 2.0 + TITLE_LINE_HEIGHT,
            Content::Empty { .. } => EMPTY_HEIGHT,
        }
    }

    fn open_request(&self) -> Option<OpenRequest> {
        match self {
            Content::Header { .. } => None,
            Content::More { section, .. } => Some(OpenRequest {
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

    fn stop_request(&self) -> Option<StopRequest> {
        match self {
            Content::Row { row, .. } if row.can_stop => Some(StopRequest {
                row_id: row.id.clone(),
            }),
            _ => None,
        }
    }
}

fn is_on_the_stop_button(x: f64, width: f64) -> bool {
    x >= width - CONTENT_INSET - STOP_TARGET_WIDTH
}

thread_local! {
    static TIMED_LINES: RefCell<Vec<Weak<SectionLineView>>> = const { RefCell::new(Vec::new()) };
}

pub fn redraw_timers() {
    TIMED_LINES.with_borrow_mut(|lines| {
        lines.retain(|line| {
            let Some(view) = line.load() else {
                return false;
            };
            view.setNeedsDisplay(true);
            true
        });
    });
}

fn elapsed_text(started_at: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64);
    let seconds = (now - started_at).max(0) / 1000;
    worked_text(seconds as u64)
}

struct LineState {
    content: Content,
    perform: Rc<dyn Fn(Action)>,
    spinner: Option<Retained<NSProgressIndicator>>,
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
        fn mouse_up(&self, event: &NSEvent) {
            let point = self.convertPoint_fromView(event.locationInWindow(), None);
            match self.ivars().content.stop_request() {
                Some(request) if is_on_the_stop_button(point.x, self.bounds().size.width) => {
                    self.perform_closing_the_menu(Action::StopRun(request))
                }
                _ => self.open(),
            }
        }
    }
);

impl SectionLineView {
    fn new(mtm: MainThreadMarker, content: Content, perform: Rc<dyn Fn(Action)>) -> Retained<Self> {
        let frame = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(MENU_WIDTH, content.height()),
        );
        let spinner = live_spinner_for(mtm, &content);
        let this = Self::alloc(mtm).set_ivars(LineState {
            content,
            perform,
            spinner: spinner.clone(),
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        if let Some(spinner) = &spinner {
            view.addSubview(spinner);
            unsafe { spinner.startAnimation(None) };
        }
        if view.ivars().content.is_timed() {
            TIMED_LINES.with_borrow_mut(|lines| lines.push(Weak::from_retained(&view)));
        }
        view
    }

    fn open(&self) {
        let Some(request) = self.ivars().content.open_request() else {
            return;
        };
        self.perform_closing_the_menu(Action::OpenSection(request));
    }

    fn perform_closing_the_menu(&self, action: Action) {
        if let Some(menu) = self
            .enclosingMenuItem()
            .and_then(|item| unsafe { item.menu() })
        {
            menu.cancelTracking();
        }
        (self.ivars().perform)(action);
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let is_highlighted = self
            .enclosingMenuItem()
            .is_some_and(|item| item.isHighlighted());
        if is_highlighted {
            draw_highlight(bounds);
        }
        let palette = Palette {
            is_highlighted,
            animates_spinner: self.ivars().spinner.is_some(),
        };
        let width = bounds.size.width;
        match &self.ivars().content {
            Content::Header { title, .. } => draw_header(title, width - CONTENT_INSET, &palette),
            Content::More { label, .. } => draw_more(label, width - CONTENT_INSET, &palette),
            Content::Row { row, .. } => draw_row(row, width, bounds.size.height, &palette),
            Content::Empty { text } => draw_empty(text, width, &palette),
        }
    }
}

struct Palette {
    is_highlighted: bool,
    animates_spinner: bool,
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

    fn tone(&self, tone: Tone) -> Retained<NSColor> {
        self.or_selected(match tone {
            Tone::Quiet => NSColor::secondaryLabelColor(),
            Tone::Accent => NSColor::systemBlueColor(),
            Tone::Urgent => NSColor::systemRedColor(),
        })
    }

    fn icon(&self, icon: Icon, marker: &Marker) -> Retained<NSColor> {
        match (icon, marker) {
            (Icon::Alert, _) => self.tone(Tone::Accent),
            (Icon::X, _) => self.tone(Tone::Urgent),
            (_, Marker::Badge { variant, .. }) => self.status(*variant),
            _ => self.secondary(),
        }
    }

    fn note(&self, tone: Tone) -> Retained<NSColor> {
        match tone {
            Tone::Urgent => self.tone(tone),
            _ => self.secondary(),
        }
    }

    fn status(&self, variant: Option<BadgeVariant>) -> Retained<NSColor> {
        match variant {
            Some(BadgeVariant::Destructive) => self.tone(Tone::Urgent),
            _ => self.secondary(),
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

struct SectionMenu {
    menu: Retained<NSMenu>,
    anchor: Retained<NSMenuItem>,
    perform: Rc<dyn Fn(Action)>,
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
            .flat_map(|section| items_of(mtm, section, &self.perform))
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

pub fn install(menu: Retained<NSMenu>, anchor: Retained<NSMenuItem>, perform: Rc<dyn Fn(Action)>) {
    SECTION_MENU.with_borrow_mut(|slot| {
        *slot = Some(SectionMenu {
            menu,
            anchor,
            perform,
            shown: Vec::new(),
            items: Vec::new(),
        });
    });
}

pub fn show(sections: Vec<Section>) {
    let Some(mtm) = MainThreadMarker::new() else {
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
    perform: &Rc<dyn Fn(Action)>,
) -> Vec<Retained<NSMenuItem>> {
    let header = Content::Header {
        title: section.title.clone(),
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
    let more = section.see_all.as_ref().map(|label| {
        let content = Content::More {
            section: section.id.clone(),
            label: label.clone(),
        };
        line_item(mtm, label, content, perform)
    });
    let header = line_item(mtm, &section.title, header, perform);
    std::iter::once(header)
        .chain(rows)
        .chain(more)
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

fn row_label(row: &Row) -> &str {
    &row.title
}

fn row_height(row: &Row) -> f64 {
    let has_end_time = matches!(
        &row.marker,
        Marker::Time {
            end_text: Some(_),
            ..
        }
    );
    let detail = if row.detail.is_some() || has_end_time {
        DETAIL_GAP + DETAIL_LINE_HEIGHT
    } else {
        0.0
    };
    ROW_PADDING * 2.0 + TITLE_LINE_HEIGHT + detail
}

fn draw_more(label: &str, right: f64, palette: &Palette) {
    let text_left = CONTENT_INSET;
    let label = truncating_text(
        label,
        &font_of(TITLE_FONT_SIZE, Weight::Regular),
        &palette.label(),
    );
    draw_in_line(
        &label,
        text_left,
        right - text_left,
        ROW_PADDING,
        TITLE_LINE_HEIGHT,
    );
}

fn draw_header(title: &str, right: f64, palette: &Palette) {
    let title = truncating_text(
        title,
        &font_of(HEADER_FONT_SIZE, Weight::Semibold),
        &palette.secondary(),
    );
    draw_in_line(
        &title,
        CONTENT_INSET,
        right - CONTENT_INSET,
        0.0,
        HEADER_HEIGHT,
    );
}

fn draw_row(row: &Row, width: f64, height: f64, palette: &Palette) {
    let text_left = draw_marker(&row.marker, height, palette)
        .map_or(CONTENT_INSET, |marker_width| {
            CONTENT_INSET + marker_width + MARKER_GAP
        });
    let mut right = width - CONTENT_INSET;
    if row.can_stop && palette.is_highlighted {
        right = draw_stop_button(right, palette) - NOTE_GAP;
    } else if let Some(started_at) = row.started_at {
        right = draw_trailing(
            &elapsed_text(started_at),
            &timer_font(),
            palette.secondary(),
            right,
        ) - NOTE_GAP;
    } else if let Some(note) = &row.note {
        right = draw_trailing(&note.text, &note_font(), palette.note(note.tone), right) - NOTE_GAP;
    }
    if let Marker::Badge {
        text,
        variant,
        icon: None,
        ..
    } = &row.marker
    {
        right = draw_trailing(text, &note_font(), palette.status(*variant), right) - NOTE_GAP;
    }
    let title = truncating_text(
        &row.title,
        &font_of(TITLE_FONT_SIZE, Weight::Regular),
        &palette.label(),
    );
    draw_in_line(
        &title,
        text_left,
        right - text_left,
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

fn draw_trailing(text: &str, font: &NSFont, color: Retained<NSColor>, right: f64) -> f64 {
    let text = truncating_text(text, font, &color);
    let left = right - text.size().width;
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

fn draw_marker(marker: &Marker, height: f64, palette: &Palette) -> Option<f64> {
    match marker {
        Marker::Time {
            text,
            end_text,
            tone,
        } => Some(draw_time(text, end_text.as_deref(), *tone, height, palette)),
        Marker::Dot { icon, .. } | Marker::Badge { icon, .. } => icon.map(|icon| {
            draw_icon(icon, marker, palette);
            ICON_WIDTH
        }),
    }
}

fn icon_of(marker: &Marker) -> Option<Icon> {
    match marker {
        Marker::Dot { icon, .. } | Marker::Badge { icon, .. } => *icon,
        Marker::Time { .. } => None,
    }
}

fn symbol_of(icon: Icon) -> Option<&'static str> {
    match icon {
        Icon::Check => Some("checkmark"),
        Icon::X => Some("xmark"),
        Icon::Pause => Some("pause"),
        Icon::Loader | Icon::Spinner => Some("progress.indicator"),
        Icon::Send => Some("paperplane"),
        Icon::Calendar => Some("calendar"),
        Icon::Alert => Some("exclamationmark"),
        Icon::Unknown => None,
    }
}

fn draw_icon(icon: Icon, marker: &Marker, palette: &Palette) {
    if icon == Icon::Spinner && palette.animates_spinner {
        return;
    }
    let Some(name) = symbol_of(icon) else {
        return;
    };
    let Some(image) = symbol_image(name, ICON_POINT_SIZE, &palette.icon(icon, marker)) else {
        return;
    };
    let image_size = image.size();
    let left = CONTENT_INSET + (ICON_WIDTH - image_size.width) / 2.0;
    draw_symbol_in_line(&image, left);
}

fn draw_stop_button(right: f64, palette: &Palette) -> f64 {
    let Some(image) = symbol_image(STOP_SYMBOL, STOP_POINT_SIZE, &palette.label()) else {
        return right;
    };
    let left = right - image.size().width;
    draw_symbol_in_line(&image, left);
    left
}

fn symbol_image(name: &str, point_size: f64, color: &NSColor) -> Option<Retained<NSImage>> {
    let symbol = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )?;
    let size = NSImageSymbolConfiguration::configurationWithPointSize_weight(point_size, unsafe {
        NSFontWeightRegular
    });
    let color = NSImageSymbolConfiguration::configurationWithHierarchicalColor(color);
    symbol.imageWithSymbolConfiguration(&size.configurationByApplyingConfiguration(&color))
}

fn draw_symbol_in_line(image: &NSImage, left: f64) {
    let image_size = image.size();
    let rect = rect_of(
        left,
        ROW_PADDING + (TITLE_LINE_HEIGHT - image_size.height) / 2.0,
        image_size.width,
        image_size.height,
    );
    unsafe {
        image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            rect,
            NSRect::ZERO,
            NSCompositingOperation::SourceOver,
            1.0,
            true,
            None,
        )
    };
}

fn live_spinner_for(
    mtm: MainThreadMarker,
    content: &Content,
) -> Option<Retained<NSProgressIndicator>> {
    let Content::Row { row, .. } = content else {
        return None;
    };
    if icon_of(&row.marker) != Some(Icon::Spinner) {
        return None;
    }
    let spinner = NSProgressIndicator::new(mtm);
    spinner.setStyle(NSProgressIndicatorStyle::Spinning);
    spinner.setControlSize(NSControlSize::Mini);
    spinner.setIndeterminate(true);
    spinner.setFrame(rect_of(
        CONTENT_INSET + (ICON_WIDTH - ICON_POINT_SIZE) / 2.0,
        ROW_PADDING + (TITLE_LINE_HEIGHT - ICON_POINT_SIZE) / 2.0,
        ICON_POINT_SIZE,
        ICON_POINT_SIZE,
    ));
    Some(spinner)
}

fn draw_time(
    text: &str,
    end_text: Option<&str>,
    tone: Tone,
    height: f64,
    palette: &Palette,
) -> f64 {
    let bar = rect_of(
        CONTENT_INSET,
        ROW_PADDING,
        BAR_WIDTH,
        height - 2.0 * ROW_PADDING,
    );
    palette.bar(tone).setFill();
    let radius = BAR_WIDTH / 2.0;
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bar, radius, radius).fill();
    let weight = unsafe { NSFontWeightRegular };
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(TITLE_FONT_SIZE, weight);
    let text = truncating_text(text, &font, &palette.time(tone));
    let text_left = CONTENT_INSET + BAR_WIDTH + BAR_GAP;
    draw_in_line(&text, text_left, TIME_WIDTH, ROW_PADDING, TITLE_LINE_HEIGHT);
    if let Some(end_text) = end_text {
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(DETAIL_FONT_SIZE, weight);
        let end_text = truncating_text(end_text, &font, &palette.secondary());
        let end_top = ROW_PADDING + TITLE_LINE_HEIGHT + DETAIL_GAP;
        draw_in_line(
            &end_text,
            text_left,
            TIME_WIDTH,
            end_top,
            DETAIL_LINE_HEIGHT,
        );
    }
    BAR_WIDTH + BAR_GAP + TIME_WIDTH
}

#[derive(Clone, Copy)]
pub enum Weight {
    Regular,
    Semibold,
}

fn note_font() -> Retained<NSFont> {
    font_of(NOTE_FONT_SIZE, Weight::Regular)
}

fn timer_font() -> Retained<NSFont> {
    NSFont::monospacedDigitSystemFontOfSize_weight(NOTE_FONT_SIZE, unsafe { NSFontWeightRegular })
}

pub fn font_of(size: f64, weight: Weight) -> Retained<NSFont> {
    let weight = unsafe {
        match weight {
            Weight::Regular => NSFontWeightRegular,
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
            marker: Marker::Dot {
                is_filled: false,
                icon: None,
            },
            title: "분기 예산 검토".into(),
            is_strong: false,
            note: None,
            detail: detail.map(str::to_string),
            started_at: None,
            can_stop: false,
        }
    }

    #[test]
    fn only_a_stoppable_row_asks_to_stop_and_only_at_its_right_edge() {
        let stoppable = Content::Row {
            section: "runs".into(),
            row: Row {
                can_stop: true,
                ..row(None)
            },
        };
        let plain = Content::Row {
            section: "runs".into(),
            row: row(None),
        };
        assert_eq!(
            stoppable.stop_request(),
            Some(StopRequest {
                row_id: "task-1".into()
            })
        );
        assert_eq!(plain.stop_request(), None);
        assert!(is_on_the_stop_button(MENU_WIDTH - CONTENT_INSET - 4.0, MENU_WIDTH));
        assert!(!is_on_the_stop_button(MENU_WIDTH / 2.0, MENU_WIDTH));
    }

    #[test]
    fn a_detail_adds_a_second_line() {
        assert_eq!(row_height(&row(None)), 22.0);
        assert_eq!(row_height(&row(Some("금요일"))), 38.0);
    }

    #[test]
    fn an_event_with_an_end_time_takes_two_lines_even_without_a_place() {
        let timed = |end_text: Option<&str>| Row {
            marker: Marker::Time {
                text: "14:00".into(),
                end_text: end_text.map(str::to_string),
                tone: Tone::Quiet,
            },
            ..row(None)
        };
        assert_eq!(row_height(&timed(Some("15:00"))), 38.0);
        assert_eq!(row_height(&timed(None)), 22.0);
    }

    #[test]
    fn a_header_is_only_a_label_and_the_more_row_opens_its_section() {
        let header = Content::Header {
            title: "이번 주 내 업무".into(),
        };
        assert_eq!(header.open_request(), None);
        let more = Content::More {
            section: "work".into(),
            label: "2개 더 보기".into(),
        };
        assert_eq!(
            more.open_request(),
            Some(OpenRequest {
                section: "work".into(),
                row_id: None
            })
        );
        assert_eq!(more.height(), row_height(&row(None)));
    }

    #[test]
    fn a_row_opens_itself_and_an_empty_line_opens_nothing() {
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
}
