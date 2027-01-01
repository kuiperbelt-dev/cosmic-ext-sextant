//! A command's step in the launcher: opened from a row, its own rows and field, and the way
//! back to the search it was opened from. The steps themselves are in [`crate::steps`].

use std::collections::HashMap;
use std::time::{Duration, Instant};

use cosmic::app::Task;
use cosmic::widget::text_input;

use super::{Handoff, KEPT_FOR, Message, Sextant, default_selection, search_id};
use crate::providers::{Item, Outcome};
use crate::steps::{self, ANSWER_IN, Height, Job, Search, Step, Work};

pub(super) struct Session {
    pub(super) step: Box<dyn Step>,
    /// The command it is a step of; none for "Open with…".
    command: Option<&'static str>,
    pub(super) back: Search,
    /// Numbers the sessions, and the texts typed in one, so that late work is dropped.
    n: u64,
    typed: u64,
}

/// What was typed for a command and not saved, and when it was left.
pub(super) type Drafts = HashMap<&'static str, (String, Instant)>;

/// A program being waited for.
pub(super) struct Waiting {
    n: u64,
    doing: String,
    /// The launcher it was asked in.
    surface: Option<cosmic::iced::window::Id>,
    /// The command, and the text it is saving.
    command: &'static str,
    text: String,
}

/// Looks for what the commands drive, off the UI thread.
pub(super) fn probe() -> Task<Message> {
    cosmic::task::future(async {
        let _ = tokio::task::spawn_blocking(steps::probe).await;
        Message::Done
    })
}

impl Sextant {
    /// Opens `step` with `typed` in its field, keeping the search to come back to.
    pub(super) fn enter_step(
        &mut self,
        command: Option<&'static str>,
        step: Box<dyn Step>,
        typed: String,
    ) -> Task<Message> {
        self.recall = None;
        self.failed = None;
        self.select_kept = false;
        self.step_n += 1;
        let back = Search {
            query: std::mem::replace(&mut self.query, typed),
            results: std::mem::take(&mut self.results),
            selected: self.selected,
            // The user chose this row: late rows must not move off it.
            moved: true,
        };
        self.step = Some(Session {
            step,
            command,
            back,
            n: self.step_n,
            typed: 0,
        });
        self.refresh()
    }

    /// Opens the step of the command with this id. Text left unsaved there lately comes
    /// back selected, so that typing replaces it.
    pub(super) fn enter_command(&mut self, id: &str) -> Task<Message> {
        let Some(def) = steps::command(id) else {
            return Task::none();
        };
        let step = (def.open)(&self.step_context);
        let draft = self.drafts.get(def.id);
        let draft = draft.filter(|(_, at)| at.elapsed() <= KEPT_FOR);
        let typed = draft.map(|(text, _)| text.clone()).unwrap_or_default();
        if typed.is_empty() {
            return self.enter_step(Some(def.id), step, typed);
        }
        let entered = self.enter_step(Some(def.id), step, typed);
        Task::batch([entered, text_input::select_all(search_id())])
    }

    /// Keeps what is typed in the open step for the next time it is opened, where the
    /// command keeps text. An emptied field forgets it.
    pub(super) fn keep_typed(&mut self) {
        let command = self.step.as_ref().and_then(|s| s.command);
        let Some(def) = command.and_then(steps::command).filter(|d| d.keeps) else {
            return;
        };
        match self.query.trim() {
            "" => self.drafts.remove(def.id),
            text => self
                .drafts
                .insert(def.id, (text.to_string(), Instant::now())),
        };
    }

    /// Puts the search back that the step replaced.
    pub(super) fn leave_step(&mut self) {
        self.keep_typed();
        let Some(Session { back, .. }) = self.step.take() else {
            return;
        };
        self.failed = None;
        self.openers_asked += 1;
        self.query = back.query;
        self.results = back.results;
        self.selected = back.selected;
        self.moved = back.moved;
        self.list_top = 0;
        self.clicked = None;
    }

