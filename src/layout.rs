//! What the launcher window shows, as pure functions: which section each row
//! belongs to, the order the sections appear in, what Enter will do, how the
//! panel splits between the list and the preview pane, and how tall it is.
//! The view draws exactly these sizes, so the compositor can be told the panel's
//! height before the panel is drawn.

use sextant_answers::connector;

use crate::providers::{Item, Kind};

/// Logical pixels. Every drawn row has a fixed height so the panel's height
/// is known from the rows alone.
pub const PANEL_WIDTH: u32 = 900;
/// The hairline around the panel.
pub const PANEL_BORDER: u32 = 1;
/// The list's share of the panel's inner width, in percent; the preview pane
/// takes the rest, past a one-pixel divider.
pub const LIST_SHARE_PCT: u32 = 56;
pub const DIVIDER_WIDTH: u32 = 1;
/// Transparent border around the panel; the drop shadow is drawn into it.
pub const SHADOW_PAD: u32 = 40;
pub const FIELD_HEIGHT: u32 = 60;
pub const CHIPS_HEIGHT: u32 = 40;
pub const SEPARATOR_HEIGHT: u32 = 1;
/// Space above and below the list, inside the panel.
pub const LIST_PAD_TOP: u32 = 6;
pub const LIST_PAD_BOTTOM: u32 = 8;
pub const ROW_HEIGHT: u32 = 46;
pub const HEADER_HEIGHT: u32 = 28;
/// The list area is never shorter than this while the pane is shown, so the
/// pane's content fits beside a short list: a file's picture, four keys and facts.
pub const PANE_MIN_HEIGHT: u32 = LIST_MAX;
/// The launcher panel's corner radius, its own at every corner style.
pub const PANEL_RADIUS: f32 = 14.0;
/// Larger than any chip is tall: fully rounded ends.
pub const PILL_RADIUS: f32 = 100.0;
/// The list never grows past this; it scrolls instead.
pub const LIST_MAX: u32 = 416;
/// The AI answer takes the panel's full height.
pub const AI_LIST_HEIGHT: u32 = LIST_MAX;
/// Horizontal padding of the search field's row.
pub const FIELD_PAD_X: u16 = 18;
/// Padding left and right of the text inside the search input.
pub const INPUT_PAD_X: u16 = 8;
pub const SEARCH_GLYPH_SIZE: u16 = 18;
pub const SEARCH_GLYPH_PAD: u16 = 8;
/// Gap between mode chips, and between a chip's label and its key.
pub const CHIP_GAP: u16 = 6;
pub const CHIP_INNER_GAP: u16 = 4;
pub const CHIP_PAD_Y: u16 = 3;
pub const CHIP_PAD_X: u16 = 10;
pub const CHIPS_PAD_X: u16 = 16;
/// Space left and right of the list, inside the panel.
pub const LIST_PAD_X: u16 = 8;
pub const HEADER_PAD_X: u16 = 12;
pub const HEADER_PAD_BOTTOM: u16 = 4;
/// Gap between a row's icon and its text.
pub const ROW_GAP: u16 = 12;
pub const ROW_PAD_LEFT: u16 = 9;
pub const ROW_PAD_RIGHT: u16 = 12;
/// The preview pane's padding and the gaps between its blocks.
pub const PANE_PAD_TOP: u16 = 22;
pub const PANE_PAD_X: u16 = 20;
pub const PANE_PAD_BOTTOM: u16 = 16;
pub const PANE_ICON_SIZE: u16 = 64;
/// The square the icon of a file without a thumbnail sits in.
pub const PANE_ICON_BOX: u16 = 96;
/// The height of the box a file's thumbnail or a copied image is scaled into in the pane; it
/// leaves room for the keys and facts.
pub const PANE_PICTURE_H: u32 = 170;
/// A file's thumbnail with a side this long fills the picture box. A smaller one is all there
/// is of a small picture, which is drawn as it is.
pub const PICTURE_FILLS: u32 = 256;
pub const PANE_TITLE_SIZE: f32 = 19.0;
pub const PANE_TEXT_SIZE: f32 = 13.0;
/// Space after the icon, and between the title block, actions and facts.
pub const PANE_ICON_GAP: u16 = 14;
pub const PANE_BLOCK_GAP: u16 = 18;
pub const PANE_LINE_GAP: u16 = 6;
/// Width of a fact's label column in the pane.
pub const FACT_LABEL_WIDTH: f32 = 72.0;
/// Space between an answer's lead, value and note.
pub const ANSWER_LINE_GAP: u16 = 2;
/// Lines of body text (a clipboard entry, related conversions) shown at most.
pub const PANE_BODY_LINES: usize = 5;
/// Whole lines of a copied text that fit under its keys and facts, and their height.
pub const PANE_TEXT_LINES: u16 = 12;
pub const PANE_TEXT_LINE: u16 = 18;
/// Horizontal padding of the AI answer panel.
pub const AI_PAD_X: u16 = 16;
/// The answer value's size in the pane, and the smallest it shrinks to.
pub const ANSWER_SIZE: f32 = 30.0;
pub const ANSWER_SIZE_MIN: f32 = 14.0;
/// Characters of the answer value that fit the pane at `ANSWER_SIZE`.
pub const ANSWER_FIT_CHARS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Apps,
    Windows,
    Actions,
    Files,
    Clipboard,
    People,
    Events,
    Commands,
    Quit,
    ForceQuit,
    Web,
    Examples,
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Apps => "Apps",
            Section::Windows => "Windows",
            Section::Actions => "Actions",
            Section::Files => "Files",
            Section::Clipboard => "Clipboard",
            Section::People => "People",
            Section::Events => "Events",
            Section::Commands => "Commands",
            Section::Quit => "Quit",
            Section::ForceQuit => "Force quit",
            Section::Web => "Web",
            Section::Examples => "Examples",
        }
    }
}

