//! Commands in two steps: "Kill…", then "Which app?". A command is an entry of [`COMMANDS`]
//! with its own file; the app knows only [`Step`]. "Open with…" is a step too, opened from a
//! file rather than from a command's row.
//!
//! What is typed in a step is private: it goes to no other provider, and neither the earlier
//! searches, the picks nor the log keep it.

mod note;
pub mod open_with;
mod remind;
mod sound;
mod stop;

use std::any::Any;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use cosmic::widget::icon;

use crate::engine::Engine;
use crate::fuzzy::{Fuzzy, is_typo};
use crate::layout::Enter;
use crate::providers::programs;
use crate::providers::{Extra, Item, Kind, Outcome, Provider, ProviderId};

/// A command: its row, and the step its row opens.
pub struct Def {
    pub id: &'static str,
    title: fn() -> String,
    /// Other names it is found by, separated by commas.
    keywords: fn() -> String,
    icon: &'static str,
    /// Whether what it drives is there. May start programs: call it off the UI thread.
    probe: fn() -> bool,
    /// Whether text typed in the step and not saved comes back when it is opened again.
    pub keeps: bool,
    one_line: Option<OneLine>,
    pub open: fn(&Context) -> Box<dyn Step>,
}

/// A command typed with its text in one line, as "note buy milk".
struct OneLine {
    /// The words that start such a line, separated by commas.
    words: fn() -> String,
    /// Words after which the line lists its own row and nothing else. The other words
    /// also list what matches the whole line.
    alone: fn() -> String,
    /// The one row listed for the text, which the command's step acts on.
    row: fn(&str) -> Item,
}

const COMMANDS: &[Def] = &[
    stop::KILL,
    stop::QUIT,
    remind::COMMAND,
    note::COMMAND,
    sound::COMMAND,
];

/// What a step is made from.
#[derive(Clone)]
pub struct Context {
    pub programs: programs::Reader,
}

/// Where the rows of a step take their height from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Height {
    /// The search the step was opened from, so the panel stays as it was.
    Search,
    /// As tall as the list goes, for rows that narrow while typing.
    Full,
    /// What the step lists.
    Rows,
}

/// What a step's rows need from elsewhere.
pub struct Work {
    /// How long typing has to rest first. With a wait, the job is dropped when more is typed.
    pub rest: Duration,
    /// Runs off the UI thread; its result goes to [`Step::found`].
    pub job: Box<dyn FnOnce() -> Found + Send>,
}

pub type Found = Box<dyn Any + Send>;

pub trait Step {
    /// The gray words in the empty field.
    fn question(&self) -> String;
    /// The line under the field; `found` is false when no row is listed.
    fn line(&self, found: bool) -> String;
    fn height(&self) -> Height {
        Height::Rows
    }
    /// The rows for what is typed, from what is at hand. Runs on the UI thread.
    fn rows(&mut self, typed: &str, engine: &mut Engine) -> Vec<Item>;
    fn work(&mut self, _typed: &str) -> Option<Work> {
        None
    }
    fn found(&mut self, _found: Found) {}
    /// What Enter does with `item`.
    fn enter(&mut self, item: &Item, typed: &str, engine: &mut Engine) -> Outcome;
    /// Whether Enter adds the search the step was opened from to the earlier searches.
    fn keeps_search(&self) -> bool {
        false
    }
}

/// A search as it was shown.
pub struct Search {
    pub query: String,
    pub results: Vec<Item>,
    pub selected: usize,
    pub moved: bool,
}

/// A program that does what Enter asked for, and is waited for.
#[derive(Clone, PartialEq, Eq)]
pub struct Job {
    argv: Vec<String>,
    /// Written to its standard input.
    input: Option<String>,
    /// Shown while it runs.
    pub doing: String,
    /// Said when it fails.
    pub failed: String,
    /// Said when it does not answer in time.
    late: String,
}

/// Without the words typed, which the arguments and the input hold.
impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Job")
    }
}

/// How long a program has to answer.
pub const ANSWER_IN: Duration = Duration::from_secs(5);

impl Job {
    /// Runs the program; the words to show when it did not succeed. One that is late is left
    /// running, since it may still do what it was asked.
    pub fn run(&self, limit: Duration) -> Result<(), String> {
        let mut command = Command::new(&self.argv[0]);
        command.args(&self.argv[1..]).stdout(Stdio::null());
        match ran(&mut command, self.input.as_deref(), limit) {
            Ok(_) => Ok(()),
            Err(None) => Err(self.failed.clone()),
            Err(Some(mut child)) => {
                std::thread::spawn(move || child.wait());
                Err(self.late.clone())
            }
        }
    }
}

