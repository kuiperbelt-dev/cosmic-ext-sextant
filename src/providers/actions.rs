//! Built-in actions (lock, sleep, log out, dark mode…) and COSMIC Settings pages.

use std::path::Path;

use cosmic::widget::icon;
use i18n_embed::fluent::FluentLanguageLoader;

use super::{Item, Kind, Outcome, Provider, ProviderId};
use crate::fl::{ENGLISH, LANGUAGE_LOADER};
use crate::fuzzy::Fuzzy;

/// A message of the tables below, looked up in the loader it is given.
type Words = fn(&FluentLanguageLoader) -> String;

macro_rules! w {
    ($id:literal) => {
        |loader| i18n_embed_fl::fl!(loader, $id)
    };
}

/// A row's name, looked up once.
struct Name {
    shown: String,
    /// The English name, when it differs from the shown one: typing it still finds the row.
    english: Option<String>,
}

impl Name {
    fn of(words: Words) -> Name {
        let shown = words(&LANGUAGE_LOADER);
        let english = Some(words(&ENGLISH)).filter(|e| *e != shown);
        Name { shown, english }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Run {
    /// A program and its arguments.
    Command(&'static [&'static str]),
    /// Flips a boolean in a cosmic-config store: (config id, version, key).
    Toggle(&'static str, u64, &'static str),
    /// Points the Super key at Sextant (true) or back (false).
    SuperKey(bool),
    /// Empties Sextant's clipboard history, keeping pinned entries.
    ClearClipboard,
    /// Opens Sextant's own settings window.
    OwnSettings,
    /// Lists the clipboard history.
    ShowClipboard,
    /// Asks before the trash is emptied.
    EmptyTrash,
}

#[derive(Debug, Clone, Copy)]
struct Action {
    id: &'static str,
    title: Words,
    subtitle: Words,
    keywords: &'static [&'static str],
    icon: &'static str,
    run: Run,
}

const SYSTEM: &[Action] = &[
    Action {
        id: "sextant-settings",
        title: w!("action-settings"),
        subtitle: w!("action-settings-note"),
        keywords: &["settings", "preferences", "sextant", "options", "configure"],
        icon: "preferences-system",
        run: Run::OwnSettings,
    },
    Action {
        id: "clipboard-history",
        title: w!("action-clipboard-history"),
        subtitle: w!("action-clipboard-history-note"),
        keywords: &["clipboard", "history", "copied", "paste"],
        icon: "edit-paste",
        run: Run::ShowClipboard,
    },
    Action {
        id: "clear-clipboard",
        title: w!("action-clear-clipboard"),
        subtitle: w!("action-clear-clipboard-note"),
        keywords: &["clipboard", "clear", "history", "forget"],
        icon: "edit-clear-all",
        run: Run::ClearClipboard,
    },
    Action {
        id: "super-take",
        title: w!("action-super-take"),
        subtitle: w!("action-super-take-note"),
        keywords: &["super", "launcher", "hotkey", "shortcut", "spotlight"],
        icon: "input-keyboard",
        run: Run::SuperKey(true),
    },
    Action {
        id: "super-give-back",
        title: w!("action-super-give-back"),
        subtitle: w!("action-super-give-back-note"),
        keywords: &["super", "launcher", "hotkey", "shortcut", "cosmic launcher"],
        icon: "input-keyboard",
        run: Run::SuperKey(false),
    },
    Action {
        id: "lock",
        title: w!("action-lock"),
        subtitle: w!("action-system-note"),
        keywords: &["lock", "away"],
        icon: "system-lock-screen",
        run: Run::Command(&["loginctl", "lock-session"]),
    },
    Action {
        id: "suspend",
        title: w!("action-suspend"),
        subtitle: w!("action-system-note"),
        keywords: &["suspend", "sleep"],
        icon: "system-suspend",
        run: Run::Command(&["systemctl", "suspend"]),
    },
    Action {
        id: "log-out",
        title: w!("action-log-out"),
        subtitle: w!("action-system-asks-note"),
        keywords: &["logout", "sign out", "log off"],
        icon: "system-log-out",
        run: Run::Command(&["cosmic-osd", "log-out"]),
    },
    Action {
        id: "restart",
        title: w!("action-restart"),
        subtitle: w!("action-system-asks-note"),
        keywords: &["reboot", "restart"],
        icon: "system-reboot",
        run: Run::Command(&["cosmic-osd", "restart"]),
    },
    Action {
        id: "shutdown",
        title: w!("action-shut-down"),
        subtitle: w!("action-system-asks-note"),
        keywords: &["power off", "shutdown", "turn off"],
        icon: "system-shutdown",
        run: Run::Command(&["cosmic-osd", "shutdown"]),
    },
    Action {
        id: "enter-bios",
        title: w!("action-firmware-setup"),
        subtitle: w!("action-system-asks-note"),
        keywords: &["bios", "uefi", "firmware"],
        icon: "system-reboot",
        run: Run::Command(&["cosmic-osd", "enter-bios"]),
    },
    Action {
        id: "dark-mode",
        title: w!("action-dark-mode"),
        subtitle: w!("action-dark-mode-note"),
        keywords: &["dark", "light", "theme", "night"],
        icon: "weather-clear-night",
        run: Run::Toggle("com.system76.CosmicTheme.Mode", 1, "is_dark"),
    },
    Action {
        id: "dnd",
        title: w!("action-do-not-disturb"),
        subtitle: w!("action-do-not-disturb-note"),
        keywords: &["dnd", "do not disturb", "quiet", "notifications", "focus"],
        icon: "notification-disabled-symbolic",
        run: Run::Toggle("com.system76.CosmicNotifications", 1, "do_not_disturb"),
    },
    Action {
        id: "screenshot",
        title: w!("action-screenshot"),
        subtitle: w!("action-system-note"),
        keywords: &["screenshot", "screen capture", "snip", "print screen"],
        icon: "applets-screenshooter",
        run: Run::Command(&["cosmic-screenshot"]),
    },
    Action {
        id: "open-trash",
        title: w!("action-open-trash"),
        subtitle: w!("action-open-trash-note"),
        keywords: &["trash", "bin", "recycle bin", "deleted files"],
        icon: "user-trash",
        run: Run::Command(&["cosmic-files", "--trash"]),
    },
    Action {
        id: "empty-trash",
        title: w!("action-empty-trash"),
        subtitle: w!("action-empty-trash-note"),
        keywords: &["trash", "bin", "recycle"],
        icon: "user-trash-full",
        run: Run::EmptyTrash,
    },
];

