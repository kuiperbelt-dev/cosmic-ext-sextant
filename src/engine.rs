//! Runs a query through every provider and ranks the merged results.

use crate::frecency::Frecency;
use crate::fuzzy::{is_typo, typo_class};
use crate::providers::{Item, Kind, Outcome, Preview, Provider, ProviderId};

/// Spotlight's browse modes, Ctrl-1 to Ctrl-4 here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    All,
    Apps,
    Files,
    Actions,
    Clipboard,
}

impl Mode {
    pub const BROWSE: [Mode; 4] = [Mode::Apps, Mode::Files, Mode::Actions, Mode::Clipboard];

    pub fn label(self) -> &'static str {
        match self {
            Mode::All => "All",
            Mode::Apps => "Apps",
            Mode::Files => "Files",
            Mode::Actions => "Actions",
            Mode::Clipboard => "Clipboard",
        }
    }

    /// The providers a mode searches; None means all of them.
    fn providers(self) -> Option<&'static [ProviderId]> {
        match self {
            Mode::All => None,
            Mode::Apps => Some(&[ProviderId::Apps, ProviderId::Windows]),
            Mode::Actions => Some(&[ProviderId::Actions]),
            Mode::Files => Some(&[ProviderId::Files]),
            Mode::Clipboard => Some(&[ProviderId::Clipboard]),
        }
    }
}

/// The providers a query searches, and the query without its `kind:` filter.
pub fn scope(query: &str, mode: Mode) -> (Option<&'static [ProviderId]>, &str) {
    if crate::providers::commands::parse(query).is_some() {
        return (Some(&[ProviderId::Commands]), query);
    }
    match parse_kind(query) {
        Some((kinds, rest)) => (Some(kinds), rest),
        None => (mode.providers(), query),
    }
}

/// Whether a query in `mode` searches `provider`.
pub fn searches(query: &str, mode: Mode, provider: ProviderId) -> bool {
    scope(query, mode)
        .0
        .is_none_or(|ids| ids.contains(&provider))
}

/// A `kind:` filter at the start of a query ("kind:app fire", also "/app fire"):
/// the providers it keeps and the rest of the query. None when the query has no
/// filter or names a kind Sextant doesn't know.
pub fn parse_kind(query: &str) -> Option<(&'static [ProviderId], &str)> {
    let q = query.trim_start();
    let body = q.strip_prefix("kind:").or_else(|| q.strip_prefix('/'))?;
    let (word, rest) = body.split_once(' ').unwrap_or((body, ""));
    let kinds: &[ProviderId] = match word.to_ascii_lowercase().as_str() {
        "app" | "apps" | "application" | "applications" => &[ProviderId::Apps],
        "window" | "windows" => &[ProviderId::Windows],
        "action" | "actions" => &[ProviderId::Actions],
        "settings" | "setting" | "system settings" => &[ProviderId::Actions],
        "web" => &[ProviderId::Web],
        "path" | "paths" | "url" => &[ProviderId::Paths],
        "ai" | "ask" => &[ProviderId::Ai],
        "clipboard" | "clip" | "copied" => &[ProviderId::Clipboard],
        "contact" | "contacts" | "people" | "person" => &[ProviderId::Contacts],
        "calendar" | "event" | "events" | "meeting" => &[ProviderId::Calendar],
        "file" | "files" | "folder" | "folders" | "document" | "documents" => &[ProviderId::Files],
        _ => return None,
    };
    Some((kinds, rest))
}

/// Rows kept for the list; nobody scrolls past this in a launcher.
const MAX_RESULTS: usize = 50;

pub struct Engine {
    providers: Vec<Box<dyn Provider + Send>>,
    frecency: Frecency,
    /// Providers the user switched off; they are skipped, not unloaded.
    disabled: Vec<ProviderId>,
}

impl Engine {
    pub fn new(providers: Vec<Box<dyn Provider + Send>>, frecency: Frecency) -> Engine {
        Engine {
            providers,
            frecency,
            disabled: Vec::new(),
        }
    }

    pub fn set_disabled(&mut self, disabled: Vec<ProviderId>) {
        self.disabled = disabled;
    }

    pub fn enabled(&self, provider: ProviderId) -> bool {
        !self.disabled.contains(&provider)
    }

    /// Adds a provider, replacing one already added with the same id.
    pub fn add(&mut self, provider: Box<dyn Provider + Send>) {
        let id = provider.id();
        self.frecency.rename(&provider.renamed_keys());
        self.providers.retain(|p| p.id() != id);
        self.providers.push(provider);
    }

