//! Matches from other apps, over GNOME's search provider contract: each app installs an
//! `.ini` under `gnome-shell/search-providers` in a data folder and answers
//! `org.gnome.Shell.SearchProvider2` on the session bus. Asking starts the app's service when
//! it isn't running.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use cosmic::desktop::fde;
use cosmic::widget::icon;
use zbus::proxy::{CacheProperties, MethodFlags};
use zbus::zvariant::{OwnedValue, Value};

use super::{Item, Kind, Outcome, Provider, ProviderId, apps, paths};

/// Every new word a person sees for this.
pub mod text {
    pub const SETTINGS_TITLE: &str = "Search in apps";
    pub const SETTINGS_NOTE: &str = "What you type is passed to the apps that are on.";

    pub fn did_not_open(app: &str) -> String {
        format!("{app} didn't open")
    }
}

/// Asked after typing rests this long.
pub const PAUSE: Duration = Duration::from_millis(150);
/// Letters before apps are asked.
const MIN_CHARS: usize = 3;
/// What one app has for its whole answer, its start included.
pub const LIMIT: Duration = Duration::from_secs(2);
/// How long an app that failed or ran out of time is not asked.
pub const REST: Duration = Duration::from_secs(30);
/// How long opening a result may take before it is reported.
const OPEN_LIMIT: Duration = Duration::from_secs(10);
/// Rows listed for one app.
const MAX_ROWS: usize = 5;
const MAX_TEXT: usize = 200;
/// The apps that are on until switched off.
const OURS: &str = "dev.kuiperbelt.";
const INTERFACE: &str = "org.gnome.Shell.SearchProvider2";

/// An app that answers searches.
#[derive(Debug, Clone)]
pub struct Searchable {
    /// Its desktop ID, without `.desktop`.
    pub id: String,
    pub name: &'static str,
    pub icon: Option<String>,
    pub wm_class: Option<String>,
    pub bus: String,
    pub path: String,
    pub default_disabled: bool,
    /// Asking may start it.
    pub auto_start: bool,
}

impl Searchable {
    /// Whether it is asked, given the apps switched on and off in settings.
    pub fn on(&self, on: &[String], off: &[String]) -> bool {
        !off.contains(&self.id)
            && (on.contains(&self.id) || self.id.starts_with(OURS) && !self.default_disabled)
    }

    /// The app IDs its windows can carry.
    pub fn window_ids(&self) -> Vec<String> {
        std::iter::once(self.id.clone())
            .chain(self.wm_class.clone())
            .collect()
    }
}

/// One result, as the app gave it.
#[derive(Debug, Clone)]
pub struct Found {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub icon: Option<icon::Handle>,
    /// The file the result is, when the app names one.
    pub path: Option<String>,
}

/// The data folders, the ones that win first.
fn data_dirs() -> Vec<PathBuf> {
    let listed = std::env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::env::split_paths(&listed)
        .filter(|d| d.is_absolute())
        .collect()
}

/// The installed apps that answer searches, by name.
pub fn installed() -> Vec<Searchable> {
    discover(
        &data_dirs(),
        &fde::default_paths().collect::<Vec<_>>(),
        &fde::get_languages_from_env(),
    )
}

/// Reads the `.ini` files of `data`; an app counts only with a desktop entry in `entries`.
fn discover(data: &[PathBuf], entries: &[PathBuf], locales: &[String]) -> Vec<Searchable> {
    let mut seen = HashSet::new();
    let mut declared = Vec::new();
    for dir in data {
        let folder = dir.join("gnome-shell/search-providers");
        let Ok(listed) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut files: Vec<PathBuf> = listed.filter_map(|e| Some(e.ok()?.path())).collect();
        files.sort();
        for file in files {
            if file.extension().is_none_or(|e| e != "ini") {
                continue;
            }
            let Some(one) = std::fs::read_to_string(&file).ok().and_then(|t| parse(&t)) else {
                cosmic_ext_log::debug!("app-search-ini", "a search provider file was not usable");
                continue;
            };
            if one.id != crate::app::APP_ID && seen.insert(one.id.clone()) {
                declared.push(one);
            }
        }
    }
    let mut found = Vec::new();
    for path in fde::Iter::new(entries.iter().cloned()) {
        let stem = path.file_stem().and_then(|s| s.to_str());
        let Some(at) = declared.iter().position(|d| Some(d.id.as_str()) == stem) else {
            continue;
        };
        let one = declared.swap_remove(at);
        let entry = fde::DesktopEntry::from_path(path, Some(locales)).ok();
        let Some(entry) = entry.filter(|e| !e.hidden()) else {
            continue;
        };
        let Some(name) = entry.name(locales) else {
            continue;
        };
        found.push(Searchable {
            name: intern(&clean(&name)),
            icon: entry.icon().map(str::to_string),
            wm_class: entry.startup_wm_class().map(str::to_string),
            ..one
        });
    }
    found.sort_by_key(|a| a.name.to_lowercase());
    found
}