/// The Files heading: how many are listed of how many match, when not all are. `found` stops
/// counting at `most`.
pub fn files_heading(listed: usize, found: usize, most: usize) -> String {
    let label = Section::Files.label();
    if found <= listed || listed == 0 {
        return label.to_string();
    }
    let plus = if found >= most { "+" } else { "" };
    format!("{label} · {listed} of {found}{plus}")
}

/// The section a row is listed under; answers stand alone, first.
pub fn section(kind: Kind) -> Option<Section> {
    match kind {
        Kind::App => Some(Section::Apps),
        Kind::Answer => None,
        Kind::Window => Some(Section::Windows),
        Kind::Action => Some(Section::Actions),
        Kind::File | Kind::Path => Some(Section::Files),
        Kind::Clip => Some(Section::Clipboard),
        Kind::Contact => Some(Section::People),
        Kind::Event => Some(Section::Events),
        Kind::Command => Some(Section::Commands),
        Kind::Quit => Some(Section::Quit),
        Kind::ForceQuit => Some(Section::ForceQuit),
        Kind::Ask | Kind::Web => Some(Section::Web),
        Kind::Example => Some(Section::Examples),
        // Listed only before anything is typed, where the list has no headers.
        Kind::Search => None,
    }
}

/// Groups ranked rows by section. Groups come in the order of their
/// best-ranked row; rows keep their rank order inside a group.
pub fn group(items: Vec<Item>) -> Vec<Item> {
    let mut groups: Vec<(Option<Section>, Vec<Item>)> = Vec::new();
    for item in items {
        let s = section(item.kind);
        match groups.iter_mut().find(|(g, _)| *g == s) {
            Some((_, rows)) => rows.push(item),
            None => groups.push((s, vec![item])),
        }
    }
    groups.into_iter().flat_map(|(_, rows)| rows).collect()
}

