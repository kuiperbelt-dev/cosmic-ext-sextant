//! What the launcher window shows, as pure functions: which section each row
//! belongs to, the order the sections appear in, what Enter will do, how the
//! panel splits between the list and the preview pane, and how tall it is.
//! The view draws exactly these sizes, so the compositor can be told the panel's
//! height before the panel is drawn.

use std::sync::atomic::{AtomicU32, Ordering};

use cosmic::cosmic_theme::Spacing;
use sextant_answers::connector;

use crate::providers::{Extra, Item, Kind};

/// The theme's spacing, read each time so that a change of density takes effect.
fn space() -> Spacing {
    cosmic::theme::spacing()
}

/// Line heights of libcosmic's body and caption text.
pub const BODY_LINE: u32 = 21;
pub const CAPTION_LINE: u32 = 17;
/// Line heights of the pane's title and its lines of text.
const PANE_TITLE_LINE: u32 = 25;
const PANE_LINE: u32 = 17;
/// The height of anything clicked that is drawn here: a chip, Undo, a key in the pane.
pub fn chip_height() -> u32 {
    u32::from(space().space_l)
}

/// Logical pixels. Every drawn row has a height known from the theme's spacing, so the
/// panel's height is known from the rows alone.
pub const PANEL_WIDTH: u32 = 900;
/// The hairline around the panel.
pub const PANEL_BORDER: u32 = 1;
/// The list's share of the panel's inner width, in percent; the preview pane
/// takes the rest, past a one-pixel divider.
pub const LIST_SHARE_PCT: u32 = 56;
pub const DIVIDER_WIDTH: u32 = 1;
/// Transparent border around the panel; the drop shadow is drawn into it.
pub const SHADOW_PAD: u32 = 40;
pub fn field_height() -> u32 {
    u32::from(space().space_xl + space().space_xs)
}
pub fn chips_height() -> u32 {
    chip_height() + u32::from(space().space_xxs)
}
pub const SEPARATOR_HEIGHT: u32 = 1;
/// Space above and below the list, inside the panel.
pub fn list_pad_top() -> u32 {
    u32::from(space().space_xxs)
}
pub fn list_pad_bottom() -> u32 {
    u32::from(space().space_xxs)
}
pub fn row_height() -> u32 {
    BODY_LINE + CAPTION_LINE + u32::from(space().space_xxs)
}
pub fn header_height() -> u32 {
    u32::from(space().space_m + space().space_xxxs)
}
/// The list area is never shorter than this while the pane is shown, so a short
/// list leaves the pane its room.
pub fn pane_min_height() -> u32 {
    list_max()
}
/// The launcher panel's corner radius, its own at every corner style.
pub const PANEL_RADIUS: f32 = 14.0;
/// Larger than any chip is tall: fully rounded ends.
pub const PILL_RADIUS: f32 = 100.0;
/// How far under the top of the screen the panel opens, when the screen is tall enough.
pub const PANEL_TOP: u32 = 140;
/// The least space left above and below the panel on a short screen.
const SCREEN_EDGE: u32 = 8;
/// The height the compositor last gave a surface filling a screen, the smallest one's.
static SCREEN: AtomicU32 = AtomicU32::new(u32::MAX);
/// The height the open launcher is laid out in: it must not change while it is up.
static ROOM: AtomicU32 = AtomicU32::new(u32::MAX);

/// Says how tall the shortest screen is, panel and dock left out.
pub fn screen_measured(height: u32) {
    SCREEN.store(height, Ordering::Relaxed);
}

/// Lays the launcher out for the screen as last measured.
pub fn adopt_screen() {
    ROOM.store(SCREEN.load(Ordering::Relaxed), Ordering::Relaxed);
}

/// The list's height on a screen with room for all of it.
fn list_wanted() -> u32 {
    9 * row_height() + 2
}

/// How much the panel is over what the screen holds.
fn short_by() -> u32 {
    let panel = field_height()
        + chips_height()
        + SEPARATOR_HEIGHT
        + list_pad_top()
        + list_wanted()
        + list_pad_bottom();
    (panel + 2 * SCREEN_EDGE).saturating_sub(ROOM.load(Ordering::Relaxed))
}

