//! What the user picks, how often and how recently, so frequent picks rank first.
//! Stored as tab-separated `key, count, last-picked epoch seconds` lines.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// A pick's weight halves every two weeks.
const HALF_LIFE_SECS: f64 = 14.0 * 86_400.0;
/// The most frecency can add to a match score. Name-prefix matches score about
/// 1000 more than fuzzy ones (see providers::apps), so heavy use lifts an app
/// within its match class without burying a better match.
const MAX_BOOST: f64 = 600.0;
/// A score gap no frecency boost can close.
pub const MAX_BOOST_STEP: u32 = MAX_BOOST as u32 + 1;

#[derive(Debug, Default)]
pub struct Frecency {
    picks: HashMap<String, (u32, u64)>,
    path: Option<PathBuf>,
    uses: Uses,
}

/// Picks kept with their day and hour.
const USES_KEPT: usize = 400;
/// Questions to Ask AI remembered, so they are not offered as searches.
const ASKED_KEPT: usize = 50;

/// What the list before typing needs beyond `picks.tsv`, in `uses.tsv` beside it:
/// `used key day hour`, `asked text` and `closed app-id` lines, tab-separated.
#[derive(Debug, Default)]
struct Uses {
    used: Vec<(String, i32, u32)>,
    asked: Vec<String>,
    closed: Option<String>,
}

impl Uses {
    fn parse(text: &str) -> Uses {
        let mut uses = Uses::default();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[..] {
                ["used", key, day, hour] => {
                    if let (Ok(day), Ok(hour)) = (day.parse(), hour.parse()) {
                        uses.used.push((key.to_string(), day, hour));
                    }
                }
                ["asked", text] => uses.asked.push(text.to_string()),
                ["closed", app] => uses.closed = Some(app.to_string()),
                _ => {}
            }
        }
        uses
    }

    fn text(&self) -> String {
        let used = self
            .used
            .iter()
            .map(|(k, d, h)| format!("used\t{k}\t{d}\t{h}\n"));
        let asked = self.asked.iter().map(|q| format!("asked\t{q}\n"));
        let closed = self.closed.iter().map(|a| format!("closed\t{a}\n"));
        used.chain(asked).chain(closed).collect()
    }

    /// The keys picked within an hour of `hour` on several days.
    fn habits(&self, hour: u32) -> HashSet<&str> {
        let mut days: HashMap<&str, HashSet<i32>> = HashMap::new();
        for (key, day, h) in &self.used {
            let apart = h.abs_diff(hour);
            if apart.min(24 - apart.min(24)) <= 1 {
                days.entry(key).or_default().insert(*day);
            }
        }
        days.into_iter()
            .filter(|(_, d)| d.len() >= HABIT_DAYS)
            .map(|(k, _)| k)
            .collect()
    }
}

/// Days a pick's hour must repeat on to count as a habit.
const HABIT_DAYS: usize = 3;

/// The local day and hour of `now`.
fn day_hour(now: u64) -> (i32, u32) {
    use chrono::{Datelike, Timelike};
    let at = chrono::DateTime::from_timestamp(now as i64, 0)
        .unwrap_or_default()
        .with_timezone(&chrono::Local);
    (at.num_days_from_ce(), at.hour())
}

impl Frecency {
    pub fn load(path: PathBuf) -> Frecency {
        let mut picks = HashMap::new();
        if let Ok(text) = std::fs::read_to_string(&path) {
            for line in text.lines() {
                let mut f = line.split('\t');
                if let (Some(k), Some(c), Some(t)) = (f.next(), f.next(), f.next())
                    && let (Ok(c), Ok(t)) = (c.parse(), t.parse())
                {
                    picks.insert(k.to_string(), (c, t));
                }
            }
        }
        let uses = std::fs::read_to_string(path.with_file_name("uses.tsv"))
            .map(|t| Uses::parse(&t))
            .unwrap_or_default();
        Frecency {
            picks,
            path: Some(path),
            uses,
        }
    }

