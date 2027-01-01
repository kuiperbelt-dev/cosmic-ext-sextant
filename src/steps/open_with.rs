//! "Open with…": the apps for one file, as a step.

use super::{Height, Step};
use crate::engine::Engine;
use crate::open_with::Openers;
use crate::providers::{Item, Outcome};

pub struct OpenWith {
    /// The row of the file being opened.
    pub file: Item,
    pub openers: Openers,
}

impl OpenWith {
    /// The file's own name; the row's title can be a phrase ("Open hosts").
    fn file_name(&self) -> &str {
        std::path::Path::new(&self.file.key)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&self.file.key)
    }
}

impl Step for OpenWith {
    fn question(&self) -> String {
        word!("search-apps-hint")
    }

    fn line(&self, found: bool) -> String {
        let file = self.file_name();
        if found {
            fl!("open-with-title", file = file)
        } else {
            fl!("open-with-none", file = file)
        }
    }

    fn height(&self) -> Height {
        Height::Search
    }

    fn rows(&mut self, typed: &str, engine: &mut Engine) -> Vec<Item> {
        engine.open_with_rows(typed, &self.openers)
    }

    fn enter(&mut self, item: &Item, _: &str, engine: &mut Engine) -> Outcome {
        engine.open_with(item, &self.file, crate::app::now_secs())
    }

    fn keeps_search(&self) -> bool {
        true
    }
}