/// Runs `command` for at most `limit`, `input` on its standard input. What it printed when
/// it succeeded; on an error, the program if it is still running.
fn ran(
    command: &mut Command,
    input: Option<&str>,
    limit: Duration,
) -> Result<String, Option<Child>> {
    let stdin = input.map_or_else(Stdio::null, |_| Stdio::piped());
    let mut child = command
        .stdin(stdin)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| None)?;
    if let Some((mut pipe, input)) = child.stdin.take().zip(input) {
        // A program that ends without reading says so with its exit status.
        let _ = pipe.write_all(input.as_bytes());
    }
    // Read beside the wait: a long answer would fill the pipe and stop the program.
    let reader = child.stdout.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut pipe, &mut text).map(|_| text)
        })
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let printed = reader.and_then(|r| r.join().ok()?.ok());
                return Ok(printed.unwrap_or_default());
            }
            Ok(None) if started.elapsed() < limit => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => return Err(Some(child)),
            _ => return Err(None),
        }
    }
}

/// What `argv` prints, when it succeeds within [`ANSWER_IN`].
fn output(argv: &[&str]) -> Option<String> {
    let mut command = Command::new(argv[0]);
    command
        .args(&argv[1..])
        .env("LC_ALL", "C.UTF-8")
        .stdout(Stdio::piped());
    ran(&mut command, None, ANSWER_IN)
        .map_err(|late| late.map(|mut child| child.kill().and_then(|_| child.wait())))
        .ok()
}

/// The commands whose probe succeeded when it last ran; none before the first answer.
static AVAILABLE: Mutex<Option<Vec<&'static str>>> = Mutex::new(None);

/// The icons of the commands' rows. Looking one up reads the theme's folders, so
/// [`probe`] does it.
static ICONS: OnceLock<Vec<(&'static str, icon::Handle)>> = OnceLock::new();

/// Marks the sound output in use.
const CURRENT_ICON: &str = "object-select-symbolic";

fn picture(name: &str) -> Option<icon::Handle> {
    let found = ICONS.get()?.iter().find(|(n, _)| *n == name);
    found.map(|(_, handle)| handle.clone())
}

/// Looks for what each command drives, and for the icons. Blocking.
pub fn probe() {
    ICONS.get_or_init(|| {
        let names = COMMANDS.iter().map(|c| c.icon).chain([CURRENT_ICON]);
        names
            .map(|name| (name, icon::from_name(name).size(32).handle()))
            .collect()
    });
    let found: Vec<_> = COMMANDS
        .iter()
        .filter(|c| (c.probe)())
        .map(|c| c.id)
        .collect();
    if let Ok(mut available) = AVAILABLE.lock() {
        *available = Some(found);
    }
}

/// Whether what `def` drives is there; none while that is not yet known.
fn there(def: &Def) -> Option<bool> {
    let available = AVAILABLE.lock().ok()?;
    available.as_ref().map(|a| a.contains(&def.id))
}

fn available(def: &Def) -> bool {
    there(def) == Some(true)
}

const KEY: &str = "step:";

/// The command with this id, while what it drives is there.
pub fn command(id: &str) -> Option<&'static Def> {
    COMMANDS.iter().find(|c| c.id == id && available(c))
}

/// The keys of the commands' rows, in their order.
pub fn keys() -> impl Iterator<Item = String> {
    COMMANDS.iter().map(|c| format!("{KEY}{}", c.id))
}

fn listed(words: &str) -> impl Iterator<Item = &str> {
    words.split(',').map(str::trim).filter(|w| !w.is_empty())
}

/// The command and the text of a line such as "note buy milk", and whether the line is the
/// command's alone. Before the probe answers, every command counts as there: a line meant
/// to be saved goes nowhere else meanwhile.
pub fn one_line(query: &str) -> Option<(&'static Def, &str, bool)> {
    let query = query.trim_start();
    let typed = query.trim_end().to_lowercase();
    let commands = COMMANDS.iter().filter(|c| there(c) != Some(false));
    commands.into_iter().find_map(|def| {
        let line = def.one_line.as_ref()?;
        let (alone, words) = ((line.alone)(), (line.words)());
        let all = || {
            let alone = listed(&alone).map(|w| (w, true));
            alone.chain(listed(&words).map(|w| (w, false)))
        };
        // Still typing the words themselves: "remind me" is no reminder called "me".
        if all().any(|(w, _)| w.to_lowercase().starts_with(&typed)) {
            return None;
        }
        let mut all: Vec<_> = all().collect();
        // "remind me x" is "x", not "me x" after "remind".
        all.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
        all.into_iter().find_map(|(word, only)| {
            let start = query.get(..word.len())?;
            let rest = &query[word.len()..];
            let text = rest.trim();
            let matches = start.to_lowercase() == word.to_lowercase()
                && rest.starts_with(char::is_whitespace)
                && !text.is_empty();
            matches.then_some((def, text, only))
        })
    })
}