/// What Enter does with a row, for the hint at its right edge. None for rows
/// Enter does nothing on.
pub fn enter_hint(item: &Item) -> Option<&'static str> {
    if item.key.starts_with("hint:") && item.key != crate::accounts::SIGN_IN_KEY {
        return None;
    }
    if item.key == crate::providers::actions::ASK_SETUP_KEY {
        return Some("Open");
    }
    Some(match item.kind {
        Kind::App | Kind::File | Kind::Path | Kind::Event => "Open",
        Kind::Answer | Kind::Clip | Kind::Contact => "Copy",
        Kind::Window => "Switch",
        Kind::Action | Kind::Command => "Run",
        Kind::Quit => "Quit",
        Kind::ForceQuit => "Force quit",
        Kind::Web => "Search",
        Kind::Ask => "Ask",
        Kind::Example => "Try",
        Kind::Search => "Search",
    })
}

/// Text size for an answer value of `chars` characters: full size while it
/// fits the pane's width, smaller for longer values, never below the minimum.
pub fn answer_size(chars: usize) -> f32 {
    if chars <= ANSWER_FIT_CHARS {
        return ANSWER_SIZE;
    }
    (ANSWER_SIZE * ANSWER_FIT_CHARS as f32 / chars as f32).max(ANSWER_SIZE_MIN)
}

/// The subtitle of a Web or Ask row. An Ask row says nothing has been sent.
pub fn web_subtitle(kind: Kind, quoted: &str, opens_in: Option<&str>) -> String {
    match (kind, opens_in) {
        (Kind::Ask, _) => format!("{quoted} · sent only when you press Enter"),
        // Last, so a long query cuts it off rather than itself.
        (_, Some(opens)) if opens != crate::providers::web::OPENS => format!("{quoted} · {opens}"),
        _ => quoted.to_string(),
    }
}

/// A Web or Ask row's title split into a short title and the quoted query:
/// `Search Google for “fire”` becomes `Search Google` and `“fire”`.
pub fn short_web(title: &str) -> Option<(&str, &str)> {
    let at = title.find('“')?;
    let head = title[..at].trim_end();
    let head = head
        .strip_suffix(':')
        .or_else(|| head.strip_suffix(" for"))
        .unwrap_or(head)
        .trim_end();
    (!head.is_empty()).then(|| (head, &title[at..]))
}

/// The line above an answer's value: the question's left side, as in
/// `5 miles =` for `5 miles in km`.
pub fn question_lead(query: &str) -> String {
    let query = query.trim();
    let left = connector(query).map_or(query, |at| query[..at].trim_end());
    format!("{left} =")
}

/// What kind of answer a query without a detail line gets.
pub fn answer_label(query: &str) -> &'static str {
    if connector(query).is_some() {
        "Unit conversion"
    } else {
        "Calculation"
    }
}

/// One line of the list as drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Header(Section),
    /// Index into the results.
    Row(usize),
}

/// The list's lines for grouped rows: a header where the section changes.
pub fn entries(items: &[Item]) -> Vec<Entry> {
    let mut out = Vec::with_capacity(items.len() + 4);
    let mut last = None;
    for (i, item) in items.iter().enumerate() {
        let s = section(item.kind);
        if s != last {
            if let Some(s) = s {
                out.push(Entry::Header(s));
            }
            last = s;
        }
        out.push(Entry::Row(i));
    }
    out
}

/// The lines without headers, for the list shown before anything is typed.
pub fn rows_only(items: &[Item]) -> Vec<Entry> {
    (0..items.len()).map(Entry::Row).collect()
}

pub fn entry_height(entry: Entry) -> u32 {
    match entry {
        Entry::Header(_) => HEADER_HEIGHT,
        Entry::Row(_) => ROW_HEIGHT,
    }
}

/// Height of the list area: all the lines, up to [`LIST_MAX`].
pub fn list_height(heights: &[u32]) -> u32 {
    heights.iter().sum::<u32>().min(LIST_MAX)
}

