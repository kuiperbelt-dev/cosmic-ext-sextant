//! Files and folders by name, in the user's home.
//!
//! A background thread at idle CPU and I/O priority keeps an in-memory
//! [`Index`] of home, rescanned when the launcher opens and the index is a few
//! minutes old. Until the first scan finishes, searches ask `plocate` instead.
//! Searching runs on a worker thread, never on the UI thread: rows arrive after
//! the instant ones and go below them, so the top of the list never jumps,
//! except over instant rows that match only by typo.

pub mod index;
pub mod recent;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

use chrono::{Datelike, NaiveDate};

use cosmic::widget::icon;
use tokio::sync::oneshot;

use super::{Item, Kind, Outcome, Provider, ProviderId};
use crate::ipc::log;
use index::{Hit, Index, class, fold};

/// Rows a file search adds at most.
pub const LIMIT: usize = 20;
/// Matches whose change time is read, to put the newest first; more are not counted either.
pub const DATED: usize = 2000;
/// A rescan starts when the launcher opens and the index is older than this.
const STALE: Duration = Duration::from_secs(5 * 60);
/// And at the latest after this long, open or not.
const MAX_AGE: Duration = Duration::from_secs(30 * 60);

type Shared = Arc<RwLock<Option<Arc<Index>>>>;

struct Request {
    query: String,
    reply: oneshot::Sender<Vec<Item>>,
}

/// The file provider. Its synchronous [`Provider::query`] returns nothing;
/// [`Files::search`] answers on the worker.
#[derive(Clone)]
pub struct Files {
    requests: Sender<Request>,
    kick: Sender<()>,
    /// Empty-query requests, answered on their own thread: reading the list
    /// stats files, which must never hold up a typed search.
    recent_requests: Sender<oneshot::Sender<Vec<Item>>>,
    /// The recent-file rows from the last time the worker read the list, so a
    /// show has rows to draw before the worker answers.
    recent: Arc<Mutex<Vec<Recent>>>,
    /// How many files matched the last search answered, at most [`DATED`].
    found: Arc<AtomicUsize>,
}

/// The kind of result a file is, for its icon and its `kind:` filter.
/// A recent file's row, and whether it is one nobody looks for again.
#[derive(Debug, Clone)]
pub struct Recent {
    pub item: Item,
    pub clutter: bool,
}

/// Recent files read, enough to fill the list after some are left out.
const CANDIDATES: usize = 80;

pub fn icon_name(name: &str, dir: bool) -> &'static str {
    if dir {
        return "folder";
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "heic" | "avif" | "bmp" | "tif"
        | "tiff" => "image-x-generic",
        "mp4" | "mkv" | "mov" | "webm" | "avi" => "video-x-generic",
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" => "audio-x-generic",
        "pdf" => "application-pdf",
        "odt" | "doc" | "docx" | "rtf" => "x-office-document",
        "ods" | "xls" | "xlsx" | "csv" => "x-office-spreadsheet",
        "odp" | "ppt" | "pptx" | "key" => "x-office-presentation",
        "zip" | "tar" | "gz" | "xz" | "zst" | "7z" | "rar" | "bz2" => "package-x-generic",
        "ttf" | "otf" | "woff" | "woff2" => "font-x-generic",
        "html" | "htm" => "text-html",
        "rs" | "py" | "c" | "h" | "cpp" | "js" | "ts" | "go" | "java" | "sh" | "rb" | "kt"
        | "swift" | "lua" => "text-x-script",
        _ => "text-x-generic",
    }
}

/// `~/Documents/Taxes` for a path under home, the path itself otherwise.
pub fn display_dir(path: &Path, home: &Path) -> String {
    let parent = path.parent().unwrap_or(path);
    match parent.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => parent.display().to_string(),
    }
}

/// The [`LIMIT`] rows to list: among equally good matches, the last changed first. Matches
/// by typo keep their order.
fn newest_first(
    query: &str,
    hits: Vec<Hit>,
    modified: impl Fn(&Path) -> Option<SystemTime>,
) -> Vec<Hit> {
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    let mut dated = Vec::with_capacity(hits.len());
    for hit in hits {
        let name = fold(&hit.name);
        if !words.iter().all(|w| name.contains(w.as_str())) {
            dated.push((0, None, hit));
            continue;
        }
        let class = class(name.as_bytes(), hit.dir, &words);
        dated.push((class, modified(&hit.path), hit));
    }
    // Stable, so matches of one class and time, and typo matches, stay as they came.
    dated.sort_by_key(|d| std::cmp::Reverse((d.0, d.1)));
    dated
        .into_iter()
        .take(LIMIT)
        .enumerate()
        .map(|(i, (class, _, mut hit))| {
            // The list sorts by score: the class, less the place within it.
            if class > 0 {
                hit.score = class - i as u32;
            }
            hit
        })
        .collect()
}

