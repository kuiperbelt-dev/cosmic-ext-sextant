//! The default web browser, and how to have it search with the engine chosen in it.
//! Only `mimeapps.list` and the browser's desktop entry are read, never its profile.

use std::path::PathBuf;

use cosmic::desktop::fde;

/// How a browser is told to search for a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    /// `--search TEXT`
    Firefox,
    /// One argument, `? TEXT`, as typed in the address bar.
    Chromium,
}

/// (desktop ID, name shown, family).
const KNOWN: &[(&str, &str, Family)] = &[
    ("firefox", "Firefox", Family::Firefox),
    ("firefox-esr", "Firefox", Family::Firefox),
    ("firefox_firefox", "Firefox", Family::Firefox),
    ("org.mozilla.firefox", "Firefox", Family::Firefox),
    ("brave-browser", "Brave", Family::Chromium),
    ("brave_brave", "Brave", Family::Chromium),
    ("com.brave.Browser", "Brave", Family::Chromium),
    ("google-chrome", "Chrome", Family::Chromium),
    ("com.google.Chrome", "Chrome", Family::Chromium),
    ("chromium", "Chromium", Family::Chromium),
    ("chromium-browser", "Chromium", Family::Chromium),
    ("chromium_chromium", "Chromium", Family::Chromium),
    ("org.chromium.Chromium", "Chromium", Family::Chromium),
    ("vivaldi-stable", "Vivaldi", Family::Chromium),
    ("com.vivaldi.Vivaldi", "Vivaldi", Family::Chromium),
    ("microsoft-edge", "Edge", Family::Chromium),
    ("com.microsoft.Edge", "Edge", Family::Chromium),
    ("opera", "Opera", Family::Chromium),
    ("com.opera.Opera", "Opera", Family::Chromium),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Browser {
    /// The desktop entry's ID.
    pub id: String,
    pub name: &'static str,
    family: Family,
    /// What starts it, without any address.
    command: Vec<String>,
}

impl Browser {
    /// The command that searches for `text`, one argument per list entry.
    pub fn search(&self, text: &str) -> Vec<String> {
        let mut argv = self.command.clone();
        match self.family {
            Family::Firefox => {
                argv.push("--search".to_string());
                // Firefox refuses a value that begins with "-"; the search drops the space.
                let space = if text.starts_with('-') { " " } else { "" };
                argv.push(format!("{space}{text}"));
            }
            Family::Chromium => argv.push(format!("? {text}")),
        }
        argv
    }

    /// The browser a desktop entry's ID and Exec line describe, when it is one that can
    /// be told to search.
    fn from_entry(id: &str, exec: &str) -> Option<Browser> {
        let &(_, name, family) = KNOWN.iter().find(|(known, _, _)| *known == id)?;
        let command: Vec<String> = shlex::split(exec)?
            .into_iter()
            // Field codes, and Flatpak's marks around the files it forwards.
            .filter(|w| !(w.len() == 2 && w.starts_with('%')))
            .filter(|w| !matches!(w.as_str(), "@@" | "@@u" | "--file-forwarding"))
            .collect();
        (!command.is_empty()).then(|| Browser {
            id: id.to_string(),
            name,
            family,
            command,
        })
    }
}

/// The desktop IDs `mimeapps.list` text names as the default for web addresses.
fn defaults(list: &str) -> Vec<&str> {
    let mut in_defaults = false;
    for line in list.lines().map(str::trim) {
        if line.starts_with('[') {
            in_defaults = line == "[Default Applications]";
        } else if in_defaults
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "x-scheme-handler/https"
        {
            return value
                .split(';')
                .filter_map(|id| id.trim().strip_suffix(".desktop"))
                .collect();
        }
    }
    Vec::new()
}

/// Where the XDG rules look for the user's choices and for desktop entries.
#[derive(Debug, Default)]
pub struct Places {
    /// The `mimeapps.list` files, the first that answers winning.
    lists: Vec<PathBuf>,
    /// The `applications` folders, likewise.
    entries: Vec<PathBuf>,
}

impl Places {
    pub fn from_env() -> Places {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let home = PathBuf::from(var("HOME").unwrap_or_default());
        let one = |name: &str, or: &str| var(name).map_or_else(|| home.join(or), PathBuf::from);
        let many = |name: &str, or: &str| -> Vec<PathBuf> {
            var(name)
                .unwrap_or_else(|| or.to_string())
                .split(':')
                .filter(|d| !d.is_empty())
                .map(PathBuf::from)
                .collect()
        };
        let mut config = vec![one("XDG_CONFIG_HOME", ".config")];
        config.extend(many("XDG_CONFIG_DIRS", "/etc/xdg"));
        let mut data = vec![one("XDG_DATA_HOME", ".local/share")];
        data.extend(many("XDG_DATA_DIRS", "/usr/local/share:/usr/share"));
        let desktops = var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Places::new(&config, &data, &desktops)
    }

    fn new(config: &[PathBuf], data: &[PathBuf], desktops: &str) -> Places {
        let entries: Vec<PathBuf> = data.iter().map(|d| d.join("applications")).collect();
        let names: Vec<String> = desktops
            .split(':')
            .filter(|d| !d.is_empty())
            .map(|d| format!("{}-mimeapps.list", d.to_ascii_lowercase()))
            .chain(["mimeapps.list".to_string()])
            .collect();
        let lists = config
            .iter()
            .chain(&entries)
            .flat_map(|dir| names.iter().map(|n| dir.join(n)))
            .collect();
        Places { lists, entries }
    }

    /// The default browser, when it is one that can be told to search. `None` for any
    /// other, or when nothing says which it is.
    pub fn default_browser(&self) -> Option<Browser> {
        for list in &self.lists {
            let Ok(text) = std::fs::read_to_string(list) else {
                continue;
            };
            for id in defaults(&text) {
                if let Some(entry) = self.entry(id) {
                    return Browser::from_entry(id, &entry.exec?);
                }
            }
        }
        None
    }

    /// The installed desktop entry `id`.
    pub fn entry(&self, id: &str) -> Option<Entry> {
        let file = format!("{id}.desktop");
        let path = self
            .entries
            .iter()
            .map(|dir| dir.join(&file))
            .find(|p| p.is_file())?;
        let locales = fde::get_languages_from_env();
        let entry = fde::DesktopEntry::from_path(path, Some(&locales)).ok()?;
        Some(Entry {
            name: entry.name(&locales).map(|n| n.into_owned()),
            exec: entry.exec().map(str::to_string),
            terminal: entry.terminal(),
        })
    }
}

/// What a desktop entry says about starting its app.
pub struct Entry {
    pub name: Option<String>,
    pub exec: Option<String>,
    pub terminal: bool,
}

#[cfg(test)]
pub fn test_browser(id: &str, exec: &str) -> Browser {
    Browser::from_entry(id, exec).unwrap()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    const BRAVE: &str = "/usr/bin/flatpak run --branch=stable --command=brave --file-forwarding com.brave.Browser @@u %U @@";

    #[test]
    fn a_chromium_browser_gets_the_text_as_one_question_mark_argument() {
        let argv = test_browser("com.brave.Browser", BRAVE).search("-x @@ 100% $HOME 'a'");
        assert_eq!(
            argv,
            [
                "/usr/bin/flatpak",
                "run",
                "--branch=stable",
                "--command=brave",
                "com.brave.Browser",
                "? -x @@ 100% $HOME 'a'"
            ]
        );
    }

    #[test]
    fn firefox_gets_search_and_the_text_as_it_is() {
        let firefox = test_browser("firefox", "firefox %u");
        assert_eq!(firefox.search("%s @@"), ["firefox", "--search", "%s @@"]);
        assert_eq!(firefox.search("--new-window")[2], " --new-window");
    }

    #[test]
    fn another_browser_is_left_to_the_address() {
        assert_eq!(
            Browser::from_entry("org.gnome.Epiphany", "epiphany %U"),
            None
        );
    }

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn entry(exec: &str) -> String {
        format!("[Desktop Entry]\nType=Application\nName=B\nExec={exec}\n")
    }

    #[test]
    fn the_users_choice_wins_over_the_systems_and_must_be_installed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(
            root,
            "data/applications/firefox.desktop",
            &entry("firefox %u"),
        );
        put(
            root,
            "data/applications/chromium.desktop",
            &entry("chromium %U"),
        );
        put(
            root,
            "etc/mimeapps.list",
            "[Default Applications]\nx-scheme-handler/https=firefox.desktop\n",
        );
        let places = Places::new(
            &[root.join("cfg"), root.join("etc")],
            &[root.join("data")],
            "COSMIC",
        );
        assert_eq!(places.default_browser().unwrap().name, "Firefox");
        put(
            root,
            "cfg/mimeapps.list",
            "[Added Associations]\nx-scheme-handler/https=firefox.desktop\n[Default Applications]\n\
             x-scheme-handler/https=gone.desktop;chromium.desktop;\n",
        );
        assert_eq!(places.default_browser().unwrap().name, "Chromium");
    }

    #[test]
    fn an_unknown_default_is_not_replaced_by_a_known_one_further_down() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(root, "data/applications/other.desktop", &entry("other %u"));
        put(
            root,
            "data/applications/firefox.desktop",
            &entry("firefox %u"),
        );
        put(
            root,
            "cfg/cosmic-mimeapps.list",
            "[Default Applications]\nx-scheme-handler/https=other.desktop\n",
        );
        put(
            root,
            "cfg/mimeapps.list",
            "[Default Applications]\nx-scheme-handler/https=firefox.desktop\n",
        );
        let places = Places::new(&[root.join("cfg")], &[root.join("data")], "COSMIC");
        assert_eq!(places.default_browser(), None);
    }
}