/// How many rows (not headers) are drawn whole from line `top` within `avail`
/// pixels; at least one, so a page key always moves.
pub fn rows_in_view(entries: &[Entry], heights: &[u32], top: usize, avail: u32) -> usize {
    let mut used = 0;
    let mut rows = 0;
    for (entry, h) in entries.iter().zip(heights).skip(top) {
        if used + h > avail {
            break;
        }
        used += h;
        if matches!(entry, Entry::Row(_)) {
            rows += 1;
        }
    }
    rows.max(1)
}

/// The lines drawn from `top` in an area of `height`: whole lines only, and no heading
/// without the line under it.
pub fn lines_drawn(entries: &[Entry], top: usize, height: u32) -> &[Entry] {
    let from = &entries[top.min(entries.len())..];
    let mut used = 0;
    let n = from
        .iter()
        .take_while(|e| {
            used += entry_height(**e);
            used <= height
        })
        .count();
    let bare = n > 0 && matches!(from[n - 1], Entry::Header(_));
    &from[..n - usize::from(bare)]
}

/// The result rows among the lines drawn from `top` in an area of `height`:
/// whole lines only.
pub fn rows_drawn(entries: &[Entry], top: usize, height: u32) -> Vec<usize> {
    lines_drawn(entries, top, height)
        .iter()
        .filter_map(|e| match e {
            Entry::Row(i) => Some(*i),
            Entry::Header(_) => None,
        })
        .collect()
}

/// The height of the area below the separator for a list of `list` pixels:
/// the list, or the pane's minimum when that is taller; 0 for no rows.
pub fn area_height(list: u32) -> u32 {
    if list == 0 {
        0
    } else {
        list.max(PANE_MIN_HEIGHT)
    }
}

/// The panel's height for a list of `list` pixels (0 for no rows).
pub fn panel_height(list: u32) -> u32 {
    let chrome = FIELD_HEIGHT + CHIPS_HEIGHT;
    if list == 0 {
        chrome
    } else {
        chrome + SEPARATOR_HEIGHT + LIST_PAD_TOP + area_height(list) + LIST_PAD_BOTTOM
    }
}

/// The panel's width inside its hairline.
pub fn inner_width() -> u32 {
    PANEL_WIDTH - 2 * PANEL_BORDER
}

/// The list's width in a panel `inner` pixels wide.
pub fn list_width(inner: u32) -> u32 {
    inner * LIST_SHARE_PCT / 100
}

/// The pane's width in a panel `inner` pixels wide: what the list and the
/// divider leave.
pub fn pane_width(inner: u32) -> u32 {
    inner - list_width(inner) - DIVIDER_WIDTH
}

/// The box a file's thumbnail or a copied image is scaled into in the pane: the pane's content
/// width and [`PANE_PICTURE_H`].
pub fn pane_picture_size() -> (u32, u32) {
    (
        pane_width(inner_width()) - 2 * u32::from(PANE_PAD_X),
        PANE_PICTURE_H,
    )
}

/// The size a file's `w`×`h` thumbnail is drawn at in the pane. Thumbnails of one picture in
/// different sizes give the same, so a larger one that comes in later moves nothing.
pub fn file_picture_size(w: u32, h: u32) -> (u32, u32) {
    let (box_w, box_h) = pane_picture_size();
    if w.max(h) < PICTURE_FILLS {
        return crate::thumbnails::size_within(w, h, box_w, box_h);
    }
    let scale = (f64::from(box_w) / f64::from(w)).min(f64::from(box_h) / f64::from(h));
    let fit = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (fit(w), fit(h))
}

/// One line of the pane's action list: what a key does with the selected row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneAction {
    pub label: &'static str,
    pub keys: String,
    pub does: RowKey,
}

/// What a key or a click does with the selected row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKey {
    /// Enter.
    Activate,
    /// Ctrl + Enter: the folder, or a contact copied.
    Reveal,
    OpenWith,
    Preview,
    /// Shift + Enter: run a command without a terminal.
    Quiet,
    Pin,
    Delete,
}

