//! What an empty list says, so that "nothing found", "nothing copied yet" and "switched
//! off" don't look the same.

use crate::engine::{Mode, scope};
use crate::providers::ProviderId;

/// The line shown in place of the rows, with the button that helps.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Note {
    /// None while rows are still on their way: the panel only keeps its height.
    pub text: Option<String>,
    /// The switched-off providers its "Turn on" button brings back.
    pub turn_on: Option<&'static [ProviderId]>,
}

fn kind_name(id: ProviderId) -> &'static str {
    match id {
        ProviderId::Apps | ProviderId::Windows => "Apps",
        ProviderId::Files => "Files",
        ProviderId::Actions => "Actions",
        ProviderId::Clipboard => "Clipboard history",
        ProviderId::Contacts => "Contacts",
        ProviderId::Calendar => "Calendar",
        ProviderId::Web => "Web search",
        _ => "This kind",
    }
}

/// The note for a search that lists no row, or None where the panel is just the field:
/// nothing typed and nothing to browse. `off` says whether a kind is switched off, `due`
/// whether rows are still being looked for.
pub fn note(query: &str, mode: Mode, off: impl Fn(ProviderId) -> bool, due: bool) -> Option<Note> {
    let (only, text) = scope(query, mode);
    let typed = !text.trim().is_empty();
    let said = |text: &str| {
        Some(Note {
            text: Some(text.to_string()),
            turn_on: None,
        })
    };
    let Some(kinds) = only else {
        return match (typed, due) {
            (false, _) => None,
            (true, true) => Some(Note::default()),
            (true, false) => said("No results"),
        };
    };
    // "/ask" and ">" have rows of their own to say what they need.
    if matches!(kinds, [ProviderId::Ai] | [ProviderId::Commands]) {
        return None;
    }
    if kinds.iter().all(|&id| off(id)) {
        return Some(Note {
            text: Some(format!("{} is off", kind_name(kinds[0]))),
            turn_on: Some(kinds),
        });
    }
    if due {
        return Some(Note::default());
    }
    match (typed, kinds) {
        (false, [ProviderId::Clipboard]) => said("Nothing copied yet"),
        (false, [ProviderId::Files]) => said("No recent files"),
        (false, _) => None,
        (true, _) => said("No results"),
    }
}
