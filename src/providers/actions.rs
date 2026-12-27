//! Built-in actions (lock, sleep, log out, dark mode…) and COSMIC Settings pages.

use std::path::Path;

use cosmic::widget::icon;

use super::{Item, Kind, Outcome, Provider, ProviderId};
use crate::fuzzy::Fuzzy;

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
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static [&'static str],
    icon: &'static str,
    run: Run,
}

const SYSTEM: &[Action] = &[
    Action {
        id: "sextant-settings",
        title: "Sextant Settings",
        subtitle: "Sextant · AI, clipboard, results, Super key",
        keywords: &["settings", "preferences", "sextant", "options", "configure"],
        icon: "preferences-system",
        run: Run::OwnSettings,
    },
    Action {
        id: "clipboard-history",
        title: "Clipboard history",
        subtitle: "Sextant",
        keywords: &["clipboard", "history", "copied", "paste"],
        icon: "edit-paste",
        run: Run::ShowClipboard,
    },
    Action {
        id: "clear-clipboard",
        title: "Clear Clipboard History",
        subtitle: "Sextant · pinned entries stay",
        keywords: &["clipboard", "clear", "history", "forget"],
        icon: "edit-clear-all",
        run: Run::ClearClipboard,
    },
    Action {
        id: "super-take",
        title: "Use Sextant for the Super Key",
        subtitle: "Sextant · Super opens COSMIC Launcher now",
        keywords: &["super", "launcher", "hotkey", "shortcut", "spotlight"],
        icon: "input-keyboard",
        run: Run::SuperKey(true),
    },
    Action {
        id: "super-give-back",
        title: "Give the Super Key Back to COSMIC Launcher",
        subtitle: "Sextant · Super opens Sextant now",
        keywords: &["super", "launcher", "hotkey", "shortcut", "cosmic launcher"],
        icon: "input-keyboard",
        run: Run::SuperKey(false),
    },
    Action {
        id: "lock",
        title: "Lock Screen",
        subtitle: "System",
        keywords: &["lock", "away"],
        icon: "system-lock-screen",
        run: Run::Command(&["loginctl", "lock-session"]),
    },
    Action {
        id: "suspend",
        title: "Sleep",
        subtitle: "System",
        keywords: &["suspend", "sleep"],
        icon: "system-suspend",
        run: Run::Command(&["systemctl", "suspend"]),
    },
    Action {
        id: "log-out",
        title: "Log Out…",
        subtitle: "System · asks first",
        keywords: &["logout", "sign out", "log off"],
        icon: "system-log-out",
        run: Run::Command(&["cosmic-osd", "log-out"]),
    },
    Action {
        id: "restart",
        title: "Restart…",
        subtitle: "System · asks first",
        keywords: &["reboot", "restart"],
        icon: "system-reboot",
        run: Run::Command(&["cosmic-osd", "restart"]),
    },
    Action {
        id: "shutdown",
        title: "Shut Down…",
        subtitle: "System · asks first",
        keywords: &["power off", "shutdown", "turn off"],
        icon: "system-shutdown",
        run: Run::Command(&["cosmic-osd", "shutdown"]),
    },
    Action {
        id: "enter-bios",
        title: "Restart to Firmware Setup…",
        subtitle: "System · asks first",
        keywords: &["bios", "uefi", "firmware"],
        icon: "system-reboot",
        run: Run::Command(&["cosmic-osd", "enter-bios"]),
    },
    Action {
        id: "dark-mode",
        title: "Toggle Dark Mode",
        subtitle: "Appearance",
        keywords: &["dark", "light", "theme", "night"],
        icon: "weather-clear-night",
        run: Run::Toggle("com.system76.CosmicTheme.Mode", 1, "is_dark"),
    },
    Action {
        id: "dnd",
        title: "Toggle Do Not Disturb",
        subtitle: "Notifications",
        keywords: &["dnd", "do not disturb", "quiet", "notifications", "focus"],
        icon: "notification-disabled-symbolic",
        run: Run::Toggle("com.system76.CosmicNotifications", 1, "do_not_disturb"),
    },
    Action {
        id: "screenshot",
        title: "Take Screenshot",
        subtitle: "System",
        keywords: &["screenshot", "screen capture", "snip", "print screen"],
        icon: "applets-screenshooter",
        run: Run::Command(&["cosmic-screenshot"]),
    },
    Action {
        id: "open-trash",
        title: "Trash",
        subtitle: "Files",
        keywords: &["trash", "bin", "recycle bin", "deleted files"],
        icon: "user-trash",
        run: Run::Command(&["cosmic-files", "--trash"]),
    },
    Action {
        id: "empty-trash",
        title: "Empty Trash",
        subtitle: "Files · deletes what is in it for good",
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
const SETTINGS_PAGES: &[(&str, &str, &[&str])] = &[
    (
        "accessibility",
        "Accessibility",
        &["a11y", "screen reader", "contrast"],
    ),
    ("about", "About", &["version", "hardware", "system info"]),
    (
        "appearance",
        "Appearance",
        &["theme", "dark", "accent", "font", "icons"],
    ),
    ("applications", "Applications", &[]),
    ("bluetooth", "Bluetooth", &["pair", "headphones"]),
    ("date-time", "Date & Time", &["clock", "timezone"]),
    (
        "default-apps",
        "Default Applications",
        &["browser", "open with"],
    ),
    ("desktop", "Desktop", &[]),
    (
        "displays",
        "Displays",
        &["monitor", "resolution", "scale", "night light"],
    ),
    ("dock", "Dock", &[]),
    ("input", "Input Devices", &[]),
    (
        "keyboard",
        "Keyboard",
        &["shortcuts", "layout", "keybindings"],
    ),
    ("mouse", "Mouse", &["pointer", "cursor speed"]),
    ("network", "Network", &["internet", "proxy"]),
    ("os-updates", "OS Updates", &["upgrade", "updates"]),
    ("panel", "Panel", &["top bar", "applets"]),
    ("power", "Power", &["battery", "power profile"]),
    (
        "region-language",
        "Region & Language",
        &["locale", "language", "formats"],
    ),
    (
        "sound",
        "Sound",
        &["audio", "volume", "speaker", "microphone"],
    ),
    (
        "startup-apps",
        "Startup Applications",
        &["autostart", "login items"],
    ),
    ("system", "System & Accounts", &[]),
    ("touchpad", "Touchpad", &["trackpad", "gestures"]),
    ("users", "Users", &["accounts", "password"]),
    ("vpn", "VPN", &["wireguard"]),
    ("wallpaper", "Wallpaper", &["background"]),
    (
        "window-management",
        "Window Management",
        &["tiling", "focus"],
    ),
    ("wired", "Wired", &["ethernet"]),
    ("wireless", "Wi-Fi", &["wifi", "wireless"]),
    ("workspaces", "Workspaces", &[]),
];

pub struct Actions {
    /// Where the Super key's shortcut file lives.
    config_home: std::path::PathBuf,
    fuzzy: Fuzzy,
    action_icons: Vec<icon::Handle>,
    settings_icon: icon::Handle,
}

impl Actions {
    pub fn new() -> Actions {
        Actions {
            config_home: crate::superkey::config_home(),
            fuzzy: Fuzzy::default(),
            action_icons: SYSTEM
                .iter()
                .map(|a| icon::from_name(a.icon).size(32).handle())
                .collect(),
            settings_icon: icon::from_name("com.system76.CosmicSettings")
                .size(32)
                .handle(),
        }
    }

    fn score(&mut self, q: &crate::fuzzy::Prepared, title: &str, keywords: &[&str]) -> Option<u32> {
        let mut best = self.fuzzy.name_score(q, title);
        // Keywords are other names, matched as typed: a typo allowance on
        // them finds "launcher" for "lunch".
        for k in keywords
            .iter()
            .filter(|k| k.to_lowercase().contains(q.lower()))
        {
            best = best.max(self.fuzzy.score(q, k));
        }
        best
    }
}

impl Actions {
    fn system_item(&self, i: usize, score: u32) -> Item {
        let a = &SYSTEM[i];
        Item {
            provider: ProviderId::Actions,
            key: format!("action:{}", a.id),
            title: a.title.to_string(),
            subtitle: Some(a.subtitle.to_string()),
            icon: Some(self.action_icons[i].clone()),
            score,
            kind: Kind::Action,
            date: None,
        }
    }

    fn page_item(&self, page: &str, title: &str, score: u32) -> Item {
        Item {
            provider: ProviderId::Actions,
            key: format!("settings:{page}"),
            title: format!("{title} Settings"),
            subtitle: Some("COSMIC Settings".to_string()),
            icon: Some(self.settings_icon.clone()),
            score,
            kind: Kind::Action,
            date: None,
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
            if let Some(score) = self.score(&q, a.title, a.keywords) {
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
        for &(page, title, keywords) in SETTINGS_PAGES {
            let mut words = keywords.to_vec();
            words.push("settings");
            if let Some(score) = self.score(&q, title, &words) {
                items.push(self.page_item(page, title, score));
            }
        }
        items
    }

    /// Not the Super key rows: they are offered, not suggested.
    fn row(&self, key: &str) -> Option<Item> {
        if let Some(page) = key.strip_prefix("settings:") {
            let &(page, title, _) = SETTINGS_PAGES.iter().find(|p| p.0 == page)?;
            return Some(self.page_item(page, title, 0));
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
        title: action.title.to_string(),
        subtitle: Some(action.subtitle.to_string()),
        icon: Some(icon::from_name(action.icon).size(32).handle()),
        score: 0,
        kind: Kind::Action,
        date: None,
    }
}

/// The one row of "/ask" while nothing can answer: it opens Settings, where AI is near
/// the top.
pub fn ask_setup_row() -> Item {
    Item {
        provider: ProviderId::Actions,
        key: ASK_SETUP_KEY.to_string(),
        title: "Set up Ask AI…".to_string(),
        subtitle: None,
        icon: Some(icon::from_name("dialog-question").size(32).handle()),
        score: 0,
        kind: Kind::Action,
        date: None,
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
        subtitle: Some("Recent search".to_string()),
        icon: Some(icon::from_name("system-search-symbolic").size(32).handle()),
        score: 0,
        kind: Kind::Search,
        date: None,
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
            if let Err(e) = c.set(key, !now) {
                crate::ipc::log(&format!("cannot set {config}/{key}: {e}"));
            }
        }
        Err(e) => crate::ipc::log(&format!("cannot open config {config}: {e}")),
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
    fn sextant_settings_is_found_by_its_keywords_and_opens_the_settings_window() {
        let mut p = actions();
        for q in ["sextant", "preferences", "sextant sett"] {
            assert_eq!(top(&mut p, q).as_deref(), Some("Sextant Settings"), "{q}");
        }
        let item = p
            .query("sextant settings")
            .into_iter()
            .find(|i| i.title == "Sextant Settings")
            .unwrap();
        match p.activate(&item) {
            Outcome::Spawn(argv) => assert_eq!(argv[1..], ["settings"]),
            other => panic!("{other:?}"),
        }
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
    fn clipboard_lists_the_history_first() {
        let mut p = actions();
        for q in ["clipboard", "clip", "history"] {
            let mut items = p.query(q);
            items.sort_by_key(|i| std::cmp::Reverse(i.score));
            let at = |key: &str| items.iter().position(|i| i.key == key);
            let show = at("action:clipboard-history");
            assert!(show < at("action:clear-clipboard") && show.is_some(), "{q}");
            let first = &items[crate::app::default_selection(&items)];
            assert_eq!(first.title, "Clipboard history", "{q}");
            assert_eq!(p.activate(first), Outcome::ShowClipboard);
        }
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
    fn the_offer_row_is_the_take_action() {
        let offer = super_offer();
        assert_eq!(offer.title, "Use Sextant for the Super Key");
        assert_eq!(actions().activate(&offer), Outcome::SuperKey(true));
    }

    #[test]
    fn taking_super_can_be_taken_back() {
        let a = actions();
        let (config, state) = (&a.config_home, &a.config_home.with_file_name("state"));
        set_super_key(true, config, state).unwrap();
        assert_eq!(crate::superkey::state(config), crate::superkey::State::Ours);
        set_super_key(false, config, state).unwrap();
        assert_eq!(
            crate::superkey::state(config),
            crate::superkey::State::Theirs
        );
    }

    #[test]
    fn keywords_find_actions_under_other_names() {
        let mut p = actions();
        assert_eq!(top(&mut p, "reboot").as_deref(), Some("Restart…"));
        assert_eq!(top(&mut p, "dnd").as_deref(), Some("Toggle Do Not Disturb"));
        assert_eq!(top(&mut p, "lock").as_deref(), Some("Lock Screen"));
        assert_eq!(top(&mut p, "wifi").as_deref(), Some("Wi-Fi Settings"));
        assert_eq!(top(&mut p, "monitor").as_deref(), Some("Displays Settings"));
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
    fn a_typo_finds_a_title_but_not_a_keyword() {
        let mut p = actions();
        assert_eq!(
            top(&mut p, "bluetoth").as_deref(),
            Some("Bluetooth Settings")
        );
        // "reboot" is a keyword of Restart, not part of a title.
        assert!(p.query("rebopt").is_empty());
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
    fn a_settings_page_opens_cosmic_settings_at_that_page() {
        let mut p = actions();
        let item = p
            .query("bluetooth")
            .into_iter()
            .find(|i| i.title == "Bluetooth Settings")
            .unwrap();
        assert_eq!(
            p.activate(&item),
            Outcome::Spawn(vec!["cosmic-settings".into(), "bluetooth".into()])
        );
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