/// The file's declaration, with the name and icon still to come. None for one that is broken
/// or speaks another version.
fn parse(text: &str) -> Option<Searchable> {
    let mut inside = false;
    let mut keys = HashMap::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Shell Search Provider]";
        } else if inside && let Some((key, value)) = line.split_once('=') {
            keys.insert(key.trim(), value.trim());
        }
    }
    let desktop = keys.get("DesktopId")?;
    let id = desktop.strip_suffix(".desktop").unwrap_or(desktop);
    let bus = *keys.get("BusName")?;
    let path = *keys.get("ObjectPath")?;
    let valid = !id.is_empty()
        && keys.get("Version") == Some(&"2")
        && zbus::names::WellKnownName::try_from(bus).is_ok()
        && zbus::zvariant::ObjectPath::try_from(path).is_ok();
    valid.then(|| Searchable {
        id: id.to_string(),
        name: "",
        icon: None,
        wm_class: None,
        bus: bus.to_string(),
        path: path.to_string(),
        default_disabled: keys.get("DefaultDisabled") == Some(&"true"),
        auto_start: keys.get("AutoStart") != Some(&"false"),
    })
}

/// One lasting copy of each app name, for the row kind that carries it.
fn intern(name: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(known) = names.get(name) {
        return known;
    }
    let kept: &'static str = Box::leak(name.into());
    names.insert(kept);
    kept
}

/// One line of bounded length.
fn clean(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(MAX_TEXT).collect()
}

/// The words apps are asked for, when this query goes to apps at all.
pub fn terms(query: &str, mode: crate::engine::Mode) -> Option<Vec<String>> {
    let typed = query.trim();
    let plain = mode == crate::engine::Mode::All
        && crate::engine::scope(query, mode).0.is_none()
        && typed.chars().count() >= MIN_CHARS
        && !typed.starts_with(['?', '/', '~'])
        && super::programs::parse(query).is_none()
        && !super::examples::asked(query);
    plain.then(|| typed.split_whitespace().map(str::to_string).collect())
}

/// The apps that are not asked for now.
#[derive(Debug, Clone, Default)]
pub struct Resting(Arc<Mutex<HashMap<String, Instant>>>);

impl Resting {
    pub fn is(&self, id: &str) -> bool {
        self.0
            .lock()
            .is_ok_and(|r| r.get(id).is_some_and(|until| Instant::now() < *until))
    }

    fn add(&self, id: &str) {
        if let Ok(mut r) = self.0.lock() {
            r.insert(id.to_string(), Instant::now() + REST);
        }
    }
}

/// The session bus, connected on first use and shared.
#[derive(Clone, Default)]
pub struct Bus(Arc<tokio::sync::OnceCell<zbus::Connection>>);

impl Bus {
    pub async fn get(&self) -> zbus::Result<zbus::Connection> {
        self.0
            .get_or_try_init(zbus::Connection::session)
            .await
            .cloned()
    }
}

async fn call<B, R>(
    bus: &zbus::Connection,
    app: &Searchable,
    method: &'static str,
    body: &B,
) -> zbus::Result<R>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
    R: for<'a> zbus::zvariant::DynamicDeserialize<'a>,
{
    let proxy: zbus::Proxy<'_> = zbus::proxy::Builder::new(bus)
        .destination(app.bus.as_str())?
        .path(app.path.as_str())?
        .interface(INTERFACE)?
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let flags = if app.auto_start {
        Default::default()
    } else {
        MethodFlags::NoAutoStart.into()
    };
    proxy
        .call_with_flags(method, flags, body)
        .await?
        .ok_or(zbus::Error::InvalidReply)
}

