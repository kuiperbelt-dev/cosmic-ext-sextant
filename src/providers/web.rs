//! "Search the web for …" as the last row, searching with the default browser's own
//! engine, and search shortcuts: "g rust lifetimes" searches Google, "gh libcosmic"
//! GitHub, and so on. Nothing is sent anywhere until the user picks the row.

use std::time::{Duration, Instant};

use cosmic::widget::icon;

use crate::browser::{Browser, Places};

use super::{Item, Kind, Outcome, Provider, ProviderId};

/// (shortcut, site name, URL with `{}` where the encoded query goes).
const SHORTCUTS: &[(&str, &str, &str)] = &[
    ("g", "Google", "https://www.google.com/search?q={}"),
    ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q={}"),
    ("gh", "GitHub", "https://github.com/search?q={}"),
    (
        "yt",
        "YouTube",
        "https://www.youtube.com/results?search_query={}",
    ),
    (
        "w",
        "Wikipedia",
        "https://en.wikipedia.org/w/index.php?search={}",
    ),
    (
        "maps",
        "Google Maps",
        "https://www.google.com/maps/search/{}",
    ),
    ("crates", "crates.io", "https://crates.io/search?q={}"),
    // Google account searches that need no sign-in here: the browser carries
    // the user's own session.
    (
        "gmail",
        "Gmail",
        "https://mail.google.com/mail/u/0/#search/{}",
    ),
    (
        "drive",
        "Google Drive",
        "https://drive.google.com/drive/search?q={}",
    ),
    (
        "cal",
        "Google Calendar",
        "https://calendar.google.com/calendar/u/0/r/search?q={}",
    ),
];
/// Where a query with no shortcut goes when the browser can't be told to search.
const DEFAULT: (&str, &str) = ("Google", "https://www.google.com/search?q={}");

/// Marks the key of a row the browser searches with its own engine; the text follows.
const OWN_ENGINE: &str = "search:";
/// The subtitle of a row whose browser is not named.
pub const OPENS: &str = "Opens in your browser";
/// How old the knowledge of the default browser gets before it is read again.
const STALE: Duration = Duration::from_secs(2);

pub struct Web {
    icon: icon::Handle,
    browser: Option<Browser>,
    /// Where to look again, and when it was last done; none for a set browser.
    places: Option<(Places, Instant)>,
}

impl Web {
    pub fn new() -> Web {
        let places = Places::from_env();
        let mut web = Web::with(places.default_browser());
        web.places = Some((places, Instant::now()));
        web
    }

    /// Searches with `browser`'s engine, or by address with none.
    fn with(browser: Option<Browser>) -> Web {
        Web {
            icon: icon::from_name("web-browser").size(32).handle(),
            browser,
            places: None,
        }
    }

    /// The default browser can be changed while Sextant runs.
    fn look_again(&mut self) {
        if let Some((places, at)) = &mut self.places
            && at.elapsed() >= STALE
        {
            self.browser = places.default_browser();
            *at = Instant::now();
        }
    }
}

/// The shortcut's site and URL template, if the query uses one, and the search text.
fn route(query: &str) -> Option<(Option<(&'static str, &'static str)>, &str)> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    if let Some((word, rest)) = query.split_once(' ') {
        let rest = rest.trim();
        if let Some((_, site, url)) = SHORTCUTS
            .iter()
            .find(|(k, _, _)| k.eq_ignore_ascii_case(word))
            && !rest.is_empty()
        {
            return Some((Some((site, url)), rest));
        }
    }
    Some((None, query))
}