    /// One provider's rows for a query, when it searches that provider.
    pub fn query_one(&mut self, id: ProviderId, query: &str) -> Vec<Item> {
        if self.disabled.contains(&id) || !searches(query, Mode::All, id) {
            return Vec::new();
        }
        self.providers
            .iter_mut()
            .filter(|p| p.id() == id)
            .flat_map(|p| p.query(query))
            .collect()
    }

    /// Ranked results: a quick answer first when the query is one, then
    /// everything else by match score plus frecency, and the web search last.
    pub fn search(&mut self, query: &str, mode: Mode, now: u64) -> Vec<Item> {
        let (only, query) = scope(query, mode);
        // Nothing typed lists a mode's contents (the clipboard history in
        // Ctrl-4), never everything at once.
        if query.trim().is_empty() && only.is_none() {
            return Vec::new();
        }
        let mut items: Vec<Item> = self
            .providers
            .iter_mut()
            .filter(|p| !self.disabled.contains(&p.id()))
            .filter(|p| only.is_none_or(|ids| ids.contains(&p.id())))
            .flat_map(|p| p.query(query))
            .collect();
        self.boost(&mut items, now);
        self.rank(items, now)
    }

    /// Adds rows that arrived from a slow provider, replacing that provider's earlier ones; an empty
    /// batch removes them.
    pub fn merge_from(
        &self,
        results: &mut Vec<Item>,
        from: ProviderId,
        mut more: Vec<Item>,
        now: u64,
    ) {
        // The rows already listed carry their boost.
        self.boost(&mut more, now);
        let mut items: Vec<Item> = std::mem::take(results)
            .into_iter()
            .filter(|i| i.provider != from)
            .collect();
        items.extend(more);
        *results = self.rank(items, now);
    }

    /// Adds each new row's frecency to its score, once.
    fn boost(&self, items: &mut [Item], now: u64) {
        // A typo match keeps its own score: a boost would lift it among the
        // strict ones. Its picks only order it within its class.
        for item in items {
            if !by_typo(item) {
                item.score = item
                    .score
                    .saturating_add(self.frecency.boost(&item.key, now));
            }
        }
    }

    fn rank(&self, mut items: Vec<Item>, now: u64) -> Vec<Item> {
        let typo_order =
            |i: &Item| by_typo(i).then(|| (typo_class(i.score), self.frecency.boost(&i.key, now)));
        // A pasted path or address first, then answers, then apps and other
        // instant rows, people and events, files (which arrive later),
        // running programs to stop, clipboard entries, and the AI and web rows; by
        // score within each.
        // Typo matches of every kind sit together above the AI and web rows,
        // so what Enter opens is a guess only when nothing matches as typed.
        let tier = |i: &Item| {
            let kind = match i.kind {
                Kind::Path => -1,
                Kind::Answer => 0,
                Kind::Contact | Kind::Event => 2,
                Kind::File => 3,
                Kind::Quit | Kind::ForceQuit => 4,
                Kind::Clip => 5,
                Kind::Ask => 7,
                Kind::Web => 8,
                _ => 1,
            };
            if by_typo(i) { (6, kind) } else { (kind, 0) }
        };
        items.sort_by(|a, b| {
            tier(a)
                .cmp(&tier(b))
                .then_with(|| match (typo_order(a), typo_order(b)) {
                    (Some(a), Some(b)) => b.cmp(&a),
                    _ => std::cmp::Ordering::Equal,
                })
                .then(b.score.cmp(&a.score))
                .then(a.title.cmp(&b.title))
        });
        items.truncate(MAX_RESULTS);
        items
    }

    /// What has been picked, asked and closed.
    pub fn memory(&mut self) -> &mut Frecency {
        &mut self.frecency
    }

    fn switched_on(&self) -> impl Iterator<Item = &Box<dyn Provider + Send>> {
        self.providers
            .iter()
            .filter(|p| !self.disabled.contains(&p.id()))
    }

    /// The row of a remembered app or action.
    pub fn row(&self, key: &str) -> Option<Item> {
        self.switched_on().find_map(|p| p.row(key))
    }

    pub fn window_ids(&self, key: &str) -> Vec<String> {
        self.switched_on().flat_map(|p| p.window_ids(key)).collect()
    }

    pub fn key_of_window(&self, app_id: &str) -> Option<String> {
        self.switched_on().find_map(|p| p.key_of_window(app_id))
    }