async fn ask(
    bus: &zbus::Connection,
    app: &Searchable,
    terms: &[String],
) -> zbus::Result<Vec<Found>> {
    let mut ids: Vec<String> = call(bus, app, "GetInitialResultSet", &(terms,)).await?;
    ids.truncate(MAX_ROWS);
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let metas: Vec<HashMap<String, OwnedValue>> =
        call(bus, app, "GetResultMetas", &(&ids,)).await?;
    Ok(metas
        .iter()
        .filter_map(|meta| {
            let text = |key: &str| {
                meta.get(key)
                    .and_then(|v| v.downcast_ref::<&str>().ok())
                    .map(str::to_string)
            };
            let id = text("id").filter(|id| ids.contains(id))?;
            Some(Found {
                title: Some(clean(&text("name")?)).filter(|t| !t.is_empty())?,
                description: text("description")
                    .map(|d| clean(&d))
                    .filter(|d| !d.is_empty()),
                icon: result_icon(meta).or_else(|| app.icon.as_deref().map(apps::icon_handle)),
                // Not in GNOME's contract: other launchers ignore it.
                path: text("path").filter(|p| Path::new(p).is_absolute()),
                id,
            })
        })
        .collect())
}

/// The picture a result names for itself: GIcon text, a serialized GIcon, or raw pixels.
fn result_icon(meta: &HashMap<String, OwnedValue>) -> Option<icon::Handle> {
    let named = |name: &str| {
        let name = name.strip_prefix("file://").unwrap_or(name);
        match name.strip_prefix(". GThemedIcon ") {
            Some(names) => names.split(' ').next().map(apps::icon_handle),
            None if name.is_empty() || !name.starts_with('/') && name.contains(' ') => None,
            None => Some(apps::icon_handle(name)),
        }
    };
    if let Some(text) = meta
        .get("gicon")
        .and_then(|v| v.downcast_ref::<&str>().ok())
    {
        return named(text);
    }
    if let Some(value) = meta.get("icon")
        && let Value::Structure(icon) = &**value
        && let [Value::Str(kind), Value::Value(data)] = icon.fields()
    {
        return match (kind.as_str(), &**data) {
            ("themed", Value::Array(names)) => match names.first()? {
                Value::Str(name) => named(name),
                _ => None,
            },
            ("file", Value::Str(file)) => named(file),
            _ => None,
        };
    }
    pixels(meta.get("icon-data")?)
}

/// GNOME's `(iiibiiay)` image: width, height, row length, alpha, bits, channels, bytes.
fn pixels(value: &OwnedValue) -> Option<icon::Handle> {
    type Image = (i32, i32, i32, bool, i32, i32, Vec<u8>);
    let (width, height, stride, _, bits, channels, data): Image =
        value.try_clone().ok()?.try_into().ok()?;
    let fits = |n: i32| (1..=512).contains(&n);
    if !fits(width) || !fits(height) || bits != 8 || !matches!(channels, 3 | 4) {
        return None;
    }
    let (w, h, c) = (width as usize, height as usize, channels as usize);
    let stride = usize::try_from(stride).ok().filter(|s| *s >= w * c)?;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        let line = data.get(row.checked_mul(stride)?..)?.get(..w * c)?;
        for p in line.chunks_exact(c) {
            rgba.extend_from_slice(&[p[0], p[1], p[2], p.get(3).copied().unwrap_or(255)]);
        }
    }
    Some(icon::from_raster_pixels(width as u32, height as u32, rgba))
}