    /// Lists the step's rows for what is typed, and starts what they still need.
    pub(super) fn step_refresh(&mut self) -> Task<Message> {
        let Some(session) = &mut self.step else {
            return Task::none();
        };
        session.typed += 1;
        self.results = session.step.rows(&self.query, &mut self.engine);
        self.selected = default_selection(&self.results);
        self.list_top = 0;
        self.clicked = None;
        self.moved = false;
        self.step_work()
    }

    fn step_work(&mut self) -> Task<Message> {
        let Some(session) = &mut self.step else {
            return Task::none();
        };
        let Some(Work { rest, job }) = session.step.work(&self.query) else {
            return Task::none();
        };
        let (n, typed) = (session.n, session.typed);
        let job = Handoff::new(job);
        if rest == Duration::ZERO {
            return self.step_due(n, None, &job);
        }
        cosmic::task::future(async move {
            tokio::time::sleep(rest).await;
            Message::StepDue(n, typed, job)
        })
    }

    /// Runs a step's job, unless the step was left or, with `typed`, more was typed.
    pub(super) fn step_due(
        &mut self,
        n: u64,
        typed: Option<u64>,
        job: &Handoff<Box<dyn FnOnce() -> steps::Found + Send>>,
    ) -> Task<Message> {
        let current = self
            .step
            .as_ref()
            .is_some_and(|s| s.n == n && typed.is_none_or(|t| s.typed == t));
        let Some(job) = job.take().filter(|_| current) else {
            return Task::none();
        };
        cosmic::task::future(async move {
            let found = tokio::task::spawn_blocking(job).await;
            Message::StepFound(n, found.map_or_else(|_| Handoff::empty(), Handoff::new))
        })
    }

    pub(super) fn step_found(&mut self, n: u64, found: &Handoff<steps::Found>) {
        let Some(session) = self.step.as_mut().filter(|s| s.n == n) else {
            return;
        };
        let Some(found) = found.take() else {
            return;
        };
        session.step.found(found);
        self.step_relist();
    }

    /// The step's rows again, the selection staying on its row.
    pub(super) fn step_relist(&mut self) {
        let Some(session) = &mut self.step else {
            return;
        };
        let chosen = self.results.get(self.selected).filter(|_| self.moved);
        let key = chosen.map(|i| i.key.clone());
        self.results = session.step.rows(&self.query, &mut self.engine);
        let kept = key.and_then(|k| self.results.iter().position(|i| i.key == k));
        // A chosen row that is gone leaves no choice made.
        self.moved = kept.is_some();
        self.selected = kept.unwrap_or_else(|| default_selection(&self.results));
    }

    /// Enter on a row of the step, or on the one row of a command typed in one line.
    pub(super) fn step_enter(&mut self, item: &Item) -> Task<Message> {
        let (outcome, searched) = match &mut self.step {
            Some(session) => {
                let outcome = session.step.enter(item, &self.query, &mut self.engine);
                let searched = session.step.keeps_search();
                (outcome, searched.then(|| session.back.query.clone()))
            }
            None => {
                let Some((def, text, _)) = steps::one_line(&self.query) else {
                    return Task::none();
                };
                let mut step = (def.open)(&self.step_context);
                (step.enter(item, text, &mut self.engine), None)
            }
        };
        match outcome {
            Outcome::Nothing => Task::none(),
            Outcome::Wait(job) => self.wait_for(*job),
            outcome => self.perform(outcome, searched),
        }
    }

    /// Stops a program, or opens what was chosen and adds `searched` to the earlier
    /// searches.
    pub(super) fn perform(&mut self, outcome: Outcome, searched: Option<String>) -> Task<Message> {
        if let Outcome::Stop { force, program } = outcome {
            crate::providers::programs::stop::start(force, *program, self.programs.clone());
            return self.hide();
        }
        if let Some(query) = searched {
            self.history.push(&query);
        }
        self.open(outcome)
    }