/// The list never grows past this; it scrolls instead.
pub fn list_max() -> u32 {
    list_wanted().saturating_sub(short_by())
}

/// The panel's distance from the top: less than [`PANEL_TOP`] when it would not fit under it.
pub fn panel_top() -> u32 {
    let below = panel_height(list_max()) + SCREEN_EDGE;
    PANEL_TOP.min(ROOM.load(Ordering::Relaxed).saturating_sub(below))
}

/// The AI answer takes the panel's full height.
pub fn ai_list_height() -> u32 {
    list_max()
}
/// Horizontal padding of the search field's row.
pub fn field_pad_x() -> u16 {
    space().space_s
}
/// Padding left and right of the text inside the search input.
pub fn input_pad_x() -> u16 {
    space().space_xxs
}
pub const SEARCH_GLYPH_SIZE: u16 = 18;
pub fn search_glyph_pad() -> u16 {
    space().space_xxs
}
/// Gap between mode chips, and between a chip's label and its key.
pub fn chip_gap() -> u16 {
    space().space_xxs
}
pub fn chip_inner_gap() -> u16 {
    space().space_xxxs
}
pub fn chip_pad_x() -> u16 {
    space().space_xs
}
pub fn chips_pad_x() -> u16 {
    space().space_s
}
/// Space left and right of the list, inside the panel.
pub fn list_pad_x() -> u16 {
    space().space_xxs
}
pub fn header_pad_x() -> u16 {
    space().space_xs
}
pub fn header_pad_bottom() -> u16 {
    space().space_xxxs
}
/// Gap between a row's icon and its text.
pub fn row_gap() -> u16 {
    space().space_xs
}
pub fn row_pad_left() -> u16 {
    space().space_xxs
}
pub fn row_pad_right() -> u16 {
    space().space_xs
}
/// The preview pane's padding and the gaps between its blocks.
pub fn pane_pad_top() -> u16 {
    space().space_m
}
pub fn pane_pad_x() -> u16 {
    space().space_s + space().space_xxxs
}
pub fn pane_pad_bottom() -> u16 {
    space().space_s
}
pub const PANE_ICON_SIZE: u16 = 64;
/// The square the icon of a file without a thumbnail sits in.
pub const PANE_ICON_BOX: u16 = 96;
/// The height of the box a file's thumbnail or a copied image is scaled into in the pane, where
/// the keys and facts leave that much.
pub const PANE_PICTURE_H: u32 = 170;
/// The box is never lower than this; the facts give way first.
pub const PANE_PICTURE_LEAST: u32 = 80;

/// The preview pane's height beside a list of `list` pixels.
pub fn pane_height(list: u32) -> u32 {
    list_pad_top() + area_height(list) + list_pad_bottom() - 2 * PANEL_BORDER
}

/// What a row's pane has under its picture or icon.
#[derive(Debug, Clone, Copy)]
pub struct PaneText {
    /// The line about the row, and the one about sending a question.
    pub about: u32,
    pub body: u32,
    pub keys: u32,
    pub facts: u32,
}

/// Room in a pane `height` high for a picture that wants `wanted` and may shrink to `least`,
/// over `text`: the picture's height, and whether the facts are shown. The keys always are.
pub fn pane_fit(height: u32, wanted: u32, least: u32, text: PaneText) -> (u32, bool) {
    let block = u32::from(pane_block_gap());
    let line = PANE_LINE + u32::from(pane_line_gap());
    let lines = |count: u32, each: u32| if count == 0 { 0 } else { block + count * each };
    let fixed = u32::from(pane_pad_top() + pane_icon_gap() + pane_pad_bottom())
        + PANE_TITLE_LINE
        + text.about * PANE_LINE
        + lines(text.body, line)
        + lines(text.keys, chip_height());
    let facts = lines(text.facts, line);
    let shown = facts > 0 && height >= fixed + facts + least;
    let left = height.saturating_sub(fixed + if shown { facts } else { 0 });
    (left.clamp(least, wanted.max(least)), shown)
}
/// A file's thumbnail with a side this long fills the picture box. A smaller one is all there
/// is of a small picture, which is drawn as it is.
pub const PICTURE_FILLS: u32 = 256;
pub const PANE_TITLE_SIZE: f32 = 19.0;
pub const PANE_TEXT_SIZE: f32 = 13.0;
/// Space after the icon, and between the title block, actions and facts.
pub fn pane_icon_gap() -> u16 {
    space().space_xs
}
pub fn pane_block_gap() -> u16 {
    space().space_s
}
pub fn pane_line_gap() -> u16 {
    space().space_xxxs
}
/// Width of a fact's label column in the pane.
pub const FACT_LABEL_WIDTH: f32 = 72.0;
/// Space between an answer's lead, value and note.
pub fn answer_line_gap() -> u16 {
    space().space_xxxs
}
/// Lines of body text (a clipboard entry, related conversions) shown at most.
pub const PANE_BODY_LINES: usize = 5;
/// Whole lines of a copied text that fit under its keys and facts, and their height.
pub const PANE_TEXT_LINES: u16 = 12;
pub const PANE_TEXT_LINE: u16 = 18;
/// Horizontal padding of the AI answer panel.
pub fn ai_pad_x() -> u16 {
    space().space_s
}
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
    /// An app's own results, under its name.
    FromApp(&'static str),
}

