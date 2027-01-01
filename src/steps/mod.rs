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
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use cosmic::widget::icon;

use crate::engine::Engine;
use crate::fuzzy::Fuzzy;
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
    /// Whether the query is this command and nothing else, so its row comes first.
    claims: fn(&str) -> bool,
    one_line: Option<OneLine>,
    pub open: fn(&Context) -> Box<dyn Step>,
}

/// A command typed with its text in one line, as "note buy milk".
struct OneLine {
    /// The words that start such a line, separated by commas.
    words: fn() -> String,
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
    failed: String,
    /// Said when it does not answer in time.
    late: String,
}

/// Without the words typed, which the arguments and the input hold.
impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Job")
    }
}

/// How long a [`Job`] has.
pub const ANSWER_IN: Duration = Duration::from_secs(5);

impl Job {
    /// Runs the program; the words to show when it did not succeed. One that is late is left
    /// running, since it may still do what it was asked.
    pub fn run(&self, limit: Duration) -> Result<(), String> {
        let failed = || self.failed.clone();
        let (program, args) = self.argv.split_first().ok_or_else(failed)?;
        let mut child = Command::new(program)
            .args(args)
            .stdin(if self.input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| failed())?;
        if let Some((mut pipe, input)) = child.stdin.take().zip(self.input.as_ref()) {
            // A program that ends without reading says so with its exit status.
            let _ = pipe.write_all(input.as_bytes());
        }
        match finished(&mut child, limit) {
            Some(true) => Ok(()),
            Some(false) => Err(failed()),
            None => {
                std::thread::spawn(move || child.wait());
                Err(self.late.clone())
            }
        }
    }
}

/// Whether `child` succeeded, if it ended within `limit`.
fn finished(child: &mut std::process::Child, limit: Duration) -> Option<bool> {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) if started.elapsed() < limit => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => return None,
            Err(_) => return Some(false),
        }
    }
}

/// What `argv` prints, when it succeeds within [`ANSWER_IN`].
fn output(argv: &[&str]) -> Option<String> {
    let mut child = Command::new(argv[0])
        .args(&argv[1..])
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    // Read beside the wait: a long answer would fill the pipe and stop the program.
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut pipe, &mut text).map(|_| text)
    });
    match finished(&mut child, ANSWER_IN) {
        Some(true) => reader.join().ok()?.ok(),
        Some(false) => None,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

/// Where `program` is found on the `PATH`.
fn found_on_path(program: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(program))
        .find(|file| file.is_file())
}

/// The commands whose probe succeeded when it last ran.
static AVAILABLE: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Looks for what each command drives. Blocking.
pub fn probe() {
    let found: Vec<_> = COMMANDS
        .iter()
        .filter(|c| (c.probe)())
        .map(|c| c.id)
        .collect();
    if let Ok(mut available) = AVAILABLE.lock() {
        *available = found;
    }
}

fn available(def: &Def) -> bool {
    AVAILABLE.lock().is_ok_and(|a| a.contains(&def.id))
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

/// The command and the text of a line such as "note buy milk".
pub fn one_line(query: &str) -> Option<(&'static Def, &str)> {
    let query = query.trim_start();
    COMMANDS.iter().filter(|c| available(c)).find_map(|def| {
        let words = (def.one_line.as_ref()?.words)();
        // "remind me x" is "x", not "me x" after "remind".
        let mut words: Vec<&str> = words.split(',').map(str::trim).collect();
        words.sort_by_key(|w| std::cmp::Reverse(w.len()));
        words.into_iter().find_map(|word| {
            let start = query.get(..word.len())?;
            let rest = &query[word.len()..];
            let text = rest.trim();
            let typed = start.to_lowercase() == word.to_lowercase()
                && rest.starts_with(char::is_whitespace)
                && !text.is_empty();
            typed.then_some((def, text))
        })
    })
}

/// A row of a step, which `enter` names the Enter of.
fn row(key: &str, title: String, subtitle: Option<String>, icon: &str, enter: Enter) -> Item {
    Item {
        provider: ProviderId::Steps,
        key: key.to_string(),
        title,
        subtitle,
        icon: Some(icon::from_name(icon).size(32).handle()),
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
        icon: Some(icon::from_name(def.icon).size(32).handle()),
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
        if let Some((def, text)) = one_line(query) {
            return def.one_line.iter().map(|o| (o.row)(text)).collect();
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
                if (def.claims)(query) {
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
                // settings page.
                best.map(|score| command_row(def, score + 1))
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
        *AVAILABLE.lock().unwrap() = vec!["note", "remind"];
        for q in ["note buy milk", "remind me call anna", "Remind  call anna"] {
            let only = scope(q, Mode::All).0;
            assert_eq!(only, Some(&[ProviderId::Steps][..]), "{q}");
        }
        assert_eq!(one_line("remind me call anna").unwrap().1, "call anna");
        for q in ["note", "note ", "notes today", "/file note x"] {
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