    /// What Enter does with `item`; records the pick for ranking.
    pub fn activate(&mut self, item: &Item, now: u64) -> Outcome {
        let outcome = self
            .providers
            .iter()
            .find(|p| p.id() == item.provider)
            .map_or(Outcome::Nothing, |p| p.activate(item));
        // Only things worth ranking higher next time: not answers, clipboard
        // entries, rows whose key is the typed query (web, Ask AI), or
        // windows, whose ids are never reused.
        let remembered = !matches!(
            item.kind,
            Kind::Answer
                | Kind::Clip
                | Kind::Web
                | Kind::Ask
                | Kind::Window
                | Kind::Command
                | Kind::Quit
                | Kind::ForceQuit
                | Kind::Example
                | Kind::Search
        );
        if outcome != Outcome::Nothing && remembered {
            self.frecency.record(&item.key, now);
        }
        outcome
    }

    /// The apps to open a file with, best first; see [`Provider::open_with_rows`].
    /// Switching app results off doesn't empty it.
    pub fn open_with_rows(
        &mut self,
        query: &str,
        openers: &crate::open_with::Openers,
    ) -> Vec<Item> {
        let mut rows: Vec<Item> = self
            .providers
            .iter_mut()
            .flat_map(|p| p.open_with_rows(query, openers))
            .collect();
        rows.truncate(MAX_RESULTS);
        rows
    }

    /// Opens `file` with the app `item`; records the file as picked.
    pub fn open_with(&mut self, item: &Item, file: &Item, now: u64) -> Outcome {
        let outcome = self
            .providers
            .iter()
            .find(|p| p.id() == item.provider)
            .map_or(Outcome::Nothing, |p| p.open_with(item, &file.key));
        if outcome != Outcome::Nothing {
            self.frecency.record(&file.key, now);
        }
        outcome
    }

    /// The pane's content for `item`: its provider's preview, plus how often
    /// it was opened when that is worth saying.
    pub fn preview(&self, item: &Item) -> Preview {
        let mut preview = self
            .providers
            .iter()
            .find(|p| p.id() == item.provider)
            .map(|p| p.preview(item))
            .unwrap_or_default();
        if let Some(fact) = opened_fact(item.kind, self.frecency.picks(&item.key)) {
            preview.facts.push(fact);
        }
        preview
    }

    /// What Ctrl-Enter does with `item`, if its provider gives it a second action.
    pub fn secondary(&self, item: &Item) -> Option<Outcome> {
        self.providers
            .iter()
            .find(|p| p.id() == item.provider)
            .and_then(|p| p.secondary(item))
    }
}

/// Whether `item` is listed for a name matched by typo. The scores of the other
/// kinds don't come from matching a name.
fn by_typo(item: &Item) -> bool {
    is_typo(item.score)
        && !matches!(
            item.kind,
            Kind::Path
                | Kind::Answer
                | Kind::Clip
                | Kind::Ask
                | Kind::Web
                | Kind::Command
                | Kind::Quit
                | Kind::ForceQuit
        )
}