/// Whether the query is one of the command's words and nothing else, so its row comes first.
fn claims(def: &Def, query: &str) -> bool {
    let typed = query.trim().to_lowercase();
    let mut words = vec![(def.keywords)()];
    if let Some(line) = &def.one_line {
        words.extend([(line.words)(), (line.alone)()]);
    }
    words
        .iter()
        .any(|list| listed(list).any(|w| w.to_lowercase() == typed))
}

/// A row of a step, which `enter` names the Enter of.
fn row(key: &str, title: String, subtitle: Option<String>, icon: &str, enter: Enter) -> Item {
    Item {
        provider: ProviderId::Steps,
        key: key.to_string(),
        title,
        subtitle,
        icon: picture(icon),
        score: 0,
        kind: Kind::StepRow,
        extra: Extra::Enter(enter),
    }
}

/// The score of a command the query names and nothing else.
const CLAIMED: u32 = u32::MAX / 2;

/// The commands' rows among the results.
#[derive(Default)]
pub struct Rows {
    fuzzy: Fuzzy,
}

fn command_row(def: &Def, score: u32) -> Item {
    Item {
        provider: ProviderId::Steps,
        key: format!("{KEY}{}", def.id),
        title: (def.title)(),
        subtitle: Some(word!("command-note")),
        icon: picture(def.icon),
        score,
        kind: Kind::Step,
        extra: Default::default(),
    }
}

impl Provider for Rows {
    fn id(&self) -> ProviderId {
        ProviderId::Steps
    }

    fn query(&mut self, query: &str) -> Vec<Item> {
        if let Some((def, text, _)) = one_line(query) {
            let line = def.one_line.iter().filter(|_| available(def));
            return line.map(|o| (o.row)(text)).collect();
        }
        let listed = COMMANDS.iter().filter(|c| available(c));
        // "?" lists them all.
        if query.trim() == "?" {
            return listed.map(|c| command_row(c, 0)).collect();
        }
        let Some(q) = self.fuzzy.prepare(query) else {
            return Vec::new();
        };
        listed
            .filter_map(|def| {
                if claims(def, query) {
                    return Some(command_row(def, CLAIMED));
                }
                let mut best = self.fuzzy.name_score(&q, &(def.title)());
                for word in (def.keywords)().split(',').map(str::trim) {
                    // Other names are matched as typed, without the typo allowance.
                    if word.to_lowercase().contains(q.lower()) {
                        best = best.max(self.fuzzy.score(&q, word));
                    }
                }
                // Ahead of an action that matches as well: "sound" is the output, then the
                // settings page. A typo match stays one.
                best.map(|score| command_row(def, score + u32::from(!is_typo(score))))
            })
            .collect()
    }

    fn activate(&self, item: &Item) -> Outcome {
        item.key
            .strip_prefix(KEY)
            .and_then(command)
            .map_or(Outcome::Nothing, |def| Outcome::Step(def.id))
    }

    fn row(&self, key: &str) -> Option<Item> {
        let def = command(key.strip_prefix(KEY)?)?;
        Some(command_row(def, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Mode, scope};

    #[test]
    fn a_note_typed_in_one_line_goes_to_no_other_provider() {
        use ProviderId::{Ai, AppSearch, Calendar, Contacts, Web, Windows};
        *AVAILABLE.lock().unwrap() = Some(vec!["note", "remind"]);
        for q in ["note buy milk", "remind me call anna", "Remind  call anna"] {
            let only = scope(q, Mode::All).0.unwrap();
            for other in [Web, Ai, AppSearch, Contacts, Calendar, Windows] {
                assert!(!only.contains(&other), "{q}");
            }
        }
        let only = scope("remind me call anna", Mode::All).0;
        assert_eq!(only, Some(&[ProviderId::Steps][..]));
        assert_eq!(one_line("remind me to call anna").unwrap().1, "call anna");
        let unfinished = ["remind me", "remind m", "remind me ", "remind me to"];
        for q in ["note", "note ", "notes today", "/file note x"]
            .into_iter()
            .chain(unfinished)
        {
            assert!(one_line(q).is_none(), "{q}");
        }
    }

    #[test]
    fn a_save_that_fails_or_never_answers_says_so() {
        let job = |argv: &[&str]| Job {
            argv: argv.iter().map(|s| s.to_string()).collect(),
            input: Some("private words".into()),
            doing: String::new(),
            failed: "failed".into(),
            late: "late".into(),
        };
        let soon = Duration::from_millis(100);
        assert_eq!(job(&["false"]).run(soon), Err("failed".into()));
        assert_eq!(job(&["/nonexistent"]).run(soon), Err("failed".into()));
        assert_eq!(job(&["sleep", "1"]).run(soon), Err("late".into()));
        assert_eq!(job(&["true"]).run(ANSWER_IN), Ok(()));
        assert_eq!(format!("{:?}", job(&["true", "private words"])), "Job");
    }
}
