//! A command's step in the launcher: opened from a row, its own rows and field, and the way
//! back to the search it was opened from. The steps themselves are in [`crate::steps`].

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

/// A command's step and what was typed in it, closed by a click outside.
pub(super) struct Closed {
    command: &'static str,
    typed: String,
    at: Instant,
}

/// A program being waited for.
pub(super) struct Waiting {
    n: u64,
    doing: String,
    /// The launcher it was asked in, and what its field held.
    surface: Option<cosmic::iced::window::Id>,
    query: String,
}

/// Looks for what the commands drive, off the UI thread.
pub(super) fn probe() -> Task<Message> {
    cosmic::task::future(async {
        let _ = tokio::task::spawn_blocking(steps::probe).await;
        Message::Done
    })
}

impl Sextant {
    /// Opens `step` with an empty field, keeping the search to come back to.
    pub(super) fn enter_step(
        &mut self,
        command: Option<&'static str>,
        step: Box<dyn Step>,
    ) -> Task<Message> {
        self.recall = None;
        self.failed = None;
        self.select_kept = false;
        self.step_n += 1;
        let back = Search {
            query: std::mem::take(&mut self.query),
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

    /// Opens the step of the command with this id.
    pub(super) fn enter_command(&mut self, id: &str) -> Task<Message> {
        let Some(def) = steps::command(id) else {
            return Task::none();
        };
        let step = (def.open)(&self.step_context);
        self.enter_step(Some(def.id), step)
    }

    /// Puts the search back that the step replaced.
    pub(super) fn leave_step(&mut self) {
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
        let key = self.results.get(self.selected).map(|i| i.key.clone());
        self.results = session.step.rows(&self.query, &mut self.engine);
        self.selected = key
            .filter(|_| self.moved)
            .and_then(|k| self.results.iter().position(|i| i.key == k))
            .unwrap_or_else(|| default_selection(&self.results));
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
                let Some((def, text)) = steps::one_line(&self.query) else {
                    return Task::none();
                };
                let mut step = (def.open)(&self.step_context);
                (step.enter(item, text, &mut self.engine), None)
            }
        };
        match outcome {
            Outcome::Nothing => Task::none(),
            Outcome::Wait(job) => self.wait_for(*job),
            Outcome::Stop { force, program } => {
                crate::providers::programs::stop::start(force, *program, self.programs.clone());
                self.hide()
            }
            outcome => {
                if let Some(query) = searched {
                    self.history.push(&query);
                }
                self.open(outcome)
            }
        }
    }

    /// Runs `job` and closes the launcher when it succeeds.
    fn wait_for(&mut self, job: Job) -> Task<Message> {
        // Enter again while it runs does nothing more.
        if self
            .waiting
            .as_ref()
            .is_some_and(|w| w.surface == self.surface)
        {
            return Task::none();
        }
        self.failed = None;
        self.wait_n += 1;
        let n = self.wait_n;
        self.waiting = Some(Waiting {
            n,
            doing: job.doing.clone(),
            surface: self.surface,
            query: self.query.clone(),
        });
        cosmic::task::future(async move {
            let done = tokio::task::spawn_blocking(move || job.run(ANSWER_IN)).await;
            Message::Waited(n, done.unwrap_or(Ok(())))
        })
    }

    /// A failure is said in the launcher, where the text still is; in a notification when
    /// the launcher has closed meanwhile.
    pub(super) fn waited(&mut self, n: u64, done: Result<(), String>) -> Task<Message> {
        let Some(waiting) = self.waiting.take_if(|w| w.n == n) else {
            return Task::none();
        };
        let shown = self.surface.is_some() && self.surface == waiting.surface;
        match done {
            // More was typed since: that stays.
            Ok(()) if shown && self.query == waiting.query => self.hide(),
            Ok(()) => Task::none(),
            Err(said) => {
                cosmic_ext_log::error!("save-failed", "What a command asked for was not done");
                if shown {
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
        let waiting = self.waiting.as_ref().filter(|w| w.surface == self.surface);
        self.failed
            .clone()
            .or_else(|| waiting.map(|w| w.doing.clone()))
    }

    /// Keeps a command's step for the next show, and gives the search to keep with it.
    pub(super) fn close_step(&mut self) -> String {
        let Some(session) = &self.step else {
            return self.query.clone();
        };
        self.closed_step = session
            .command
            .filter(|_| !self.query.is_empty())
            .map(|command| Closed {
                command,
                typed: self.query.clone(),
                at: Instant::now(),
            });
        session.back.query.clone()
    }

    /// Opens the step a click outside closed, with its text, if that was lately.
    pub(super) fn reopen_step(&mut self) -> Option<Task<Message>> {
        let closed = self.closed_step.take()?;
        if closed.at.elapsed() > KEPT_FOR {
            return None;
        }
        self.select_kept = false;
        let entered = self.enter_command(closed.command);
        self.step.as_ref()?;
        self.query = closed.typed;
        Some(Task::batch([
            entered,
            self.refresh(),
            text_input::move_cursor_to_end(search_id()),
        ]))
    }

    /// The height the list of a step takes, when a step is open.
    pub(super) fn step_rows_height(&self) -> Option<(Height, &[Item])> {
        let session = self.step.as_ref()?;
        Some((session.step.height(), &session.back.results))
    }
}