/// A change time as a file row shows it.
fn date_label(changed: NaiveDate, today: NaiveDate) -> String {
    match (today - changed).num_days() {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ if changed.year() == today.year() => changed.format("%b %-d").to_string(),
        _ => changed.format("%b %-d, %Y").to_string(),
    }
}

fn row_date(path: &Path) -> Option<String> {
    let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    let changed = chrono::DateTime::<chrono::Local>::from(changed).date_naive();
    Some(date_label(changed, chrono::Local::now().date_naive()))
}

fn item(hit: Hit, home: &Path) -> Item {
    Item {
        provider: ProviderId::Files,
        key: hit.path.to_string_lossy().into_owned(),
        subtitle: Some(display_dir(&hit.path, home)),
        icon: Some(
            icon::from_name(icon_name(&hit.name, hit.dir))
                .size(32)
                .handle(),
        ),
        title: hit.name,
        score: hit.score,
        kind: Kind::File,
        date: None,
    }
}

fn path_of(row: &Item) -> PathBuf {
    PathBuf::from(&row.key)
}

/// How often the list of recent files is looked at for a change.
const RECENT_CHECK: std::time::Duration = std::time::Duration::from_secs(3);

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

impl Files {
    /// Starts the scanner and the search worker for `root`.
    pub fn start(root: PathBuf) -> Files {
        Files::start_with(root, Box::new(read_recent))
    }

    /// [`Files::start`] with `read_recent` producing the empty-query rows.
    fn start_with(root: PathBuf, read_recent: Box<dyn Fn() -> Vec<Recent> + Send>) -> Files {
        let shared: Shared = Arc::new(RwLock::new(None));
        let (kick, kicks) = channel();
        let (requests, incoming) = channel();
        {
            let shared = shared.clone();
            let root = root.clone();
            std::thread::Builder::new()
                .name("sextant-files-scan".into())
                .spawn(move || scan_loop(root, shared, kicks))
                .expect("spawn the file scanner");
        }
        let found = Arc::new(AtomicUsize::new(0));
        let counted = found.clone();
        std::thread::Builder::new()
            .name("sextant-files-search".into())
            .spawn(move || search_loop(root, shared, incoming, counted))
            .expect("spawn the file search");
        let recent = Arc::new(Mutex::new(Vec::new()));
        let (recent_requests, recent_incoming) = channel();
        {
            let recent = recent.clone();
            std::thread::Builder::new()
                .name("sextant-files-recent".into())
                .spawn(move || recent_loop(read_recent, recent, recent_incoming))
                .expect("spawn the recent files reader");
        }
        Files {
            requests,
            kick,
            recent_requests,
            recent,
            found,
        }
    }

    /// Searches on the worker. A newer search supersedes one still queued, whose
    /// receiver then resolves to an error. An empty query lists the recently
    /// used files instead.
    pub fn search(&self, query: &str) -> oneshot::Receiver<Vec<Item>> {
        let (reply, rx) = oneshot::channel();
        if query.trim().is_empty() {
            let _ = self.recent_requests.send(reply);
            return rx;
        }
        let _ = self.requests.send(Request {
            query: query.to_string(),
            reply,
        });
        rx
    }

    /// How many files matched the last search answered.
    pub fn found(&self) -> usize {
        self.found.load(Ordering::Relaxed)
    }

    /// The recent-file rows as the worker last read them; empty until it has.
    pub fn recent(&self) -> Vec<Recent> {
        self.recent.lock().unwrap().clone()
    }

    /// The launcher opened: rescan if the index is stale.
    pub fn opened(&self) {
        let _ = self.kick.send(());
    }
}

