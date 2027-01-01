//! What is listed while nothing is typed, built from what is already in memory so that
//! it is drawn with the window.

use super::Sextant;
use crate::engine::{Mode, parse_kind, scope};
use crate::layout;
use crate::providers::actions::{SEARCH_KEY, search_row};
use crate::providers::files::recent::SHOWN;
use crate::providers::{Item, ProviderId, commands, examples};
use crate::start::{self, Candidate};

/// Apps or actions listed under their filter.
const FILTERED: usize = 20;

impl Sextant {
    /// The filter whose list this is, when nothing is typed and there is one to build.
    fn untyped(&self) -> Option<Mode> {
        if self.step.is_some() || self.confirm.is_some() || self.ai.is_some() {
            return None;
        }
        let (only, text) = scope(&self.query, self.mode);
        if !text.trim().is_empty() {
            return None;
        }
        match only {
            None => Some(Mode::All),
            Some([ProviderId::Files]) => Some(Mode::Files),
            Some([ProviderId::Actions, ..]) => Some(Mode::Actions),
            Some(ids) if ids.contains(&ProviderId::Apps) => Some(Mode::Apps),
            Some(_) => None,
        }
    }

    /// Whether the list is the one before typing, which has no headers.
    pub(super) fn headerless(&self) -> bool {
        self.config.suggestions && self.query.is_empty() && self.untyped() == Some(Mode::All)
    }

    /// The rows for nothing typed, after the `offers` of this show; None when something
    /// is typed or the filter lists its rows itself.
    pub(super) fn untyped_rows(&mut self) -> Option<Vec<Item>> {
        let mode = self.untyped()?;
        let suggest = self.config.suggestions && self.forgetting.is_none();
        let offers = self.offers.clone();
        let rows = match mode {
            Mode::All if self.config.suggestions => {
                let mut rows = offers;
                if suggest {
                    rows.extend(self.suggested());
                    rows.extend(self.recent_searches());
                }
                let left = start::ROWS.saturating_sub(rows.len());
                rows.extend(self.recent_files(left));
                rows
            }
            Mode::All => {
                let mut rows = offers;
                rows.extend(self.recent_files(SHOWN));
                layout::group(rows)
            }
            Mode::Files => self.recent_files(SHOWN),
            Mode::Apps if suggest => self.used_apps(),
            Mode::Actions if suggest => self.used_actions(),
            _ => return None,
        };
        Some(rows)
    }

    fn recent_files(&mut self, n: usize) -> Vec<Item> {
        if !self.engine.enabled(ProviderId::Files) {
            return Vec::new();
        }
        let all = self.files.recent();
        let hide = self.config.hide_clutter;
        let memory = self.engine.memory();
        let kept = all
            .into_iter()
            .filter(|r| !hide || !r.clutter || memory.picks(&r.item.key) > 0)
            .map(|r| r.item);
        start::spread(kept, n)
    }

    fn recent_searches(&mut self) -> Vec<Item> {
        let memory = self.engine.memory();
        let held = [&self.deleted, &self.clearing];
        let skip = |q: &str| {
            memory.was_asked(q)
                || held.iter().any(|h| h.searches().iter().any(|s| s == q))
                || parse_kind(q).is_some_and(|(ids, _)| ids == [ProviderId::Ai])
                || commands::parse(q).is_some()
                || examples::asked(q)
                || crate::providers::answers::is_sum(q)
                // What a typed path opened is among the recent files.
                || crate::providers::paths::partial(q, std::path::Path::new("/")).is_some()
        };
        let texts = start::searches(self.history.newest_first(), skip);
        texts.iter().map(|q| search_row(q)).collect()
    }

    /// Notes the app whose last window closed since the last show.
    fn note_closed(&mut self) {
        if let Some(app) = self.windows.last_closed() {
            self.engine.memory().closed(&app);
        }
    }

    fn suggested(&mut self) -> Vec<Item> {
        self.note_closed();
        let now = super::now_secs();
        let memory = self.engine.memory();
        let habits: Vec<String> = memory.habits(now).into_iter().map(String::from).collect();
        let mut used: Vec<(String, f64)> = memory
            .keys()
            .into_iter()
            .map(|k| (k.to_string(), memory.weight(k, now)))
            .collect();
        let closed_app = memory.last_closed().map(String::from);
        let closed = closed_app.and_then(|a| self.engine.key_of_window(&a));
        if let Some(key) = &closed
            && !used.iter().any(|(k, _)| k == key)
        {
            used.push((key.clone(), 0.0));
        }
        let open: Vec<String> = self
            .windows
            .app_ids()
            .iter()
            .map(|id| id.to_lowercase())
            .collect();
        let candidates = used
            .into_iter()
            .filter_map(|(key, weight)| {
                let row = self.engine.row(&key)?;
                (!crate::providers::cautious(&row)).then(|| Candidate {
                    habit: habits.contains(&key),
                    open: self
                        .engine
                        .window_ids(&key)
                        .iter()
                        .any(|w| open.contains(w)),
                    key,
                    weight,
                })
            })
            .collect();
        let mut keys = start::suggest(candidates, closed.as_deref());
        if keys.is_empty() {
            keys = self.pinned_apps();
            keys.truncate(start::SUGGESTED);
        }
        keys.iter().filter_map(|k| self.engine.row(k)).collect()
    }

    fn pinned_apps(&self) -> Vec<String> {
        start::dock_apps()
            .into_iter()
            .map(|id| format!("app:{id}"))
            .filter(|key| self.engine.row(key).is_some())
            .collect()
    }

    /// The most used apps, or those of the dock while none was picked.
    fn used_apps(&mut self) -> Vec<Item> {
        let now = super::now_secs();
        let memory = self.engine.memory();
        let mut keys: Vec<(f64, String)> = memory
            .keys()
            .into_iter()
            .filter(|k| k.starts_with("app:"))
            .map(|k| (memory.weight(k, now), k.to_string()))
            .collect();
        keys.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut keys: Vec<String> = keys.into_iter().map(|(_, k)| k).collect();
        if keys.is_empty() {
            keys = self.pinned_apps();
        }
        let rows = keys.iter().filter_map(|k| self.engine.row(k));
        rows.take(FILTERED).collect()
    }

    /// The commands, then the actions used lately and the common ones.
    fn used_actions(&mut self) -> Vec<Item> {
        let mut keys: Vec<String> = self
            .engine
            .memory()
            .keys()
            .into_iter()
            .filter(|k| k.starts_with("action:") || k.starts_with("settings:"))
            .filter(|k| !k.starts_with(SEARCH_KEY))
            .map(String::from)
            .collect();
        let commands: Vec<String> = crate::steps::keys().collect();
        keys.retain(|k| !commands.contains(k));
        keys.splice(0..0, commands);
        for &common in start::COMMON_ACTIONS {
            if !keys.iter().any(|k| k == common) {
                keys.push(common.to_string());
            }
        }
        let rows = keys.iter().filter_map(|k| self.engine.row(k));
        rows.filter(|r| !crate::providers::cautious(r))
            .take(FILTERED)
            .collect()
    }
}
