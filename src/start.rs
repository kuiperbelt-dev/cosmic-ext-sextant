//! The rules of the list shown before anything is typed: which apps and actions are
//! suggested, which searches are offered again, which recent files are listed, and what
//! is remembered for that beyond `picks.tsv` and `history.txt`.

use std::path::PathBuf;

use crate::providers::Item;

/// Rows of the whole list: what fits without scrolling.
pub const ROWS: usize = 9;
pub const SUGGESTED: usize = 4;
pub const SEARCHES: usize = 2;
/// Suggestions kept even when their apps are open.
const AT_LEAST: usize = 2;
/// Files of one folder listed one after another at most.
const FOLDER_RUN: usize = 3;
const HABIT_FACTOR: f64 = 1.5;
/// Actions listed for the Actions filter after the ones used before.
pub const COMMON_ACTIONS: &[&str] = &[
    "action:lock",
    "action:suspend",
    "action:screenshot",
    "action:dark-mode",
    "action:dnd",
    "action:sextant-settings",
];

/// An app or action that could be suggested.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub key: String,
    /// How much it is used lately (`Frecency::weight`).
    pub weight: f64,
    /// Picked around this hour on several days.
    pub habit: bool,
    /// An app that has a window now.
    pub open: bool,
}

/// The keys to suggest, best first. Open apps are left out unless fewer than two would
/// remain. The app closed last is always among them.
pub fn suggest(mut all: Vec<Candidate>, closed: Option<&str>) -> Vec<String> {
    let rank = |c: &Candidate| c.weight * if c.habit { HABIT_FACTOR } else { 1.0 };
    all.sort_by(|a, b| rank(b).total_cmp(&rank(a)).then(a.key.cmp(&b.key)));
    let (open, mut shown): (Vec<_>, Vec<_>) = all.into_iter().partition(|c| c.open);
    for c in open {
        if shown.len() >= AT_LEAST {
            break;
        }
        shown.push(c);
    }
    let mut keys: Vec<String> = shown.into_iter().map(|c| c.key).collect();
    let late = closed.and_then(|k| keys.iter().position(|have| have == k));
    if let Some(at) = late.filter(|&at| at >= SUGGESTED) {
        keys.swap(SUGGESTED - 1, at);
    }
    keys.truncate(SUGGESTED);
    keys
}

/// Whether text looks like a password or a key: one long word that mixes letters,
/// digits and, for shorter ones, both cases or signs.
pub fn looks_secret(text: &str) -> bool {
    let text = text.trim();
    let n = text.chars().count();
    if n < 8 || text.contains(char::is_whitespace) {
        return false;
    }
    let has = |f: fn(char) -> bool| text.chars().any(f);
    if !(has(|c| c.is_alphabetic()) && has(|c| c.is_ascii_digit())) {
        return false;
    }
    let mixed = has(char::is_lowercase) && has(char::is_uppercase);
    let signs = has(|c| c.is_ascii_punctuation() && !".-_/".contains(c));
    n >= 16 || mixed || signs
}

/// The newest searches worth running again, from `history` newest first. `skip` leaves
/// out what must not be offered.
pub fn searches<'a>(
    history: impl Iterator<Item = &'a str>,
    skip: impl Fn(&str) -> bool,
) -> Vec<String> {
    history
        .filter(|q| !looks_secret(q) && !skip(q))
        .take(SEARCHES)
        .map(str::to_string)
        .collect()
}

/// At most `n` of `files`, in their order, with no more than three of one folder in a row.
pub fn spread(files: impl Iterator<Item = Item>, n: usize) -> Vec<Item> {
    let folder = |i: &Item| std::path::Path::new(&i.key).parent().map(PathBuf::from);
    let mut out: Vec<Item> = Vec::new();
    for file in files {
        if out.len() >= n {
            break;
        }
        let run = out
            .iter()
            .rev()
            .take_while(|have| folder(have) == folder(&file))
            .count();
        if run < FOLDER_RUN {
            out.push(file);
        }
    }
    out
}

/// The app IDs in a list the dock saves, `["a", "b"]`.
pub fn pinned(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The apps pinned in the dock: the user's list, else the desktop's own.
pub fn dock_apps() -> Vec<String> {
    let file = "cosmic/com.system76.CosmicAppList/v1/favorites";
    [
        crate::superkey::config_home().join(file),
        PathBuf::from("/usr/share").join(file),
    ]
    .iter()
    .find_map(|path| std::fs::read_to_string(path).ok())
    .map(|text| pinned(&text))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_and_skipped_text_are_not_offered_again() {
        assert!(looks_secret("Tr0ub4dor&3"));
        assert!(looks_secret("hunter2!x"));
        assert!(looks_secret("abcd1234efgh5678"));
        for plain in [
            "firefox",
            "python3.12",
            "tax return 2025",
            "IMG_2041",
            "libcosmic",
        ] {
            assert!(!looks_secret(plain), "{plain}");
        }
        let history = ["2+2", "Tr0ub4dor&3", "garden plan", "invoice", "older"];
        assert_eq!(
            searches(history.into_iter(), |q| q == "2+2"),
            ["garden plan", "invoice"]
        );
    }
}