/// Whole rows to move for a wheel or touchpad movement of `lines` rows, and
/// what is left over for the next one.
pub fn wheel_rows(carried: f32, lines: f32) -> (i32, f32) {
    let total = carried + lines;
    (total.trunc() as i32, total.fract())
}

/// The keys that do something with `item`, as app.rs handles them. `enter`
/// names Enter's action when the row's kind alone doesn't tell (a contact with
/// an email address is written to; one without is copied). `preview_key` is the key
/// that previews a file, or `None` when the previewer is not installed.
pub fn pane_actions(
    item: &Item,
    enter: Option<&'static str>,
    preview_key: Option<&str>,
) -> Vec<PaneAction> {
    let act = |label, keys: &str, does| PaneAction {
        label,
        does,
        keys: keys.to_string(),
    };
    let Some(primary) = enter.or_else(|| enter_hint(item)) else {
        return Vec::new();
    };
    let mut out = vec![act(primary, "↵", RowKey::Activate)];
    if item.kind == Kind::Search {
        out.push(act("Remove from list", "Delete", RowKey::Delete));
    }
    if crate::providers::paths::is_file_row(item) {
        out.push(act("Open folder", "Ctrl+Enter", RowKey::Reveal));
        out.push(act("Open with…", "Ctrl+Shift+O", RowKey::OpenWith));
        if let Some(key) = preview_key {
            out.push(act("Preview", key, RowKey::Preview));
        }
    }
    match item.kind {
        Kind::Contact if primary != "Copy" => out.push(act("Copy", "Ctrl+Enter", RowKey::Reveal)),
        Kind::Clip => {
            out.push(act("Pin or unpin", "Ctrl+Shift+P", RowKey::Pin));
            out.push(act("Delete", "Ctrl+D", RowKey::Delete));
        }
        Kind::Command => {
            out.push(act("Run without a terminal", "Shift+Enter", RowKey::Quiet));
            if crate::providers::commands::is_past(item) {
                out.push(act("Remove", "Ctrl+D", RowKey::Delete));
            }
        }
        _ => {}
    }
    out
}

/// Height of the bands the panel's fill is drawn in. The software renderer
/// rasterizes every shape a damaged region touches over the shape's whole
/// area, so a single panel-sized fill would be redrawn in full once for each
/// changed region; a band costs only its own pixels. Full-width bands keep the
/// number of damaged regions low (one per band) where smaller tiles would
/// split them further.
pub const PANEL_BAND: u32 = 48;

/// What a piece of the panel's background is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// The shadow's darkest shade, under the panel's rounded corners.
    Shadow,
    /// The hairline's color.
    Line,
    /// The panel's fill, drawn over the hairline's color.
    Fill,
    /// The fill already composited over the hairline's color, for pieces
    /// with no hairline piece beneath them.
    Interior,
}

/// One rectangle of the panel's background in panel coordinates, with its
/// corner radii (top left, top right, bottom right, bottom left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub radius: [f32; 4],
    pub paint: Paint,
}