/// Whether the row waits to be chosen: what it throws away cannot be brought back.
pub fn cautious(item: &Item) -> bool {
    matches!(
        item.key.as_str(),
        "action:empty-trash" | "action:clear-clipboard" | crate::confirm::DELETE_KEY
    )
}

/// COSMIC Settings pages: (`cosmic-settings` command, title, extra keywords).
const SETTINGS_PAGES: &[(&str, Words, &[&str])] = &[
    (
        "accessibility",
        w!("page-accessibility"),
        &["a11y", "screen reader", "contrast"],
    ),
    (
        "about",
        w!("page-about"),
        &["version", "hardware", "system info"],
    ),
    (
        "appearance",
        w!("page-appearance"),
        &["theme", "dark", "accent", "font", "icons"],
    ),
    ("applications", w!("page-applications"), &[]),
    ("bluetooth", w!("page-bluetooth"), &["pair", "headphones"]),
    ("date-time", w!("page-date-time"), &["clock", "timezone"]),
    (
        "default-apps",
        w!("page-default-apps"),
        &["browser", "open with"],
    ),
    ("desktop", w!("page-desktop"), &[]),
    (
        "displays",
        w!("page-displays"),
        &["monitor", "resolution", "scale", "night light"],
    ),
    ("dock", w!("page-dock"), &[]),
    ("input", w!("page-input"), &[]),
    (
        "keyboard",
        w!("page-keyboard"),
        &["shortcuts", "layout", "keybindings"],
    ),
    ("mouse", w!("page-mouse"), &["pointer", "cursor speed"]),
    ("network", w!("page-network"), &["internet", "proxy"]),
    ("os-updates", w!("page-os-updates"), &["upgrade", "updates"]),
    ("panel", w!("page-panel"), &["top bar", "applets"]),
    ("power", w!("page-power"), &["battery", "power profile"]),
    (
        "region-language",
        w!("page-region-language"),
        &["locale", "language", "formats"],
    ),
    (
        "sound",
        w!("page-sound"),
        &["audio", "volume", "speaker", "microphone"],
    ),
    (
        "startup-apps",
        w!("page-startup-apps"),
        &["autostart", "login items"],
    ),
    ("system", w!("page-system"), &[]),
    ("touchpad", w!("page-touchpad"), &["trackpad", "gestures"]),
    ("users", w!("page-users"), &["accounts", "password"]),
    ("vpn", w!("page-vpn"), &["wireguard"]),
    ("wallpaper", w!("page-wallpaper"), &["background"]),
    (
        "window-management",
        w!("page-window-management"),
        &["tiling", "focus"],
    ),
    ("wired", w!("page-wired"), &["ethernet"]),
    ("wireless", w!("page-wireless"), &["wifi", "wireless"]),
    ("workspaces", w!("page-workspaces"), &[]),
];

