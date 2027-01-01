//! "Remind me…": a reminder in one line of text, which Listastic reads and saves. While
//! typing, `--preview` says what it understood.

use std::time::Duration;

use chrono::{NaiveDate, NaiveDateTime};

use super::{Context, Def, Job, OneLine, Step, Work, output, row};
use crate::command_run::on_path;
use crate::engine::Engine;
use crate::layout::Enter;
use crate::providers::{Item, Outcome};

const LISTASTIC: &str = "cosmic-ext-listastic";
/// How long typing rests before Listastic is asked.
const PAUSE: Duration = Duration::from_millis(150);

pub(super) const COMMAND: Def = Def {
    id: "remind",
    title: || word!("command-remind"),
    keywords: || word!("command-remind-keywords"),
    icon: "appointment-soon",
    probe: || on_path(LISTASTIC),
    keeps: true,
    one_line: Some(OneLine {
        words: || word!("command-remind-words"),
        alone: || word!("command-remind-words-alone"),
        row: |text| reminder(text, None),
    }),
    open: |_: &Context| Box::new(Remind::default()),
};

/// What Listastic understood of a text.
struct Understood {
    title: String,
    list: String,
    due: String,
    priority: String,
    flagged: bool,
}

/// The first line of `--preview`: title, list, due, priority and flag, separated by tabs.
fn read_preview(printed: &str) -> Option<Understood> {
    let mut fields = printed.lines().next()?.split('\t');
    let mut next = || fields.next().map(str::to_string);
    Some(Understood {
        title: next()?,
        list: next()?,
        due: next()?,
        priority: next()?,
        flagged: next()? == "1",
    })
}

/// `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM` as it is said on `today`.
fn when(due: &str, today: NaiveDate, military: bool) -> Option<String> {
    let (date, time) = match NaiveDateTime::parse_from_str(due, "%Y-%m-%dT%H:%M") {
        Ok(at) => (at.date(), Some(at.format("%H:%M").to_string())),
        Err(_) => (NaiveDate::parse_from_str(due, "%Y-%m-%d").ok()?, None),
    };
    let day = match (date - today).num_days() {
        0 => word!("date-today"),
        1 => word!("date-tomorrow"),
        2..=300 => date.format("%a, %b %-d").to_string(),
        _ => date.format("%b %-d, %Y").to_string(),
    };
    Some(match time {
        Some(time) => {
            let time = crate::desktop_clock::on_clock(&time, military);
            format!("{day}, {time}")
        }
        None => day,
    })
}

/// The one row: what Listastic understood, or the text as typed.
fn reminder(text: &str, understood: Option<&Understood>) -> Item {
    let (title, note) = match understood {
        Some(u) => {
            let today = chrono::Local::now().date_naive();
            let mut parts = Vec::new();
            parts.extend(when(&u.due, today, crate::desktop_clock::military()));
            if !u.list.is_empty() {
                parts.push(u.list.clone());
            }
            match u.priority.as_str() {
                "high" => parts.push(word!("reminder-high")),
                "medium" => parts.push(word!("reminder-medium")),
                "low" => parts.push(word!("reminder-low")),
                _ => {}
            }
            if u.flagged {
                parts.push(word!("reminder-flagged"));
            }
            (u.title.clone(), parts.join(" · "))
        }
        None => (text.to_string(), word!("reminder-new")),
    };
    row(
        "stepline:remind",
        title,
        Some(note),
        "appointment-soon",
        Enter::Add,
    )
}

#[derive(Default)]
struct Remind {
    /// What was asked about last, and the answer.
    preview: Option<(String, Option<Understood>)>,
}

struct Preview(String, Option<String>);

impl Step for Remind {
    fn question(&self) -> String {
        word!("step-remind-question")
    }

    fn line(&self, _: bool) -> String {
        word!("step-remind-line")
    }

    fn rows(&mut self, typed: &str, _: &mut Engine) -> Vec<Item> {
        let text = typed.trim();
        if text.is_empty() {
            return Vec::new();
        }
        let understood = self
            .preview
            .as_ref()
            .filter(|(asked, _)| asked == text)
            .and_then(|(_, u)| u.as_ref());
        vec![reminder(text, understood)]
    }

    fn work(&mut self, typed: &str) -> Option<Work> {
        let text = typed.trim().to_string();
        if text.is_empty() || self.preview.as_ref().is_some_and(|(t, _)| *t == text) {
            return None;
        }
        Some(Work {
            rest: PAUSE,
            job: Box::new(move || {
                let printed = output(&[LISTASTIC, "--preview", &text]);
                Box::new(Preview(text, printed))
            }),
        })
    }

    fn found(&mut self, found: super::Found) {
        if let Ok(preview) = found.downcast::<Preview>() {
            let Preview(text, printed) = *preview;
            self.preview = Some((text, printed.as_deref().and_then(read_preview)));
        }
    }

    fn enter(&mut self, _: &Item, typed: &str, _: &mut Engine) -> Outcome {
        let text = typed.trim();
        if text.is_empty() {
            return Outcome::Nothing;
        }
        Outcome::Wait(Box::new(Job {
            argv: [LISTASTIC, "--add", text].map(str::to_string).to_vec(),
            input: None,
            doing: word!("saving"),
            failed: word!("reminder-failed"),
            late: word!("reminder-late"),
        }))
    }
}