/// The panel's background as pieces, drawn in order: the shadow under the
/// corners, the hairline ring, and the fill inside it. It looks the same as
/// one hairline-colored rounded rectangle under a fill rounded rectangle
/// inset by the border, but no piece is taller than a band, except the 1 px
/// side edges. Bands start at the panel's top, so a change of height moves
/// only the bottom pieces.
///
/// The corners are blocks twice the radius on a side, since the renderer
/// clamps a radius to half the shape's side.
pub fn panel_pieces(width: u32, height: u32) -> Vec<Piece> {
    let b = PANEL_BORDER;
    let r = PANEL_RADIUS;
    let c = 2 * PANEL_RADIUS as u32;
    let shadow = PANEL_RADIUS as u32;
    let inner = r - b as f32;
    let piece = |x, y, width, height, radius, paint| Piece {
        x,
        y,
        width,
        height,
        radius,
        paint,
    };
    let mut out = vec![
        piece(0, 0, shadow, shadow, [0.0; 4], Paint::Shadow),
        piece(width - shadow, 0, shadow, shadow, [0.0; 4], Paint::Shadow),
        piece(0, height - shadow, shadow, shadow, [0.0; 4], Paint::Shadow),
        piece(
            width - shadow,
            height - shadow,
            shadow,
            shadow,
            [0.0; 4],
            Paint::Shadow,
        ),
    ];
    if width < 2 * c || height < 2 * c {
        out.push(piece(0, 0, width, height, [r; 4], Paint::Line));
        out.push(piece(
            b,
            b,
            width - 2 * b,
            height - 2 * b,
            [inner; 4],
            Paint::Fill,
        ));
        return out;
    }
    let (right, bottom) = (width - c, height - c);
    // Corner blocks: the hairline's rounded corner, the fill's over it.
    let corners = [
        (0, 0, [r, 0.0, 0.0, 0.0], [inner, 0.0, 0.0, 0.0], b, b),
        (
            right,
            0,
            [0.0, r, 0.0, 0.0],
            [0.0, inner, 0.0, 0.0],
            right,
            b,
        ),
        (
            right,
            bottom,
            [0.0, 0.0, r, 0.0],
            [0.0, 0.0, inner, 0.0],
            right,
            bottom,
        ),
        (
            0,
            bottom,
            [0.0, 0.0, 0.0, r],
            [0.0, 0.0, 0.0, inner],
            b,
            bottom,
        ),
    ];
    for (x, y, line, fill, fx, fy) in corners {
        out.push(piece(x, y, c, c, line, Paint::Line));
        out.push(piece(fx, fy, c - b, c - b, fill, Paint::Fill));
    }
    // The hairline's straight edges.
    out.push(piece(c, 0, right - c, b, [0.0; 4], Paint::Line));
    out.push(piece(c, height - b, right - c, b, [0.0; 4], Paint::Line));
    out.push(piece(0, c, b, bottom - c, [0.0; 4], Paint::Line));
    out.push(piece(width - b, c, b, bottom - c, [0.0; 4], Paint::Line));
    // The fill between the corner blocks, then the middle, in bands.
    out.push(piece(c, b, right - c, c - b, [0.0; 4], Paint::Interior));
    out.push(piece(
        c,
        bottom,
        right - c,
        c - b,
        [0.0; 4],
        Paint::Interior,
    ));
    for (y, h) in spans(c, bottom, PANEL_BAND) {
        out.push(piece(b, y, width - 2 * b, h, [0.0; 4], Paint::Interior));
    }
    out
}

/// `start..end` cut into lengths of `step`, the last one shorter: (start, length).
fn spans(start: u32, end: u32, step: u32) -> impl Iterator<Item = (u32, u32)> {
    (start..end)
        .step_by(step as usize)
        .map(move |at| (at, step.min(end - at)))
}

/// The layer surface's height, whatever is listed: the tallest panel and its shadow border.
pub fn surface_height() -> u32 {
    panel_height(LIST_MAX) + 2 * SHADOW_PAD
}

/// The first line to draw so that lines `first..=last` are fully inside
/// `avail` pixels, moving `top` as little as possible.
pub fn keep_visible(heights: &[u32], top: usize, first: usize, last: usize, avail: u32) -> usize {
    if first < top {
        return first;
    }
    let mut top = top;
    while top < first && heights[top..=last].iter().sum::<u32>() > avail {
        top += 1;
    }
    top
}