pub struct Actions {
    /// Where the Super key's shortcut file lives.
    config_home: std::path::PathBuf,
    fuzzy: Fuzzy,
    /// The names and second lines of [`SYSTEM`], in its order.
    system: Vec<(Name, String)>,
    /// The names of [`SETTINGS_PAGES`], in its order.
    pages: Vec<Name>,
    action_icons: Vec<icon::Handle>,
    settings_icon: icon::Handle,
}

impl Actions {
    pub fn new() -> Actions {
        Actions {
            config_home: crate::superkey::config_home(),
            fuzzy: Fuzzy::default(),
            system: SYSTEM
                .iter()
                .map(|a| (Name::of(a.title), (a.subtitle)(&LANGUAGE_LOADER)))
                .collect(),
            pages: SETTINGS_PAGES.iter().map(|p| Name::of(p.1)).collect(),
            action_icons: SYSTEM
                .iter()
                .map(|a| icon::from_name(a.icon).size(32).handle())
                .collect(),
            settings_icon: icon::from_name("com.system76.CosmicSettings")
                .size(32)
                .handle(),
        }
    }

    fn score(
        fuzzy: &mut Fuzzy,
        q: &crate::fuzzy::Prepared,
        name: &Name,
        keywords: &[&str],
    ) -> Option<u32> {
        let mut best = fuzzy.name_score(q, &name.shown);
        if let Some(english) = &name.english {
            best = best.max(fuzzy.name_score(q, english));
        }
        // Keywords are other names, matched as typed: a typo allowance on
        // them finds "launcher" for "lunch".
        for k in keywords
            .iter()
            .filter(|k| k.to_lowercase().contains(q.lower()))
        {
            best = best.max(fuzzy.score(q, k));
        }
        best
    }
}

impl Actions {
    fn system_item(&self, i: usize, score: u32) -> Item {
        let a = &SYSTEM[i];
        let (name, subtitle) = &self.system[i];
        Item {
            provider: ProviderId::Actions,
            key: format!("action:{}", a.id),
            title: name.shown.clone(),
            subtitle: Some(subtitle.clone()),
            icon: Some(self.action_icons[i].clone()),
            score,
            kind: Kind::Action,
            extra: Default::default(),
        }
    }

    fn page_item(&self, i: usize, score: u32) -> Item {
        let page = SETTINGS_PAGES[i].0;
        Item {
            provider: ProviderId::Actions,
            key: format!("settings:{page}"),
            title: fl!("page-row", page = self.pages[i].shown.as_str()),
            subtitle: Some(word!("page-row-note")),
            icon: Some(self.settings_icon.clone()),
            score,
            kind: Kind::Action,
            extra: Default::default(),
        }
    }
}

impl Provider for Actions {
    fn id(&self) -> ProviderId {
        ProviderId::Actions
    }

    fn query(&mut self, query: &str) -> Vec<Item> {
        let Some(q) = self.fuzzy.prepare(query) else {
            return Vec::new();
        };
        let mut items = Vec::new();
        let mut super_state = None;
        for (i, a) in SYSTEM.iter().enumerate() {
            if let Some(score) = Self::score(&mut self.fuzzy, &q, &self.system[i].0, a.keywords) {
                if let Run::SuperKey(take) = a.run {
                    let st = super_state
                        .get_or_insert_with(|| crate::superkey::state(&self.config_home));
                    let applies = match st {
                        crate::superkey::State::Ours => !take,
                        crate::superkey::State::Theirs => take,
                        crate::superkey::State::Unreadable => false,
                    };
                    if !applies {
                        continue;
                    }
                }
                items.push(self.system_item(i, score));
            }
        }
        for (i, &(_, _, keywords)) in SETTINGS_PAGES.iter().enumerate() {
            let mut words = keywords.to_vec();
            words.push("settings");
            if let Some(score) = Self::score(&mut self.fuzzy, &q, &self.pages[i], &words) {
                items.push(self.page_item(i, score));
            }
        }
        items
    }