impl Section {
    pub fn label(self) -> String {
        match self {
            Section::Apps => word!("section-apps"),
            Section::Windows => word!("section-windows"),
            Section::Actions => word!("section-actions"),
            Section::Files => word!("section-files"),
            Section::Clipboard => word!("section-clipboard"),
            Section::People => word!("section-people"),
            Section::Events => word!("section-events"),
            Section::Commands => word!("section-commands"),
            Section::Quit => word!("section-quit"),
            Section::ForceQuit => word!("section-force-quit"),
            Section::Web => word!("section-web"),
            Section::Examples => word!("section-examples"),
            Section::FromApp(name) => name.to_string(),
        }
    }
}

/// The Files heading: how many are listed of how many match, when not all are. `found` stops
/// counting at `most`.
pub fn files_heading(listed: usize, found: usize, most: usize) -> String {
    let label = Section::Files.label();
    if found <= listed || listed == 0 {
        return label;
    }
    if found >= most {
        fl!(
            "files-some-or-more",
            label = label,
            listed = listed,
            found = found
        )
    } else {
        fl!("files-some", label = label, listed = listed, found = found)
    }
}

/// The section a row is listed under; answers stand alone, first.
pub fn section(kind: Kind) -> Option<Section> {
    match kind {
        Kind::App => Some(Section::Apps),
        Kind::Answer => None,
        Kind::Window => Some(Section::Windows),
        Kind::Action | Kind::Step => Some(Section::Actions),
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
        Kind::StepRow => Some(Section::Actions),
        Kind::FromApp(name) => Some(Section::FromApp(name)),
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

/// What Enter does, as the hint and the pane name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enter {
    Open,
    Copy,
    Switch,
    Run,
    Quit,
    ForceQuit,
    Search,
    Ask,
    Try,
    Write,
    Add,
    Save,
    Use,
}

impl Enter {
    pub fn label(self) -> String {
        match self {
            Enter::Open => word!("enter-open"),
            Enter::Copy => word!("enter-copy"),
            Enter::Switch => word!("enter-switch"),
            Enter::Run => word!("enter-run"),
            Enter::Quit => word!("enter-quit"),
            Enter::ForceQuit => word!("enter-force-quit"),
            Enter::Search => word!("enter-search"),
            Enter::Ask => word!("enter-ask"),
            Enter::Try => word!("enter-try"),
            Enter::Write => word!("enter-write"),
            Enter::Add => word!("enter-add"),
            Enter::Save => word!("enter-save"),
            Enter::Use => word!("enter-use"),
        }
    }
}

/// What Enter does with a row, for the hint at its right edge. None for rows
/// Enter does nothing on.
pub fn enter_hint(item: &Item) -> Option<Enter> {
    if item.key.starts_with("hint:") && item.key != crate::accounts::SIGN_IN_KEY {
        return None;
    }
    if item.key == crate::providers::actions::ASK_SETUP_KEY {
        return Some(Enter::Open);
    }
    Some(match item.kind {
        Kind::App | Kind::File | Kind::Path | Kind::Event | Kind::Step => Enter::Open,
        Kind::StepRow => match item.extra {
            Extra::Enter(enter) => enter,
            _ => Enter::Run,
        },
        Kind::Answer | Kind::Clip | Kind::Contact => Enter::Copy,
        Kind::Window => Enter::Switch,
        Kind::Action | Kind::Command => Enter::Run,
        Kind::Quit => Enter::Quit,
        Kind::ForceQuit => Enter::ForceQuit,
        Kind::Web => Enter::Search,
        Kind::Ask => Enter::Ask,
        Kind::Example => Enter::Try,
        Kind::Search => Enter::Search,
        Kind::FromApp(_) => Enter::Open,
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
        (Kind::Ask, _) => fl!("web-ask-note", quoted = quoted),
        // Last, so a long query cuts it off rather than itself.
        (_, Some(opens)) if opens != crate::providers::web::opens() => {
            format!("{quoted} · {opens}")
        }
        _ => quoted.to_string(),
    }
}

/// A Web or Ask row's short title and its quoted query, for the narrow places: of "Search
/// Google for “fire”", `Search Google` and `“fire”`.
pub fn short_web(item: &Item) -> Option<(&str, &str)> {
    match &item.extra {
        Extra::Web { head, quoted } => Some((head, quoted)),
        _ => None,
    }
}

/// The line above an answer's value: the question's left side, as in
/// `5 miles =` for `5 miles in km`.
pub fn question_lead(query: &str) -> String {
    let query = query.trim();
    let left = connector(query).map_or(query, |at| query[..at].trim_end());
    format!("{left} =")
}

/// What kind of answer a query without a detail line gets.
pub fn answer_label(query: &str) -> String {
    if connector(query).is_some() {
        word!("answer-conversion")
    } else {
        word!("answer-calculation")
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
        Entry::Header(_) => header_height(),
        Entry::Row(_) => row_height(),
    }
}

/// Height of the list area: all the lines, up to [`list_max`].
pub fn list_height(heights: &[u32]) -> u32 {
    heights.iter().sum::<u32>().min(list_max())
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
        list.max(pane_min_height())
    }
}

/// The panel's height for a list of `list` pixels (0 for no rows).
pub fn panel_height(list: u32) -> u32 {
    let chrome = field_height() + chips_height();
    if list == 0 {
        chrome
    } else {
        chrome + SEPARATOR_HEIGHT + list_pad_top() + area_height(list) + list_pad_bottom()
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
        pane_width(inner_width()) - 2 * u32::from(pane_pad_x()),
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
    pub label: String,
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
    enter: Option<Enter>,
    preview_key: Option<&str>,
) -> Vec<PaneAction> {
    let act = |label: String, keys: &str, does| PaneAction {
        label,
        does,
        keys: keys.to_string(),
    };
    let Some(primary) = enter.or_else(|| enter_hint(item)) else {
        return Vec::new();
    };
    let mut out = vec![act(primary.label(), "↵", RowKey::Activate)];
    if item.kind == Kind::Search {
        out.push(act(fl!("pane-remove-from-list"), "Delete", RowKey::Delete));
    }
    if crate::providers::paths::is_file_row(item) {
        out.push(act(fl!("pane-open-folder"), "Ctrl+Enter", RowKey::Reveal));
        out.push(act(fl!("pane-open-with"), "Ctrl+Shift+O", RowKey::OpenWith));
        if let Some(key) = preview_key {
            out.push(act(fl!("pane-preview"), key, RowKey::Preview));
        }
    }
    match item.kind {
        Kind::Contact if primary != Enter::Copy => {
            out.push(act(Enter::Copy.label(), "Ctrl+Enter", RowKey::Reveal))
        }
        Kind::Clip => {
            out.push(act(fl!("pane-pin"), "Ctrl+Shift+P", RowKey::Pin));
            out.push(act(fl!("pane-delete"), "Ctrl+D", RowKey::Delete));
        }
        Kind::Command => {
            out.push(act(fl!("pane-run-quietly"), "Shift+Enter", RowKey::Quiet));
            if crate::providers::commands::is_past(item) {
                out.push(act(fl!("pane-remove"), "Ctrl+D", RowKey::Delete));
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
    panel_height(list_max()) + 2 * SHADOW_PAD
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
}