/// What `app` has for `terms`. An app that fails or takes longer than [`LIMIT`] gives nothing
/// and rests.
pub async fn search(bus: Bus, app: &Searchable, terms: &[String], resting: &Resting) -> Vec<Found> {
    let answer =
        tokio::time::timeout(LIMIT, async { ask(&bus.get().await?, app, terms).await }).await;
    match answer {
        Ok(Ok(found)) => found,
        failed => {
            // One that may not be started and isn't running has done nothing wrong.
            let stopped = !app.auto_start
                && matches!(&failed, Ok(Err(zbus::Error::MethodError(name, ..)))
                    if name.ends_with(".NameHasNoOwner") || name.ends_with(".ServiceUnknown"));
            if !stopped {
                cosmic_ext_log::debug!(
                    "app-search-failed",
                    "an app did not answer: {}",
                    if failed.is_err() {
                        "out of time"
                    } else {
                        "error"
                    }
                );
                resting.add(&app.id);
            }
            Vec::new()
        }
    }
}

/// Asks `app` to show the result.
pub async fn open(bus: Bus, app: &Searchable, id: &str, terms: &[String]) -> zbus::Result<()> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as u32);
    tokio::time::timeout(OPEN_LIMIT, async {
        let bus = bus.get().await?;
        call::<_, ()>(&bus, app, "ActivateResult", &(id, terms, seconds)).await
    })
    .await
    .map_err(|_| zbus::Error::Failure("out of time".into()))?
}

fn key(app: &str, id: &str) -> String {
    format!("app:{app}\n{id}")
}

/// The app and result ID a row's key names.
fn named_by(key: &str) -> Option<(&str, &str)> {
    key.strip_prefix("app:")?.split_once('\n')
}

/// Whether a result is already listed by Sextant itself: a file at the same place, or a file,
/// contact, event or window of the same name.
fn listed(results: &[Item], found: &Found) -> bool {
    let title = found.title.to_lowercase();
    results.iter().any(|row| {
        let same_kind = matches!(
            row.kind,
            Kind::File | Kind::Path | Kind::Contact | Kind::Event | Kind::Window
        );
        same_kind && row.title.to_lowercase() == title
            || paths::is_file_row(row)
                && (row.key == found.id
                    || crate::thumbnails::file_uri(Path::new(&row.key)) == found.id)
    })
}

/// Lists `app`'s answer. A result that names the path of a listed file takes that row's place,
/// and so its selection; those paths are returned. For the other results: with `held`, the row the selection stays on, nothing at or above it
/// moves: the rows go above the AI and web rows while it is above them, else at the end.
/// Without one they go above the AI and web rows.
pub fn place(
    results: &mut Vec<Item>,
    held: Option<usize>,
    app: &Searchable,
    found: Vec<Found>,
) -> Vec<String> {
    let mut before: Vec<&str> = Vec::new();
    for row in results.iter() {
        if let Kind::FromApp(name) = row.kind
            && !before.contains(&name)
        {
            before.push(name);
        }
    }
    // Scores keep apps in the order they were listed, when later rows are ranked.
    let top = 100_000 - 100 * before.len() as u32;
    let row = |n: usize, f: Found| Item {
        provider: ProviderId::AppSearch,
        key: key(&app.id, &f.id),
        title: f.title,
        subtitle: f.description,
        icon: f.icon,
        score: top - n as u32,
        kind: Kind::FromApp(app.name),
        date: None,
    };
    let mut taken = Vec::new();
    let mut after_taken = 0;
    let mut rows = Vec::new();
    for (n, f) in found.into_iter().enumerate() {
        let file = f.path.as_deref().and_then(|path| {
            results
                .iter()
                .position(|r| paths::is_file_row(r) && r.key == path)
        });
        if let Some(at) = file {
            taken.push(results[at].key.clone());
            results[at] = row(n, f);
            after_taken = after_taken.max(at + 1);
        } else if !listed(results, &f) {
            rows.push(row(n, f));
        }
    }
    let last = |k: Kind| matches!(k, Kind::Ask | Kind::Web);
    // Beside the rows that took a file's place, while that moves nothing up to the selection.
    let beside = after_taken > 0 && held.is_none_or(|i| after_taken > i);
    let on_last = held
        .and_then(|i| results.get(i))
        .is_some_and(|i| last(i.kind));
    let at = if beside {
        after_taken
    } else if on_last {
        results.len()
    } else {
        let from = held.map_or(0, |i| i + 1);
        results
            .iter()
            .enumerate()
            .position(|(i, row)| i >= from && last(row.kind))
            .unwrap_or(results.len())
    };
    results.splice(at..at, rows);
    taken
}

