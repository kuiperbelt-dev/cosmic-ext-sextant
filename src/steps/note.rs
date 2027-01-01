//! "Note…": a line of text saved as a note by Jotmark, which takes it on standard input.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

use super::{Context, Def, Job, OneLine, Step, output, row};
use crate::engine::Engine;
use crate::layout::Enter;
use crate::providers::{Item, Outcome};

const JOTMARK: &str = "cosmic-ext-jotmark";

pub(super) const COMMAND: Def = Def {
    id: "note",
    title: || word!("command-note-new"),
    keywords: || word!("command-note-keywords"),
    icon: "accessories-text-editor",
    probe: can_add,
    keeps: true,
    one_line: Some(OneLine {
        words: || word!("command-note-words"),
        alone: String::new,
        row: save_row,
    }),
    open: |_: &Context| Box::new(Note),
};

/// A program file as it was when it was asked for its words.
type Version = (PathBuf, Option<SystemTime>, u64);

/// Whether the Jotmark on the `PATH` knows `add`, asked once for each version of it.
fn can_add() -> bool {
    static ASKED: Mutex<Option<(Version, bool)>> = Mutex::new(None);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut files = std::env::split_paths(&path).map(|dir| dir.join(JOTMARK));
    let Some(file) = files.find(|file| file.is_file()) else {
        return false;
    };
    let Ok(about) = std::fs::metadata(&file) else {
        return false;
    };
    let version = (file, about.modified().ok(), about.len());
    let Ok(mut asked) = ASKED.lock() else {
        return false;
    };
    if let Some((known, answer)) = asked.as_ref()
        && *known == version
    {
        return *answer;
    }
    // No answer, as from a slow start, is not one to remember: the next look asks again.
    let Some(help) = output(&[JOTMARK, "--help"]) else {
        return false;
    };
    let answer = lists_add(&help);
    *asked = Some((version, answer));
    answer
}

/// Whether the usage lines have the word `add`.
fn lists_add(help: &str) -> bool {
    help.lines()
        .filter(|l| l.contains(JOTMARK))
        .any(|l| l.split_whitespace().any(|w| w == "add"))
}

fn save_row(text: &str) -> Item {
    row(
        "stepline:note",
        word!("note-save"),
        Some(text.to_string()),
        "accessories-text-editor",
        Enter::Save,
    )
}

struct Note;

impl Step for Note {
    fn question(&self) -> String {
        word!("step-note-question")
    }

    fn line(&self, _: bool) -> String {
        word!("step-note-line")
    }

    fn rows(&mut self, typed: &str, _: &mut Engine) -> Vec<Item> {
        match typed.trim() {
            "" => Vec::new(),
            text => vec![save_row(text)],
        }
    }

    fn enter(&mut self, _: &Item, typed: &str, _: &mut Engine) -> Outcome {
        let text = typed.trim();
        if text.is_empty() {
            return Outcome::Nothing;
        }
        Outcome::Wait(Box::new(Job {
            argv: [JOTMARK, "add"].map(str::to_string).to_vec(),
            input: Some(text.to_string()),
            doing: word!("saving"),
            failed: word!("note-failed"),
            late: word!("note-late"),
        }))
    }
}