/// "Opened 3 times" for apps and files picked before; nothing for other kinds
/// or for a row never picked.
pub fn opened_fact(kind: Kind, picks: u32) -> Option<(String, String)> {
    if picks == 0 || !matches!(kind, Kind::App | Kind::File | Kind::Path) {
        return None;
    }
    let times = if picks == 1 {
        "once".to_string()
    } else {
        format!("{picks} times")
    };
    Some(("Opened".to_string(), times))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ProviderId;

    /// A provider returning fixed items whose title contains the query.
    struct Fixed(ProviderId, Vec<(&'static str, u32, Kind)>);
    impl Provider for Fixed {
        fn id(&self) -> ProviderId {
            self.0
        }
        fn query(&mut self, q: &str) -> Vec<Item> {
            self.1
                .iter()
                .filter(|(t, _, _)| t.to_lowercase().contains(&q.to_lowercase()))
                .map(|&(t, score, kind)| Item {
                    provider: self.0,
                    key: format!("k:{t}"),
                    title: t.to_string(),
                    subtitle: None,
                    icon: None,
                    score,
                    kind,
                    date: None,
                })
                .collect()
        }
        fn activate(&self, item: &Item) -> Outcome {
            Outcome::Copy(item.title.clone())
        }
        fn open_with(&self, item: &Item, path: &str) -> Outcome {
            Outcome::Copy(format!("{} {path}", item.title))
        }
    }

    const NOW: u64 = 1_797_566_400;

    fn titles(e: &mut Engine, q: &str) -> Vec<String> {
        e.search(q, Mode::All, NOW)
            .into_iter()
            .map(|i| i.title)
            .collect()
    }

    #[test]
    fn a_disabled_provider_is_skipped_everywhere_and_comes_back_when_enabled() {
        let mut e = Engine::new(
            vec![
                Box::new(Fixed(ProviderId::Apps, vec![("Fire app", 100, Kind::App)])),
                Box::new(Fixed(
                    ProviderId::Files,
                    vec![("Fire file", 100, Kind::File)],
                )),
            ],
            Frecency::default(),
        );
        assert_eq!(titles(&mut e, "fire").len(), 2);
        e.set_disabled(vec![ProviderId::Files]);
        assert!(!e.enabled(ProviderId::Files) && e.enabled(ProviderId::Apps));
        assert_eq!(titles(&mut e, "fire"), vec!["Fire app"]);
        // Also when a mode or a kind: filter names the disabled provider.
        assert!(e.search("fire", Mode::Files, NOW).is_empty());
        assert!(e.search("kind:file fire", Mode::All, NOW).is_empty());
        e.set_disabled(Vec::new());
        assert_eq!(titles(&mut e, "fire").len(), 2);
    }

    #[test]
    fn picking_an_item_lifts_it_over_an_equal_match() {
        let mut e = Engine::new(
            vec![Box::new(Fixed(
                ProviderId::Apps,
                vec![("Fire A", 100, Kind::App), ("Fire B", 100, Kind::App)],
            ))],
            Frecency::default(),
        );
        assert_eq!(titles(&mut e, "fire"), vec!["Fire A", "Fire B"]);
        let b = e
            .search("fire", Mode::All, NOW)
            .into_iter()
            .find(|i| i.title == "Fire B")
            .unwrap();
        assert_eq!(e.activate(&b, NOW), Outcome::Copy("Fire B".into()));
        assert_eq!(titles(&mut e, "fire"), vec!["Fire B", "Fire A"]);
    }

    #[test]
    fn frecency_does_not_lift_a_fuzzy_match_over_a_prefix_match() {
        // Apps score a name-prefix match about 1000 above a fuzzy one.
        let mut e = Engine::new(
            vec![Box::new(Fixed(
                ProviderId::Apps,
                vec![("Firefox", 1200, Kind::App), ("Fire-ish", 150, Kind::App)],
            ))],
            Frecency::default(),
        );
        let fuzzy = e
            .search("fire", Mode::All, NOW)
            .into_iter()
            .find(|i| i.title == "Fire-ish")
            .unwrap();
        for _ in 0..100 {
            e.activate(&fuzzy, NOW);
        }
        assert_eq!(titles(&mut e, "fire")[0], "Firefox");
    }

    #[test]
    fn rows_keep_their_order_when_late_ones_join_them() {
        let mut e = Engine::new(
            vec![Box::new(Fixed(
                ProviderId::Apps,
                vec![("Firefox", 1200, Kind::App), ("Fire-ish", 150, Kind::App)],
            ))],
            Frecency::default(),
        );
        let fuzzy = e.search("fire", Mode::All, NOW).remove(1);
        for _ in 0..100 {
            e.activate(&fuzzy, NOW);
        }
        let mut results = e.search("fire", Mode::All, NOW);
        for _ in 0..2 {
            e.merge_from(&mut results, ProviderId::Files, Vec::new(), NOW);
        }
        assert_eq!(results[0].title, "Firefox");
    }

    /// Typo matches under a strict one, with `picked` picked many times.
    fn order_after_picking(picked: &str) -> Vec<String> {
        let mut e = Engine::new(
            vec![Box::new(Fixed(
                ProviderId::Apps,
                vec![
                    ("fire strict", 41, Kind::App),
                    ("fire whole", 40, Kind::App),
                    ("fire whole too", 40, Kind::App),
                    ("fire start", 20, Kind::App),
                ],
            ))],
            Frecency::default(),
        );
        let mut results = e.search("fire", Mode::All, NOW);
        let item = results.iter().find(|i| i.title == picked).unwrap().clone();
        for _ in 0..100 {
            e.activate(&item, NOW);
        }
        // Ranking again, as a slow provider's rows arriving does.
        e.merge_from(&mut results, ProviderId::Files, Vec::new(), NOW);
        let again = titles(&mut e, "fire");
        let merged: Vec<String> = results.into_iter().map(|i| i.title).collect();
        assert_eq!(merged, again);
        again
    }

    #[test]
    fn typo_matches_of_any_kind_come_after_every_strict_match_and_before_the_web() {
        let mut e = Engine::new(
            vec![Box::new(Fixed(
                ProviderId::Apps,
                vec![
                    ("fire web", 0, Kind::Web),
                    ("fire file typo", 40, Kind::File),
                    ("fire app start", 20, Kind::App),
                    ("fire app typo", 40, Kind::App),
                    ("fire clip", 9999, Kind::Clip),
                    ("fire file", 500, Kind::File),
                    ("fire event", 41, Kind::Event),
                    ("fire answer", 0, Kind::Answer),
                ],
            ))],
            Frecency::default(),
        );
        let app = e
            .search("fire", Mode::All, NOW)
            .into_iter()
            .find(|i| i.title == "fire app typo")
            .unwrap();
        e.activate(&app, NOW);
        assert_eq!(
            titles(&mut e, "fire"),
            [
                "fire answer",
                "fire event",
                "fire file",
                "fire clip",
                "fire app typo",
                "fire app start",
                "fire file typo",
                "fire web"
            ]
        );
    }

    fn engine() -> Engine {
        Engine::new(
            vec![
                Box::new(Fixed(ProviderId::Apps, vec![("Files", 900, Kind::App)])),
                Box::new(Fixed(
                    ProviderId::Actions,
                    vec![("Files Settings", 950, Kind::Action)],
                )),
                Box::new(Fixed(ProviderId::Web, vec![("Files", 0, Kind::Web)])),
            ],
            Frecency::default(),
        )
    }

    #[test]
    fn a_mode_keeps_only_its_providers() {
        let mut e = engine();
        let kinds = |e: &mut Engine, m| {
            e.search("files", m, NOW)
                .into_iter()
                .map(|i| i.kind)
                .collect::<Vec<_>>()
        };
        assert_eq!(kinds(&mut e, Mode::Apps), vec![Kind::App]);
        assert_eq!(kinds(&mut e, Mode::Actions), vec![Kind::Action]);
        assert!(kinds(&mut e, Mode::Clipboard).is_empty());
    }

    #[test]
    fn typed_queries_and_clipboard_ids_are_never_remembered() {
        let mut e = engine();
        for kind in [Kind::Web, Kind::Clip, Kind::Ask, Kind::Answer, Kind::Window] {
            let item = Item {
                provider: ProviderId::Web,
                key: format!("secret query {kind:?}"),
                title: String::new(),
                subtitle: None,
                icon: None,
                score: 0,
                kind,
                date: None,
            };
            e.activate(&item, NOW);
            assert_eq!(e.frecency.boost(&item.key, NOW), 0, "{kind:?}");
        }
        let app = e
            .search("files", Mode::All, NOW)
            .into_iter()
            .find(|i| i.kind == Kind::App)
            .unwrap();
        e.activate(&app, NOW);
        assert!(e.frecency.boost(&app.key, NOW) > 0);
    }

    #[test]
    fn a_program_to_stop_ranks_below_apps_and_files_and_above_the_clipboard() {
        let fixed = |id, title, score, kind| -> Box<dyn Provider + Send> {
            Box::new(Fixed(id, vec![(title, score, kind)]))
        };
        let mut e = Engine::new(
            vec![
                fixed(ProviderId::Web, "kill x web", 0, Kind::Web),
                fixed(ProviderId::Clipboard, "kill x clip", 9000, Kind::Clip),
                fixed(
                    ProviderId::Programs,
                    "kill x running",
                    9000,
                    Kind::ForceQuit,
                ),
                fixed(ProviderId::Files, "kill x file", 100, Kind::File),
                fixed(ProviderId::Apps, "kill x app", 100, Kind::App),
            ],
            Frecency::default(),
        );
        assert_eq!(
            titles(&mut e, "kill x"),
            [
                "kill x app",
                "kill x file",
                "kill x running",
                "kill x clip",
                "kill x web"
            ]
        );
        // A score as low as a typo match's does not move a program row among the guesses.
        assert_eq!(e.query_one(ProviderId::Programs, "kill x").len(), 1);
        let row = e.search("kill x", Mode::All, NOW).remove(2);
        e.activate(&row, NOW);
        assert_eq!(e.frecency.picks(&row.key), 0);
    }
}