/// What Enter and the preview pane do with these rows; [`search`] finds them.
pub struct Rows;

impl Provider for Rows {
    fn id(&self) -> ProviderId {
        ProviderId::AppSearch
    }

    fn query(&mut self, _: &str) -> Vec<Item> {
        Vec::new()
    }

    fn activate(&self, item: &Item) -> Outcome {
        match named_by(&item.key) {
            Some((app, id)) => Outcome::InApp {
                app: app.to_string(),
                id: id.to_string(),
            },
            None => Outcome::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct App {
        ids: &'static [&'static str],
        hangs: bool,
    }

    #[zbus::interface(name = "org.gnome.Shell.SearchProvider2")]
    impl App {
        async fn get_initial_result_set(&self, _terms: Vec<String>) -> Vec<String> {
            if self.hangs {
                std::future::pending::<()>().await;
            }
            self.ids.iter().map(|i| i.to_string()).collect()
        }

        fn get_result_metas(&self, ids: Vec<String>) -> Vec<HashMap<String, Value<'static>>> {
            ids.into_iter()
                .map(|id| {
                    let name = Value::from(format!("title {id}"));
                    HashMap::from([("id".into(), Value::from(id)), ("name".into(), name)])
                })
                .collect()
        }
    }

    fn declared(n: &str) -> Searchable {
        Searchable {
            bus: format!("org.test.{n}"),
            ..parse("[Shell Search Provider]\nDesktopId=a\nBusName=a.b\nObjectPath=/a\nVersion=2")
                .map(|mut a| {
                    a.id = n.to_string();
                    a
                })
                .unwrap()
        }
    }

    #[tokio::test]
    async fn a_hanging_or_crashed_app_blocks_nothing_and_is_left_alone() {
        let private = crate::ai::private_bus::PrivateBus::empty();
        let connect = || zbus::connection::Builder::address(private.address.as_str()).unwrap();
        let mut services = Vec::new();
        for (name, hangs) in [("good", false), ("hangs", true)] {
            let app = App { ids: &["1"], hangs };
            let service = connect().name(format!("org.test.{name}")).unwrap();
            let service = service.serve_at("/a", app).unwrap();
            services.push(service.build().await.unwrap());
        }
        let bus = Bus::default();
        bus.0.set(connect().build().await.unwrap()).unwrap();
        let resting = Resting::default();
        let apps = ["good", "hangs", "gone"].map(declared);
        let terms = ["abc".to_string()];
        let ask = |n: usize| search(bus.clone(), &apps[n], &terms, &resting);
        let started = Instant::now();
        let (good, hangs, gone) = tokio::join!(ask(0), ask(1), ask(2));
        assert!(started.elapsed() < LIMIT + Duration::from_secs(1));
        assert_eq!(good.len(), 1);
        assert!(hangs.is_empty() && gone.is_empty());
        assert_eq!(
            ["good", "hangs", "gone"].map(|a| resting.is(a)),
            [false, true, true]
        );
    }

    #[test]
    fn a_broken_ini_is_skipped_and_the_others_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let providers = dir.path().join("gnome-shell/search-providers");
        let entries = dir.path().join("applications");
        std::fs::create_dir_all(&providers).unwrap();
        std::fs::create_dir_all(&entries).unwrap();
        let ini = "[Shell Search Provider]\nDesktopId=org.test.Good.desktop\n\
                   BusName=org.test.Good\nObjectPath=/a\nVersion=2\n";
        std::fs::write(providers.join("b.ini"), ini).unwrap();
        std::fs::write(providers.join("a.ini"), b"\xff\xfe[").unwrap();
        std::fs::write(providers.join("c.ini"), ini.replace("/a", "not a path")).unwrap();
        std::fs::write(
            entries.join("org.test.Good.desktop"),
            "[Desktop Entry]\nType=Application\nName=Good\nExec=good\n",
        )
        .unwrap();
        let found = discover(&[dir.path().to_path_buf()], &[entries], &[]);
        assert_eq!(found.iter().map(|a| a.name).collect::<Vec<_>>(), ["Good"]);
    }
}
