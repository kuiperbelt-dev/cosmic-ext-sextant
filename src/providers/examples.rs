//! What "?" lists: things that can be typed, each filled into the field by Enter. The rows
//! belong to the actions provider, which fills them in.

use cosmic::widget::icon;

use super::{Item, Kind, ProviderId};

/// (what is filled in, what it does).
type Example = (&'static str, fn() -> String);

const EXAMPLES: &[Example] = &[
    ("12*34", || fl!("example-calculate")),
    ("5 miles in km", || fl!("example-units")),
    ("100 usd to eur", || fl!("example-money")),
    ("3pm pst in london", || fl!("example-time")),
    ("quit ", || fl!("example-quit")),
    ("> df -h", || fl!("example-command")),
    ("/file report", || fl!("example-files")),
    ("/ask why is the sky blue", || fl!("example-ask")),
    ("gh libcosmic", || fl!("example-github")),
    ("yt piano lesson", || fl!("example-youtube")),
];

const PREFIX: &str = "example:";

/// Whether the query asks for the examples.
pub fn asked(query: &str) -> bool {
    query.trim() == "?"
}

pub fn rows() -> Vec<Item> {
    let glyph = icon::from_name("system-search").size(32).handle();
    EXAMPLES
        .iter()
        .map(|&(text, does)| Item {
            provider: ProviderId::Actions,
            key: format!("{PREFIX}{text}"),
            title: text.trim_end().to_string(),
            subtitle: Some(does()),
            icon: Some(glyph.clone()),
            score: 0,
            kind: Kind::Example,
            extra: Default::default(),
        })
        .collect()
}

/// What an example row fills into the field.
pub fn filled(item: &Item) -> Option<&str> {
    item.key.strip_prefix(PREFIX)
}