/// Percent-encodes everything but unreserved characters (RFC 3986).
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl Provider for Web {
    fn id(&self) -> ProviderId {
        ProviderId::Web
    }

    fn query(&mut self, query: &str) -> Vec<Item> {
        let Some((shortcut, text)) = route(query) else {
            return Vec::new();
        };
        if shortcut.is_none() {
            self.look_again();
        }
        let by_address =
            |(site, url): (&str, &str)| (site.to_string(), url.replace("{}", &encode(text)));
        let (key, title, subtitle) = match (shortcut, &self.browser) {
            (None, Some(browser)) => (
                format!("{OWN_ENGINE}{text}"),
                format!("Search the web for “{text}”"),
                format!("Opens in {}", browser.name),
            ),
            (shortcut, _) => {
                let (site, key) = by_address(shortcut.unwrap_or(DEFAULT));
                let title = format!("Search {site} for “{text}”");
                (key, title, OPENS.to_string())
            }
        };
        vec![Item {
            provider: ProviderId::Web,
            key,
            title,
            subtitle: Some(subtitle),
            icon: Some(self.icon.clone()),
            score: 0,
            kind: Kind::Web,
            date: None,
        }]
    }

    fn activate(&self, item: &Item) -> Outcome {
        match (item.key.strip_prefix(OWN_ENGINE), &self.browser) {
            (Some(text), Some(browser)) => Outcome::Browse {
                argv: browser.search(text),
                app_id: browser.id.clone(),
                name: browser.name,
                text: text.to_string(),
            },
            (Some(_), None) => Outcome::Nothing,
            (None, _) => Outcome::Spawn(vec!["xdg-open".into(), item.key.clone()]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_query_searches_the_default_engine() {
        let item = Web::with(None).query("rust lifetimes").remove(0);
        assert_eq!(item.title, "Search Google for “rust lifetimes”");
        assert_eq!(item.key, "https://www.google.com/search?q=rust+lifetimes");
    }

    #[test]
    fn a_shortcut_picks_the_site_and_is_left_out_of_the_search() {
        let item = Web::with(None).query("gh libcosmic layer shell").remove(0);
        assert_eq!(
            item.key,
            "https://github.com/search?q=libcosmic+layer+shell"
        );
        let item = Web::with(None).query("YT lofi").remove(0);
        assert_eq!(
            item.key,
            "https://www.youtube.com/results?search_query=lofi"
        );
    }

    #[test]
    fn google_account_shortcuts_open_the_web_apps_search() {
        let key = |q: &str| Web::with(None).query(q).remove(0).key;
        assert_eq!(
            key("gmail invoice from ann"),
            "https://mail.google.com/mail/u/0/#search/invoice+from+ann"
        );
        assert_eq!(
            key("drive tax return 2026"),
            "https://drive.google.com/drive/search?q=tax+return+2026"
        );
        assert_eq!(
            key("cal dentist"),
            "https://calendar.google.com/calendar/u/0/r/search?q=dentist"
        );
        let item = Web::with(None).query("gmail café & co").remove(0);
        assert_eq!(item.title, "Search Gmail for “café & co”");
        assert_eq!(
            item.key,
            "https://mail.google.com/mail/u/0/#search/caf%C3%A9+%26+co"
        );
    }

    #[test]
    fn a_shortcut_alone_is_an_ordinary_query() {
        assert_eq!(
            Web::with(None).query("gh").remove(0).key,
            "https://www.google.com/search?q=gh"
        );
        assert_eq!(
            Web::with(None).query("gh ").remove(0).key,
            "https://www.google.com/search?q=gh"
        );
    }

    #[test]
    fn reserved_and_non_ascii_characters_are_encoded() {
        assert_eq!(
            encode("c++ & 100% café?"),
            "c%2B%2B+%26+100%25+caf%C3%A9%3F"
        );
    }

    #[test]
    fn enter_opens_the_url_in_the_browser() {
        let mut w = Web::with(None);
        let item = w.query("g x").remove(0);
        assert_eq!(
            w.activate(&item),
            Outcome::Spawn(vec![
                "xdg-open".into(),
                "https://www.google.com/search?q=x".into()
            ])
        );
    }

    #[test]
    fn a_plain_query_searches_with_the_browsers_own_engine() {
        let browser = crate::browser::test_browser("brave-browser", "brave %U");
        let mut web = Web::with(Some(browser));
        let item = web.query(" keychron linux ").remove(0);
        assert_eq!(item.title, "Search the web for “keychron linux”");
        assert_eq!(item.subtitle.as_deref(), Some("Opens in Brave"));
        assert_eq!(
            web.activate(&item),
            Outcome::Browse {
                argv: vec!["brave".into(), "? keychron linux".into()],
                app_id: "brave-browser".into(),
                name: "Brave",
                text: "keychron linux".into()
            }
        );
        let item = web.query("g x").remove(0);
        assert_eq!(item.title, "Search Google for “x”");
        assert_eq!(item.key, "https://www.google.com/search?q=x");
    }

    #[test]
    fn a_blank_query_has_no_row() {
        assert!(Web::with(None).query("   ").is_empty());
    }
}