/// The line of `entries` holding results row `row`.
pub fn entry_of_row(entries: &[Entry], row: usize) -> Option<usize> {
    entries.iter().position(|e| *e == Entry::Row(row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ProviderId;

    fn item(kind: Kind, title: &str) -> Item {
        Item {
            provider: ProviderId::Web,
            key: title.to_string(),
            title: title.to_string(),
            subtitle: None,
            icon: None,
            score: 0,
            kind,
            date: None,
        }
    }

    fn titles(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.title.as_str()).collect()
    }

    #[test]
    fn groups_follow_their_best_row_and_keep_rank_order_inside() {
        let ranked = vec![
            item(Kind::App, "a1"),
            item(Kind::File, "f1"),
            item(Kind::App, "a2"),
            item(Kind::Ask, "ask"),
            item(Kind::File, "f2"),
            item(Kind::Web, "web"),
        ];
        let grouped = group(ranked);
        assert_eq!(titles(&grouped), ["a1", "a2", "f1", "f2", "ask", "web"]);
    }

    #[test]
    fn long_answers_shrink_to_fit_the_card() {
        assert_eq!(answer_size(5), ANSWER_SIZE);
        assert_eq!(answer_size(ANSWER_FIT_CHARS), ANSWER_SIZE);
        assert!(answer_size(61) < ANSWER_SIZE);
        assert!(answer_size(61) >= ANSWER_SIZE_MIN);
        assert_eq!(answer_size(10_000), ANSWER_SIZE_MIN);
    }

    /// How many pieces of the hairline ring and the fill between the corner
    /// blocks cover each pixel of a `width` × `height` panel.
    fn ring_and_interior_cover(width: u32, height: u32) -> Vec<u32> {
        let mut count = vec![0; (width * height) as usize];
        for p in panel_pieces(width, height) {
            if matches!(p.paint, Paint::Line | Paint::Interior) {
                for y in p.y..p.y + p.height {
                    for x in p.x..p.x + p.width {
                        count[(y * width + x) as usize] += 1;
                    }
                }
            }
        }
        count
    }

    /// Each action as `label: keys`.
    fn actions(item: &Item, enter: Option<&'static str>) -> Vec<String> {
        pane_actions(item, enter, Some("Alt+Space"))
            .into_iter()
            .map(|a| format!("{}: {}", a.label, a.keys))
            .collect()
    }

    #[test]
    fn scrolling_keeps_the_target_lines_in_view() {
        let h = [28, 48, 48, 48, 28, 48, 48];
        // Lines 0..=3 are 172 px and fit exactly: stays put.
        assert_eq!(keep_visible(&h, 0, 3, 3, 172), 0);
        // One pixel less and line 0 scrolls away.
        assert_eq!(keep_visible(&h, 0, 3, 3, 171), 1);
        // Line 6 needs lines 4..=6 (124 px) to fit in 150.
        assert_eq!(keep_visible(&h, 0, 6, 6, 150), 4);
        // Moving up past the top pulls the top back.
        assert_eq!(keep_visible(&h, 5, 4, 4, 150), 4);
        // A header (4) and its row (5) must both be in view with row 6 below.
        assert_eq!(keep_visible(&h, 0, 4, 5, 76), 4);
    }

    #[test]
    fn stop_and_command_rows_say_what_enter_does() {
        let row = |kind, key: &str| Item {
            provider: crate::providers::ProviderId::Commands,
            key: key.into(),
            title: "x".into(),
            subtitle: None,
            icon: None,
            score: 0,
            kind,
            date: None,
        };
        assert_eq!(enter_hint(&row(Kind::Quit, "a")), Some("Quit"));
        assert_eq!(enter_hint(&row(Kind::ForceQuit, "a")), Some("Force quit"));
        assert_eq!(enter_hint(&row(Kind::Command, "a")), Some("Run"));
        assert_eq!(
            section(Kind::ForceQuit).map(Section::label),
            Some("Force quit")
        );
        let keys = |item: &Item| {
            pane_actions(item, None, None)
                .iter()
                .map(|a| a.label)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            keys(&row(Kind::Command, "run:ls")),
            ["Run", "Run without a terminal"]
        );
        assert_eq!(
            keys(&row(Kind::Command, "ran:ls")),
            ["Run", "Run without a terminal", "Remove"]
        );
    }
}
