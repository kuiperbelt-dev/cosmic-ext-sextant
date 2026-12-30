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

/// What says that a kind of result is switched off.
fn off_note(id: ProviderId) -> String {
    match id {
        ProviderId::Apps | ProviderId::Windows => fl!("note-apps-off"),
        ProviderId::Files => fl!("note-files-off"),
        ProviderId::Actions => fl!("note-actions-off"),
        ProviderId::Clipboard => fl!("note-clipboard-off"),
        ProviderId::Contacts => fl!("note-contacts-off"),
        ProviderId::Calendar => fl!("note-calendar-off"),
        ProviderId::Web => fl!("note-web-off"),
        _ => fl!("note-kind-off"),
    }
}

pub fn note(query: &str, mode: Mode, off: impl Fn(ProviderId) -> bool, due: bool) -> Option<Note> {
    let (only, text) = scope(query, mode);
    let typed = !text.trim().is_empty();
    let said = |text: String| {
        Some(Note {
            text: Some(text),
            turn_on: None,
        })
    };
    let Some(kinds) = only else {
        return match (typed, due) {
            (false, _) => None,
            (true, true) => Some(Note::default()),
            (true, false) => said(fl!("note-none")),
        };
    };
    // "/ask" and ">" have rows of their own to say what they need.
    if matches!(kinds, [ProviderId::Ai] | [ProviderId::Commands]) {
        return None;
    }
    if kinds.iter().all(|&id| off(id)) {
        return Some(Note {
            text: Some(off_note(kinds[0])),
            turn_on: Some(kinds),
        });
    }
    if due {
        return Some(Note::default());
    }
    match (typed, kinds) {
        (false, [ProviderId::Clipboard]) => said(fl!("note-nothing-copied")),
        (false, [ProviderId::Files]) => said(fl!("note-no-recent")),
        (false, _) => None,
        (true, _) => said(fl!("note-none")),
    }
}
