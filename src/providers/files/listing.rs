//! What a folder holds, for a path that is being typed.

use std::path::Path;

use super::index::{Hit, fold};
use crate::frecency::MAX_BOOST_STEP;

/// A name that holds what was typed; one that starts with it is [`MAX_BOOST_STEP`] higher,
/// so no number of earlier picks puts the first before the second.
const HOLDS: u32 = 2000;

/// The first `limit` entries of `dir` for `typed`, by name, and how many there are. Names
/// that start with it come first, then names that hold it. A name typed in full is left
/// out: its own row opens it. Hidden entries are listed once a dot is typed.
pub fn matching(dir: &Path, typed: &str, limit: usize) -> (Vec<Hit>, usize) {
    let wanted = fold(typed);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (Vec::new(), 0);
    };
    let mut found: Vec<(u32, String, std::fs::DirEntry)> = entries
        .flatten()
        .filter_map(|e| {
            // A name that is not text can't be typed or opened by its row's key.
            let name = e.file_name().into_string().ok()?;
            if name == typed || (name.starts_with('.') && !typed.starts_with('.')) {
                return None;
            }
            let folded = fold(&name);
            let score = if folded.starts_with(&wanted) {
                HOLDS + MAX_BOOST_STEP
            } else if folded.contains(&wanted) {
                HOLDS
            } else {
                return None;
            };
            Some((score, name, e))
        })
        .collect();
    let count = found.len();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.truncate(limit);
    let hits = found.into_iter().map(|(score, name, e)| Hit {
        score,
        dir: e.path().is_dir(),
        path: e.path(),
        name,
    });
    (hits.collect(), count)
}