    /// The command and the text that Enter would act on.
    fn on_screen(&self) -> Option<(&'static str, &str)> {
        match &self.step {
            Some(session) => Some((session.command?, self.query.trim())),
            None => steps::one_line(&self.query).map(|(def, text, _)| (def.id, text)),
        }
    }

    /// The save of what is on the screen, while one runs.
    fn saving(&self) -> Option<&Waiting> {
        let (command, text) = self.on_screen()?;
        self.waiting
            .iter()
            .find(|w| w.command == command && w.text == text)
    }

    /// Whether the launcher still shows what it asked to have saved.
    pub(super) fn saving_shown(&self) -> bool {
        self.saving().is_some_and(|w| w.surface == self.surface)
    }

    /// Runs `job` and closes the launcher when it succeeds.
    fn wait_for(&mut self, job: Job) -> Task<Message> {
        // Enter again while it runs does nothing more.
        if self.saving().is_some() {
            return Task::none();
        }
        let Some((command, text)) = self.on_screen() else {
            return Task::none();
        };
        let text = text.to_string();
        self.failed = None;
        self.wait_n += 1;
        let n = self.wait_n;
        // It is kept again if the launcher leaves it first, or the save fails.
        self.drafts.remove(command);
        self.waiting.push(Waiting {
            n,
            doing: job.doing.clone(),
            surface: self.surface,
            command,
            text,
        });
        cosmic::task::future(async move {
            let failed = job.failed.clone();
            let done = tokio::task::spawn_blocking(move || job.run(ANSWER_IN)).await;
            Message::Waited(n, done.unwrap_or(Err(failed)))
        })
    }

    /// A save that worked closes the launcher where its text still is. A failure is said in
    /// the launcher, or in a notification when that one has closed meanwhile, and the text
    /// is kept.
    pub(super) fn waited(&mut self, n: u64, done: Result<(), String>) -> Task<Message> {
        let Some(at) = self.waiting.iter().position(|w| w.n == n) else {
            return Task::none();
        };
        let Waiting {
            surface,
            command,
            text,
            ..
        } = self.waiting.remove(at);
        match done {
            Ok(()) => {
                let there = self.on_screen() == Some((command, text.as_str()));
                let closed = if there && self.surface.is_some() {
                    self.step = None;
                    self.hide()
                } else {
                    Task::none()
                };
                if self.drafts.get(command).is_some_and(|(t, _)| *t == text) {
                    self.drafts.remove(command);
                }
                // A line typed whole and left by a click outside is saved now, and not to be saved again.
                if !text.is_empty()
                    && (self.kept.as_ref())
                        .is_some_and(|(line, ..)| line.trim_end().ends_with(&text))
                {
                    self.kept = None;
                }
                closed
            }
            Err(said) => {
                cosmic_ext_log::error!("save-failed", "What a command asked for was not done");
                if steps::command(command).is_some_and(|d| d.keeps) {
                    self.drafts.insert(command, (text, Instant::now()));
                }
                if self.surface.is_some() && self.surface == surface {
                    self.failed = Some(said);
                    return Task::none();
                }
                cosmic::task::future(async move {
                    let _ =
                        tokio::task::spawn_blocking(move || crate::notify::say(&said, "")).await;
                    Message::Done
                })
            }
        }
    }

    /// The line that says a program is waited for, or did not do what was asked.
    pub(super) fn waiting_line(&self) -> Option<String> {
        let mut here = self.waiting.iter().rev();
        let waiting = here.find(|w| w.surface == self.surface);
        self.failed
            .clone()
            .or_else(|| waiting.map(|w| w.doing.clone()))
    }

    /// The height the list of a step takes, when a step is open.
    pub(super) fn step_rows_height(&self) -> Option<(Height, &[Item])> {
        let session = self.step.as_ref()?;
        Some((session.step.height(), &session.back.results))
    }
}