/// Lowers this thread to idle CPU and I/O priority.
fn idle_priority() {
    // SAFETY: plain syscalls on the calling thread's own id.
    unsafe {
        let tid = libc::gettid();
        libc::setpriority(libc::PRIO_PROCESS, tid as libc::id_t, 19);
        const IOPRIO_WHO_PROCESS: libc::c_long = 1;
        const IOPRIO_CLASS_IDLE: libc::c_long = 3;
        libc::syscall(
            libc::SYS_ioprio_set,
            IOPRIO_WHO_PROCESS,
            tid as libc::c_long,
            IOPRIO_CLASS_IDLE << 13,
        );
    }
}

fn scan_loop(root: PathBuf, shared: Shared, kicks: Receiver<()>) {
    idle_priority();
    loop {
        let started = Instant::now();
        let ix = Index::scan(&root);
        log(&format!(
            "indexed {} files and folders in {:.1} s",
            ix.len(),
            started.elapsed().as_secs_f64()
        ));
        *shared.write().unwrap() = Some(Arc::new(ix));
        let scanned = Instant::now();
        loop {
            match kicks.recv_timeout(MAX_AGE.saturating_sub(scanned.elapsed())) {
                Ok(()) if scanned.elapsed() < STALE => continue,
                Ok(()) | Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

fn search_loop(
    root: PathBuf,
    shared: Shared,
    incoming: Receiver<Request>,
    found: Arc<AtomicUsize>,
) {
    while let Ok(mut req) = incoming.recv() {
        // Only the newest query matters; older ones are dropped unanswered.
        while let Ok(newer) = incoming.try_recv() {
            req = newer;
        }
        if req.reply.is_closed() {
            continue;
        }
        let ix = shared.read().unwrap().clone();
        let hits = match ix {
            Some(ix) => ix.search(&req.query, DATED),
            None => plocate(&req.query, &root),
        };
        // Stored before the rows go out, so the two arrive together.
        found.store(hits.len(), Ordering::Relaxed);
        let hits = newest_first(&req.query, hits, |p| {
            std::fs::metadata(p).and_then(|m| m.modified()).ok()
        });
        let home = home();
        let rows = hits.into_iter().map(|h| {
            let date = row_date(&h.path);
            Item {
                date,
                ..item(h, &home)
            }
        });
        let _ = req.reply.send(rows.collect());
    }
}

/// Reads the list at start, for each request and whenever it has changed since; the
/// newest request is answered and older ones dropped. `saved` keeps the last read, so
/// that a show has the list at once.
fn recent_loop(
    read: Box<dyn Fn() -> Vec<Recent> + Send>,
    saved: Arc<Mutex<Vec<Recent>>>,
    incoming: Receiver<oneshot::Sender<Vec<Item>>>,
) {
    let changed = || {
        recent::list_path()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok())
    };
    let mut at = changed();
    *saved.lock().unwrap() = read();
    loop {
        match incoming.recv_timeout(RECENT_CHECK) {
            Ok(mut reply) => {
                while let Ok(newer) = incoming.try_recv() {
                    reply = newer;
                }
                at = changed();
                let rows = read();
                let items = rows.iter().map(|r| r.item.clone()).collect();
                *saved.lock().unwrap() = rows;
                let _ = reply.send(items);
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = changed();
                if now != at {
                    at = now;
                    *saved.lock().unwrap() = read();
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// The recent-file rows from the user's own list.
fn read_recent() -> Vec<Recent> {
    let Some(list) = recent::list_path() else {
        return Vec::new();
    };
    let mountinfo = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    recent_items(&list, &home(), &recent::remote_mounts(&mountinfo))
}

/// The rows for an empty query: recently used files, newest first, as
/// file rows whose score falls with age by more than frecency can add, so
/// their order is the list's order.
/// Files under `remote` mounts are listed without a stat.
fn recent_items(list: &Path, home: &Path, remote: &[PathBuf]) -> Vec<Recent> {
    let entries = recent::parse(&recent::read(list));
    let temps = recent::temp_folders();
    let found = recent::existing(&entries, CANDIDATES, |p| {
        if recent::under_any(p, remote) {
            return Some(false);
        }
        std::fs::metadata(p).ok().map(|m| m.is_dir())
    });
    let count = found.len() as u32;
    found
        .into_iter()
        .enumerate()
        .filter_map(|(i, (path, dir))| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let score = (count - i as u32) * crate::frecency::MAX_BOOST_STEP;
            // A network file is not looked at, so it has no date.
            let date = (!recent::under_any(&path, remote))
                .then(|| row_date(&path))
                .flatten();
            let row = item(
                Hit {
                    score,
                    path,
                    name,
                    dir,
                },
                home,
            );
            // A network folder is not looked into.
            let clutter = recent::clutter(&path_of(&row), &temps, |d| {
                !recent::under_any(d, remote) && recent::is_project(d)
            });
            Some(Recent {
                item: Item { date, ..row },
                clutter,
            })
        })
        .collect()
}

/// Asks the system `plocate` database (readable only through its setgid
/// binary), keeping visible paths under `root` whose name holds every word.
fn plocate(query: &str, root: &Path) -> Vec<Hit> {
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let Ok(out) = std::process::Command::new("plocate")
        .args(["-i", "-l", "2000", "--"])
        // As typed: plocate matches accents as they are written.
        .args(query.split_whitespace())
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    plocate_hits(&text, root, &words, |p| p.is_dir())
}

fn plocate_hits(
    text: &str,
    root: &Path,
    words: &[String],
    is_dir: impl Fn(&Path) -> bool,
) -> Vec<Hit> {
    let mut hits: Vec<Hit> = text
        .lines()
        .filter_map(|line| {
            let path = Path::new(line);
            let rest = path.strip_prefix(root).ok()?;
            if rest
                .components()
                .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
            {
                return None;
            }
            let name = path.file_name()?.to_str()?;
            let folded = fold(name);
            if !words.iter().all(|w| folded.contains(w.as_str())) {
                return None;
            }
            let dir = is_dir(path);
            let depth = rest.components().count().saturating_sub(1) as u32;
            Some(Hit {
                score: index::score(folded.as_bytes(), dir, depth, words),
                path: path.to_path_buf(),
                name: name.to_string(),
                dir,
            })
        })
        .collect();
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.path.cmp(&b.path)));
    hits.truncate(LIMIT);
    hits
}

impl Provider for Files {
    fn id(&self) -> ProviderId {
        ProviderId::Files
    }

    fn query(&mut self, _query: &str) -> Vec<Item> {
        Vec::new()
    }

    fn activate(&self, item: &Item) -> Outcome {
        Outcome::Spawn(vec!["xdg-open".into(), item.key.clone()])
    }
}

/// Ctrl-Enter on a file: its folder, with the file selected where the file
/// manager supports it.
pub fn reveal(item: &Item) -> Outcome {
    let parent = Path::new(&item.key).parent().unwrap_or(Path::new("/"));
    Outcome::Spawn(vec![
        "xdg-open".into(),
        parent.to_string_lossy().into_owned(),
    ])
}

/// A file's size, or that it is a folder, and how long ago it changed, for
/// the pane. Reads the disk: call it off the UI thread.
pub fn metadata_facts(path: &Path) -> Vec<(String, String)> {
    let Ok(meta) = std::fs::metadata(path) else {
        return Vec::new();
    };
    let mut facts = vec![if meta.is_dir() {
        ("Kind".to_string(), "Folder".to_string())
    } else {
        (
            "Size".to_string(),
            crate::clipboard::format_bytes(meta.len()),
        )
    }];
    // The same words as the date in the file's row.
    if let Some(changed) = row_date(path) {
        facts.push(("Modified".to_string(), changed));
    }
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_changed_of_equal_matches_comes_first() {
        let hit = |name: &str, score: u32| Hit {
            path: PathBuf::from("/h").join(name),
            name: name.to_string(),
            dir: false,
            score,
        };
        let at = |secs| SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        // Longer names score lower, as the index orders them.
        let hits = vec![
            hit("Garden plan v1.odt", 1390),
            hit("Garden plan FINAL.odt", 1388),
            hit("Garden plan FINAL (2).odt", 1383),
            hit("Old garden plan.odt", 990),
        ];
        let got = newest_first("garden plan", hits, |p| {
            Some(at(match p.file_name()?.to_str()? {
                "Garden plan v1.odt" => 10,
                "Garden plan FINAL.odt" => 20,
                "Garden plan FINAL (2).odt" => 30,
                _ => 99,
            }))
        });
        let names: Vec<&str> = got.iter().map(|h| h.name.as_str()).collect();
        // The one that only contains the words is a weaker match, however new.
        assert_eq!(
            names,
            [
                "Garden plan FINAL (2).odt",
                "Garden plan FINAL.odt",
                "Garden plan v1.odt",
                "Old garden plan.odt"
            ]
        );
        assert!(got.windows(2).all(|w| w[0].score > w[1].score));
    }

    #[test]
    fn a_row_date_is_a_word_for_the_last_two_days_and_a_date_before() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let today = day(2026, 12, 27);
        assert_eq!(date_label(day(2026, 12, 27), today), "Today");
        assert_eq!(date_label(day(2026, 12, 26), today), "Yesterday");
        assert_eq!(date_label(day(2026, 12, 3), today), "Dec 3");
        assert_eq!(date_label(day(2025, 5, 17), today), "May 17, 2025");
    }

    #[test]
    fn the_pane_gets_a_file_size_or_says_folder_and_how_old() {
        let dir = std::env::temp_dir().join(format!("sextant-meta-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("five.txt");
        std::fs::write(&file, "hello").unwrap();
        let folder = std::fs::File::open(&dir).unwrap();
        // Noon UTC, the same day in every zone near it.
        let then = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_747_483_200);
        folder.set_modified(then).unwrap();
        let facts = metadata_facts(&file);
        let dir_facts = metadata_facts(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let pair = |l: &str, v: &str| (l.to_string(), v.to_string());
        assert_eq!(facts, [pair("Size", "5 B"), pair("Modified", "Today")]);
        assert_eq!(
            dir_facts,
            [pair("Kind", "Folder"), pair("Modified", "May 17, 2025")]
        );
        assert!(metadata_facts(&dir).is_empty());
    }

    #[test]
    fn an_empty_query_lists_existing_recent_files_newest_first() {
        let root = std::env::temp_dir().join(format!("sextant-recent-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Docs")).unwrap();
        for f in ["Docs/old.odt", "Docs/new.pdf", "mid.txt"] {
            std::fs::write(root.join(f), "").unwrap();
        }
        let uri = |f: &str| format!("file://{}/{f}", root.display());
        let xbel = format!(
            "<xbel>\n<bookmark href=\"{}\" modified=\"2026-01-01T00:00:00Z\"/>\n\
             <bookmark href=\"{}\" modified=\"2026-03-01T00:00:00Z\"/>\n\
             <bookmark href=\"{}\" modified=\"2026-04-01T00:00:00Z\"/>\n\
             <bookmark href=\"{}\" modified=\"2026-02-01T00:00:00Z\"/>\n</xbel>",
            uri("Docs/old.odt"),
            uri("Docs/new.pdf"),
            uri("deleted.txt"),
            uri("mid.txt"),
        );
        let list = root.join("recently-used.xbel");
        std::fs::write(&list, xbel).unwrap();
        let rows: Vec<Item> = recent_items(&list, &root, &[])
            .into_iter()
            .map(|r| r.item)
            .collect();
        std::fs::remove_dir_all(&root).unwrap();
        let titles: Vec<_> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["new.pdf", "mid.txt", "old.odt"]);
        assert!(rows.iter().all(|r| r.kind == Kind::File));
        assert_eq!(rows[0].subtitle.as_deref(), Some("~/Docs"));
        assert_eq!(rows[1].subtitle.as_deref(), Some("~"));
        // Frecency adds at most 600; each step down is more than that.
        assert!(rows.windows(2).all(|w| w[0].score >= w[1].score + 601));
    }

    fn listed(key: &str) -> Recent {
        Recent {
            item: recent_row(key),
            clutter: false,
        }
    }

    fn recent_row(key: &str) -> Item {
        Item {
            provider: ProviderId::Files,
            key: key.to_string(),
            title: key.to_string(),
            subtitle: None,
            icon: None,
            score: 1,
            kind: Kind::File,
            date: None,
        }
    }

    #[test]
    fn a_blocked_recent_read_never_holds_up_a_typed_search() {
        let root = std::env::temp_dir().join(format!("sextant-blocked-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("quarterly-walrus.ods"), "").unwrap();
        let (release, gate) = channel::<()>();
        let gate = Mutex::new(gate);
        let reads = Arc::new(Mutex::new(0));
        let counted = reads.clone();
        // The first read (at start) returns; every later one hangs like a stat on a dead share.
        let files = Files::start_with(
            root.clone(),
            Box::new(move || {
                let mut n = counted.lock().unwrap();
                *n += 1;
                if *n == 1 {
                    return vec![listed("/first")];
                }
                drop(n);
                let _ = gate.lock().unwrap().recv();
                vec![listed("/later")]
            }),
        );
        let blocked = files.search("");
        let deadline = Instant::now() + Duration::from_secs(10);
        let found = loop {
            let got = files.search("walrus").blocking_recv().unwrap_or_default();
            if !got.is_empty() || Instant::now() > deadline {
                break got;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(found.len(), 1);
        // The saved rows are the start-time read until the blocked one returns.
        assert_eq!(files.recent()[0].item.key, "/first");
        release.send(()).unwrap();
        let rows = blocked.blocking_recv().unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(rows[0].key, "/later");
        assert_eq!(files.recent()[0].item.key, "/later");
    }

    #[test]
    fn an_empty_search_returns_the_recent_rows_and_a_typed_one_does_not() {
        let root = std::env::temp_dir().join(format!("sextant-empty-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let files = Files::start_with(
            root.clone(),
            Box::new(|| vec![listed("/r1"), listed("/r2")]),
        );
        let empty: Vec<_> = files.search("  ").blocking_recv().unwrap();
        let typed = files.search("zzzqqq").blocking_recv().unwrap_or_default();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(empty.len(), 2);
        assert!(typed.is_empty());
    }

    #[test]
    fn recent_files_under_a_remote_mount_are_listed_without_a_stat() {
        let root = std::env::temp_dir().join(format!("sextant-remote-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let list = root.join("recently-used.xbel");
        // Neither file exists; only the one under the "remote" mount is kept.
        let xbel = format!(
            "<xbel><bookmark href=\"file://{0}/share/doc.txt\" modified=\"2026-01-02T00:00:00Z\"/>\
             <bookmark href=\"file://{0}/local/gone.txt\" modified=\"2026-01-01T00:00:00Z\"/></xbel>",
            root.display()
        );
        std::fs::write(&list, xbel).unwrap();
        let found = recent_items(&list, &root, &[root.join("share")]);
        let rows: Vec<Item> = found.into_iter().map(|r| r.item).collect();
        std::fs::remove_dir_all(&root).unwrap();
        let titles: Vec<_> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["doc.txt"]);
    }

    #[test]
    fn icons_follow_the_extension() {
        assert_eq!(icon_name("Taxes", true), "folder");
        assert_eq!(icon_name("IMG_0042.JPG", false), "image-x-generic");
        assert_eq!(icon_name("report.pdf", false), "application-pdf");
        assert_eq!(icon_name("README", false), "text-x-generic");
    }

    #[test]
    fn the_folder_is_shown_relative_to_home() {
        let home = Path::new("/home/p");
        assert_eq!(
            display_dir(Path::new("/home/p/Documents/Taxes/a.pdf"), home),
            "~/Documents/Taxes"
        );
        assert_eq!(display_dir(Path::new("/home/p/a.pdf"), home), "~");
        assert_eq!(
            display_dir(Path::new("/media/usb/a.pdf"), home),
            "/media/usb"
        );
    }

    #[test]
    fn plocate_output_is_limited_to_visible_names_under_home_that_hold_every_word() {
        let out = "/home/p/Documents/Trip Report.odt\n\
                   /home/p/.cache/trip report.bin\n\
                   /home/p/trip/notes/report.txt\n\
                   /usr/share/doc/trip-report\n\
                   /home/p/Reports/trip\n";
        let words = vec!["trip".to_string(), "report".to_string()];
        let hits = plocate_hits(out, Path::new("/home/p"), &words, |_| false);
        let paths: Vec<_> = hits.iter().map(|h| h.path.to_str().unwrap()).collect();
        assert_eq!(paths, ["/home/p/Documents/Trip Report.odt"]);
    }

    #[test]
    fn a_search_reaches_the_worker_and_answers() {
        let root = std::env::temp_dir().join(format!("sextant-files-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Docs")).unwrap();
        std::fs::write(root.join("Docs/quarterly-zebra.ods"), "").unwrap();
        let files = Files::start(root.clone());
        let deadline = Instant::now() + Duration::from_secs(10);
        let found = loop {
            let got = files.search("zebra").blocking_recv().unwrap_or_default();
            if !got.is_empty() || Instant::now() > deadline {
                break got;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "quarterly-zebra.ods");
        assert_eq!(found[0].kind, Kind::File);
        let parent = Path::new(&found[0].key).parent().unwrap().to_path_buf();
        assert_eq!(parent, root.join("Docs"));
    }
}