    /// `$XDG_STATE_HOME/cosmic-ext-sextant/picks.tsv`.
    pub fn default_path() -> PathBuf {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
            });
        state.join("cosmic-ext-sextant/picks.tsv")
    }

    /// Picks of `key`, each counting half as much after every two weeks.
    pub fn weight(&self, key: &str, now: u64) -> f64 {
        let Some(&(count, last)) = self.picks.get(key) else {
            return 0.0;
        };
        let age = now.saturating_sub(last) as f64;
        f64::from(count) * 0.5f64.powf(age / HALF_LIFE_SECS)
    }

    /// Every picked key, the last picked first.
    pub fn keys(&self) -> Vec<&str> {
        let mut keys: Vec<(&str, u64)> = self
            .picks
            .iter()
            .map(|(k, &(_, last))| (k.as_str(), last))
            .collect();
        keys.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        keys.into_iter().map(|(k, _)| k).collect()
    }

    /// The keys usually picked around this time of day.
    pub fn habits(&self, now: u64) -> HashSet<&str> {
        self.uses.habits(day_hour(now).1)
    }

    pub fn was_asked(&self, text: &str) -> bool {
        self.uses.asked.iter().any(|q| q == text.trim())
    }

    /// Notes a question to Ask AI.
    pub fn asked(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() || text.contains(['\t', '\n']) || self.was_asked(text) {
            return;
        }
        self.uses.asked.push(text.to_string());
        let over = self.uses.asked.len().saturating_sub(ASKED_KEPT);
        self.uses.asked.drain(..over);
        self.save_uses();
    }

    /// The app whose last window closed last.
    pub fn last_closed(&self) -> Option<&str> {
        self.uses.closed.as_deref()
    }

    pub fn closed(&mut self, app_id: &str) {
        if self.last_closed() != Some(app_id) && !app_id.contains(['\t', '\n']) {
            self.uses.closed = Some(app_id.to_string());
            self.save_uses();
        }
    }

    /// Moves what was picked under an earlier key to the key that has taken its place.
    pub fn rename(&mut self, keys: &[(String, String)]) {
        let mut changed = false;
        for (before, now) in keys {
            if let Some((count, last)) = self.picks.remove(before) {
                let e = self.picks.entry(now.clone()).or_insert((0, 0));
                e.0 = e.0.saturating_add(count);
                e.1 = e.1.max(last);
                changed = true;
            }
            for used in self.uses.used.iter_mut().filter(|u| u.0 == *before) {
                used.0.clone_from(now);
                changed = true;
            }
        }
        if changed {
            self.save();
            self.save_uses();
        }
    }

    /// Forgets every pick.
    pub fn forget(&mut self) {
        self.picks.clear();
        self.uses = Uses::default();
        self.save();
        self.save_uses();
    }

    fn save_uses(&self) {
        if let Some(path) = &self.path {
            crate::store::save(path.with_file_name("uses.tsv"), self.uses.text());
        }
    }

    pub fn boost(&self, key: &str, now: u64) -> u32 {
        if !self.picks.contains_key(key) {
            return 0;
        }
        let weight = self.weight(key, now);
        // Diminishing returns: the tenth pick adds less than the first.
        (MAX_BOOST * (1.0 - 1.0 / (1.0 + weight / 3.0))) as u32
    }

    /// How many times `key` was picked.
    pub fn picks(&self, key: &str) -> u32 {
        self.picks.get(key).map_or(0, |&(count, _)| count)
    }

    pub fn record(&mut self, key: &str, now: u64) {
        let e = self.picks.entry(key.to_string()).or_insert((0, now));
        e.0 = e.0.saturating_add(1);
        e.1 = now;
        self.save();
        if !key.contains(['\t', '\n']) {
            let (day, hour) = day_hour(now);
            self.uses.used.push((key.to_string(), day, hour));
            let over = self.uses.used.len().saturating_sub(USES_KEPT);
            self.uses.used.drain(..over);
            self.save_uses();
        }
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let mut out = String::new();
        for (k, (c, t)) in &self.picks {
            if !k.contains(['\t', '\n']) {
                out.push_str(&format!("{k}\t{c}\t{t}\n"));
            }
        }
        crate::store::save(path.clone(), out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: u64 = 86_400;
    const NOW: u64 = 1_797_566_400;

    #[test]
    fn never_picked_adds_nothing() {
        assert_eq!(Frecency::default().boost("app:x", NOW), 0);
    }

    #[test]
    fn more_picks_boost_more_but_never_past_the_cap() {
        let mut f = Frecency::default();
        f.record("a", NOW);
        let once = f.boost("a", NOW);
        for _ in 0..200 {
            f.record("a", NOW);
        }
        let many = f.boost("a", NOW);
        assert!(once > 0 && many > once, "once {once}, many {many}");
        assert!(many < 600, "many {many}");
    }

    #[test]
    fn picks_count_every_record() {
        let mut f = Frecency::default();
        assert_eq!(f.picks("a"), 0);
        f.record("a", NOW);
        f.record("a", NOW + 1);
        f.record("b", NOW);
        assert_eq!(f.picks("a"), 2);
        assert_eq!(f.picks("b"), 1);
    }

    #[test]
    fn an_old_pick_counts_less_than_a_recent_one() {
        let mut f = Frecency::default();
        f.record("old", NOW - 60 * DAY);
        f.record("new", NOW - DAY);
        assert!(f.boost("new", NOW) > f.boost("old", NOW));
    }

    #[test]
    fn a_habit_is_a_pick_around_this_hour_on_three_days() {
        let uses = Uses::parse(
            "used\ta\t1\t9\nused\ta\t2\t10\nused\ta\t3\t8\n\
             used\tb\t1\t9\nused\tb\t1\t9\nused\tb\t2\t9\n\
             used\tc\t1\t23\nused\tc\t2\t0\nused\tc\t3\t1\n",
        );
        assert_eq!(uses.habits(9), HashSet::from(["a"]));
        assert_eq!(uses.habits(0), HashSet::from(["c"]));
        assert!(uses.habits(15).is_empty());
    }

    #[test]
    fn what_was_asked_and_closed_survives_a_reload_and_can_be_forgotten() {
        let path =
            std::env::temp_dir().join(format!("sextant-uses-{}/picks.tsv", std::process::id()));
        let mut f = Frecency::load(path.clone());
        f.record("app:a", NOW);
        f.asked("why is the sky blue");
        f.closed("a");
        crate::store::flush();
        let mut again = Frecency::load(path.clone());
        assert!(again.was_asked("why is the sky blue"));
        assert_eq!(again.last_closed(), Some("a"));
        again.forget();
        crate::store::flush();
        let empty = Frecency::load(path.clone());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        assert_eq!((empty.picks("app:a"), empty.last_closed()), (0, None));
        assert!(!empty.was_asked("why is the sky blue"));
    }

    #[test]
    fn picks_under_an_earlier_key_count_for_the_new_one_after_a_reload() {
        let path =
            std::env::temp_dir().join(format!("sextant-rename-{}/picks.tsv", std::process::id()));
        let mut f = Frecency::load(path.clone());
        for at in [NOW - 2 * DAY, NOW - DAY, NOW] {
            f.record("app:old", at);
        }
        f.record("app:new", NOW - 5 * DAY);
        f.record("app:other", NOW);
        f.rename(&[("app:old".into(), "app:new".into())]);
        crate::store::flush();
        let again = Frecency::load(path.clone());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        assert_eq!(
            (
                again.picks("app:new"),
                again.picks("app:old"),
                again.picks("app:other")
            ),
            (4, 0, 1)
        );
        // The latest of the two last picks.
        assert_eq!(again.keys(), ["app:new", "app:other"]);
        assert_eq!(again.habits(NOW), HashSet::from(["app:new"]));
    }

    #[test]
    fn picks_survive_a_reload() {
        let path =
            std::env::temp_dir().join(format!("sextant-frecency-{}/picks.tsv", std::process::id()));
        let mut f = Frecency::load(path.clone());
        f.record("app:firefox", NOW);
        f.record("app:firefox", NOW);
        crate::store::flush();
        let again = Frecency::load(path.clone());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        assert_eq!(again.boost("app:firefox", NOW), f.boost("app:firefox", NOW));
        assert!(again.boost("app:firefox", NOW) > 0);
    }
}
