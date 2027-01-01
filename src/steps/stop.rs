//! "Kill…" and "Quit…": the running programs, narrowed by what is typed. The rows and what
//! Enter does with them are those of "kill name" and "quit name".

use std::time::Duration;

use super::{Context, Def, Height, Step, Work};
use crate::engine::Engine;
use crate::fuzzy::Fuzzy;
use crate::providers::programs::{self, Verb};
use crate::providers::{Item, Outcome};

pub(super) const KILL: Def = Def {
    id: "kill",
    title: || word!("command-kill"),
    keywords: || word!("command-kill-keywords"),
    icon: "process-stop",
    probe: || true,
    claims: |q| bare(q, Verb::Kill),
    one_line: None,
    open: |cx| Box::new(Stop::new(cx, Verb::Kill)),
};

pub(super) const QUIT: Def = Def {
    id: "quit",
    title: || word!("command-quit"),
    keywords: || word!("command-quit-keywords"),
    icon: "window-close",
    probe: || true,
    claims: |q| bare(q, Verb::Quit),
    one_line: None,
    open: |cx| Box::new(Stop::new(cx, Verb::Quit)),
};

/// The word for it, with no name after.
fn bare(query: &str, verb: Verb) -> bool {
    programs::parse(query).is_some_and(|w| w.verb == verb && w.name.is_empty())
}

struct Stop {
    verb: Verb,
    reader: programs::Reader,
    fuzzy: Fuzzy,
}

impl Stop {
    fn new(cx: &Context, verb: Verb) -> Stop {
        Stop {
            verb,
            reader: cx.programs.clone(),
            fuzzy: Fuzzy::default(),
        }
    }
}

impl Step for Stop {
    fn question(&self) -> String {
        word!("step-app-question")
    }

    fn line(&self, found: bool) -> String {
        // Nothing is said to be missing before the programs are read.
        match (self.verb, found || !self.reader.read_once()) {
            (Verb::Kill, true) => word!("step-kill-line"),
            (Verb::Quit, true) => word!("step-quit-line"),
            (Verb::Kill, false) => word!("step-kill-none"),
            (Verb::Quit, false) => word!("step-quit-none"),
        }
    }

    fn height(&self) -> Height {
        Height::Full
    }

    fn rows(&mut self, typed: &str, _: &mut Engine) -> Vec<Item> {
        self.reader.rows(&mut self.fuzzy, self.verb, typed.trim())
    }

    fn work(&mut self, _: &str) -> Option<Work> {
        if !self.reader.claim() {
            return None;
        }
        let reader = self.reader.clone();
        Some(Work {
            rest: Duration::ZERO,
            job: Box::new(move || {
                reader.read();
                Box::new(())
            }),
        })
    }

    fn enter(&mut self, item: &Item, _: &str, engine: &mut Engine) -> Outcome {
        engine.activate(item, crate::app::now_secs())
    }
}