    /// Not the Super key rows: they are offered, not suggested.
    fn row(&self, key: &str) -> Option<Item> {
        if let Some(page) = key.strip_prefix("settings:") {
            let i = SETTINGS_PAGES.iter().position(|p| p.0 == page)?;
            return Some(self.page_item(i, 0));
        }
        let id = key.strip_prefix("action:")?;
        let i = SYSTEM
            .iter()
            .position(|a| a.id == id && !matches!(a.run, Run::SuperKey(_)))?;
        Some(self.system_item(i, 0))
    }

    fn activate(&self, item: &Item) -> Outcome {
        if let Some(page) = item.key.strip_prefix("settings:") {
            return Outcome::Spawn(vec!["cosmic-settings".into(), page.into()]);
        }
        if let Some(text) = item.key.strip_prefix(SEARCH_KEY) {
            return Outcome::Fill(text.to_string());
        }
        if item.key == ASK_SETUP_KEY {
            return open_settings();
        }
        if let Some(text) = super::examples::filled(item) {
            return Outcome::Fill(text.to_string());
        }
        let id = item.key.strip_prefix("action:").unwrap_or_default();
        match SYSTEM.iter().find(|a| a.id == id).map(|a| a.run) {
            Some(Run::Command(argv)) => {
                Outcome::Spawn(argv.iter().map(|s| s.to_string()).collect())
            }
            Some(Run::Toggle(config, version, key)) => {
                toggle(config, version, key);
                Outcome::Done
            }
            Some(Run::OwnSettings) => open_settings(),
            Some(Run::ClearClipboard) => Outcome::ClearClipboard,
            Some(Run::ShowClipboard) => Outcome::ShowClipboard,
            Some(Run::EmptyTrash) => Outcome::EmptyTrash,
            Some(Run::SuperKey(take)) => Outcome::SuperKey(take),
            None => Outcome::Nothing,
        }
    }
}

/// Points Super at Sextant (`take`) or back at what it ran before.
pub fn set_super_key(take: bool, config_home: &Path, state_home: &Path) -> Result<(), String> {
    if take {
        crate::superkey::take(config_home, state_home)?;
    } else {
        crate::superkey::give_back(config_home, state_home)?;
    }
    crate::superkey::settled(state_home);
    Ok(())
}

/// The first row on an empty query for the first few opens while Super opens something else.
pub fn super_offer() -> Item {
    let action = SYSTEM.iter().find(|a| a.id == "super-take");
    let action = action.expect("the Super key action is in the table");
    Item {
        provider: ProviderId::Actions,
        key: format!("action:{}", action.id),
        title: (action.title)(&LANGUAGE_LOADER),
        subtitle: Some((action.subtitle)(&LANGUAGE_LOADER)),
        icon: Some(icon::from_name(action.icon).size(32).handle()),
        score: 0,
        kind: Kind::Action,
        extra: Default::default(),
    }
}

/// The one row of "/ask" while nothing can answer: it opens Settings, where AI is near
/// the top.
pub fn ask_setup_row() -> Item {
    Item {
        provider: ProviderId::Actions,
        key: ASK_SETUP_KEY.to_string(),
        title: word!("ask-setup"),
        subtitle: None,
        icon: Some(icon::from_name("dialog-question").size(32).handle()),
        score: 0,
        kind: Kind::Action,
        extra: Default::default(),
    }
}

/// The key of a row that offers an earlier search again, before its text.
pub const SEARCH_KEY: &str = "search:";

/// Such a row. Enter puts the text back in the field.
pub fn search_row(text: &str) -> Item {
    Item {
        provider: ProviderId::Actions,
        key: format!("{SEARCH_KEY}{text}"),
        title: text.to_string(),
        subtitle: Some(word!("recent-search")),
        icon: Some(icon::from_name("system-search-symbolic").size(32).handle()),
        score: 0,
        kind: Kind::Search,
        extra: Default::default(),
    }
}

pub const ASK_SETUP_KEY: &str = "action:ask-setup";

/// Opens Sextant's own settings window.
pub fn open_settings() -> Outcome {
    let exe = std::env::current_exe()
        .map_or_else(|_| "cosmic-ext-sextant".into(), |p| p.display().to_string());
    Outcome::Spawn(vec![exe, "settings".into()])
}

