//! Search providers. Each turns a query into scored items and says what Enter
//! does with one. Providers never touch the UI or spawn anything themselves:
//! they return an [`Outcome`] and the app carries it out, so they test without
//! a display.

pub mod actions;
pub mod answers;
pub mod app_search;
pub mod apps;
pub mod commands;
pub mod examples;
pub mod files;
pub mod paths;
pub mod programs;
pub mod web;
pub mod windows;

use cosmic::widget::icon;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProviderId {
    Apps,
    Answers,
    Windows,
    Actions,
    Files,
    Paths,
    Ai,
    Web,
    Clipboard,
    Contacts,
    Calendar,
    Commands,
    Programs,
    AppSearch,
    Steps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    App,
    Answer,
    Window,
    Action,
    File,
    /// A pasted path or web address.
    Path,
    Ask,
    Web,
    Clip,
    Contact,
    Event,
    /// A shell command.
    Command,
    /// A running program to close.
    Quit,
    /// A running program to force.
    ForceQuit,
    /// Something to type, listed by "?".
    Example,
    /// An earlier search, offered again.
    Search,
    /// A command that asks for the rest, as "Kill…".
    Step,
    /// A choice in a command's step, or the row of a command typed in one line.
    StepRow,
    /// Another app's result, listed under its name.
    FromApp(&'static str),
}

/// A row that is never chosen for the user: Enter acts on it once they move to it.
pub fn cautious(item: &Item) -> bool {
    programs::cautious(item) || commands::cautious(item) || actions::cautious(item)
}

#[derive(Debug, Clone)]
pub struct Item {
    pub provider: ProviderId,
    /// Stable identity, for frecency and for keeping the selection when results change.
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<icon::Handle>,
    /// Match quality from the provider; the engine adds frecency.
    pub score: u32,
    pub kind: Kind,
    pub extra: Extra,
}

/// What a row holds beyond the words shown on it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Extra {
    #[default]
    None,
    /// When a file was last changed, as its row shows it.
    Changed(String),
    /// A web or AI row's short title and quoted query.
    Web { head: String, quoted: String },
    /// A clipboard row's pin, and its second line without the pin's mark.
    Clip { pinned: bool, rest: String },
    /// What Enter does with a step's row.
    Enter(crate::layout::Enter),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Launch {
        exec: String,
        app_id: String,
        terminal: bool,
    },
    Copy(String),
    /// Starts the browser (argv), in its own scope as an app is.
    Browse {
        argv: Vec<String>,
        app_id: String,
        name: &'static str,
    },
    /// Starts a program (argv), detached.
    Spawn(Vec<String>),
    /// Runs a shell command.
    Command(String),
    /// Closes a running program, or forces it.
    Stop {
        force: bool,
        program: Box<programs::table::Program>,
    },
    /// Empties the clipboard history, keeping pinned entries; the app does it, with Undo.
    ClearClipboard,
    /// Lists the clipboard history; the app does it.
    ShowClipboard,
    /// Puts this text in the field; the app does it.
    Fill(String),
    /// Asks before the trash is emptied; the app does it.
    EmptyTrash,
    /// Points Super at Sextant (true) or back; the app does it, with Undo.
    SuperKey(bool),
    /// Opens the step of the command with this id.
    Step(&'static str),
    /// Runs a program and waits for its answer: the launcher closes when it succeeds.
    Wait(Box<crate::steps::Job>),
    /// Opens another app's search result.
    InApp {
        app: String,
        id: String,
    },
    /// The provider already did it (raised a window, say).
    Done,
    Nothing,
}

/// What the preview pane shows for a row beyond its title. Built from what the
/// provider already holds in memory; anything slower (file metadata, related
/// conversions) arrives later through the app.
#[derive(Debug, Clone, Default)]
pub struct Preview {
    /// A larger icon than the row's, when the provider can look one up.
    pub icon: Option<icon::Handle>,
    /// A picture of the file itself, once a thumbnail is found; shown in place of the icon.
    pub thumbnail: Option<crate::thumb_image::PanePicture>,
    /// What a picture is being made of off the UI thread: a copied image's stored PNG, or a
    /// file that a thumbnailer takes. Its place is kept free until it arrives as `thumbnail`.
    pub picture_source: Option<std::path::PathBuf>,
    /// The pane's title, when it differs from the row's.
    pub title: Option<String>,
    /// One line under the title.
    pub description: Option<String>,
    /// The file holding all of a copied text, read off the UI thread. It takes the body's place
    /// and fills what is left of the pane.
    pub text_source: Option<std::path::PathBuf>,
    /// Lines of text below the actions: a clipboard entry, related conversions.
    pub body: Vec<String>,
    /// Label and value pairs at the bottom.
    pub facts: Vec<(String, String)>,
    /// What Enter does, when the row's kind alone doesn't say.
    pub enter: Option<crate::layout::Enter>,
}

pub trait Provider {
    fn id(&self) -> ProviderId;
    /// Runs on every keystroke on the UI thread: must return within about 1 ms.
    fn query(&mut self, query: &str) -> Vec<Item>;
    fn activate(&self, item: &Item) -> Outcome;
    /// What Ctrl-Enter does with `item`, when it differs from Enter.
    fn secondary(&self, _item: &Item) -> Option<Outcome> {
        None
    }
    /// Apps to open a file with: the `openers` for its type, or with a query
    /// any app that matches and takes files. Only the apps provider has any.
    fn open_with_rows(&mut self, _query: &str, _openers: &crate::open_with::Openers) -> Vec<Item> {
        Vec::new()
    }
    /// Opens the file at `path` with the app `item`.
    fn open_with(&self, _item: &Item, _path: &str) -> Outcome {
        Outcome::Nothing
    }
    /// The row of the app or action with this frecency key, while it can be picked.
    fn row(&self, _key: &str) -> Option<Item> {
        None
    }
    /// The names a window of the row with this key can carry; only apps have windows.
    fn window_ids(&self, _key: &str) -> Vec<String> {
        Vec::new()
    }
    /// The key of the app a window belongs to.
    /// Keys this provider's rows had before, each with the key it has now.
    fn renamed_keys(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn key_of_window(&self, _app_id: &str) -> Option<String> {
        None
    }
    /// The pane's content for `item`; by default its subtitle as the description.
    fn preview(&self, item: &Item) -> Preview {
        Preview {
            description: item.subtitle.clone(),
            ..Preview::default()
        }
    }
}