/// Flips a boolean cosmic-config key; a missing key counts as false.
fn toggle(config: &str, version: u64, key: &str) {
    use cosmic::cosmic_config::{Config, ConfigGet, ConfigSet};
    match Config::new(config, version) {
        Ok(c) => {
            let now: bool = c.get(key).unwrap_or(false);
            if c.set(key, !now).is_err() {
                cosmic_ext_log::error!("setting-failed", "A COSMIC setting could not be changed");
            }
        }
        Err(_) => cosmic_ext_log::error!("setting-failed", "A COSMIC setting could not be opened"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Actions reading an empty scratch config: Super is COSMIC's, whatever
    /// the desktop running the tests has set, and activating never touches it.
    fn actions() -> Actions {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("sextant-actions-{}-{n}", std::process::id()));
        let mut a = Actions::new();
        a.config_home = root.join("config");
        a
    }

    fn top(p: &mut Actions, q: &str) -> Option<String> {
        let mut items = p.query(q);
        items.sort_by_key(|i| std::cmp::Reverse(i.score));
        items.into_iter().next().map(|i| i.title)
    }

    #[test]
    fn a_word_for_the_trash_opens_it_and_never_empties_it_by_itself() {
        let mut p = actions();
        for q in ["trash", "tra", "bin", "recy", "recycle bin", "empty trash"] {
            let mut items = p.query(q);
            items.sort_by_key(|i| std::cmp::Reverse(i.score));
            let first = &items[crate::app::default_selection(&items)];
            let resting = crate::app::chosen(&items, crate::app::default_selection(&items), false);
            assert!(
                first.key == "action:open-trash" || resting.is_none(),
                "{q}: {}",
                first.title
            );
        }
        let open = p.query("trash").into_iter().find(|i| i.title == "Trash");
        assert_eq!(
            p.activate(&open.unwrap()),
            Outcome::Spawn(vec!["cosmic-files".into(), "--trash".into()])
        );
    }

    #[test]
    fn empty_trash_asks_before_anything_is_deleted() {
        let mut p = actions();
        let items = p.query("empty trash");
        let empty = items.iter().find(|i| i.title == "Empty Trash").unwrap();
        assert_eq!(p.activate(empty), Outcome::EmptyTrash);
    }

    #[test]
    fn clearing_the_clipboard_history_waits_to_be_chosen() {
        let mut p = actions();
        for q in ["clipboard", "history", "clear clipboard history"] {
            let items = p.query(q);
            let clear = items.iter().find(|i| i.key == "action:clear-clipboard");
            assert!(cautious(clear.unwrap()), "{q}");
        }
    }

    #[test]
    fn keywords_need_the_typed_letters_together() {
        let mut p = actions();
        let titles: Vec<String> = p.query("lunch").into_iter().map(|i| i.title).collect();
        assert!(!titles.iter().any(|t| t.contains("Super")), "{titles:?}");
        assert_eq!(
            top(&mut p, "launch").as_deref(),
            Some("Use Sextant for the Super Key")
        );
    }

    #[test]
    fn power_actions_go_through_the_confirmation_screen() {
        let mut p = actions();
        for q in ["shut down", "restart", "log out"] {
            let item = p.query(q).into_iter().max_by_key(|i| i.score).unwrap();
            match p.activate(&item) {
                Outcome::Spawn(argv) => assert_eq!(argv[0], "cosmic-osd", "{q}"),
                other => panic!("{q}: {other:?}"),
            }
        }
    }

    #[test]
    fn every_settings_page_is_one_cosmic_settings_knows() {
        // From `cosmic-settings --help` (COSMIC Epoch 1.12).
        let known = [
            "accessibility",
            "accessibility-magnifier",
            "accessibility-osk",
            "about",
            "appearance",
            "applications",
            "bluetooth",
            "date-time",
            "default-apps",
            "desktop",
            "displays",
            "dock",
            "dock-applet",
            "input",
            "keyboard",
            "legacy-applications",
            "mouse",
            "network",
            "os-updates",
            "panel",
            "panel-applet",
            "power",
            "region-language",
            "sound",
            "startup-apps",
            "system",
            "time",
            "touchpad",
            "users",
            "vpn",
            "wallpaper",
            "window-management",
            "wired",
            "wireless",
            "workspaces",
        ];
        for (page, _, _) in SETTINGS_PAGES {
            assert!(known.contains(page), "{page}");
        }
    }
}
