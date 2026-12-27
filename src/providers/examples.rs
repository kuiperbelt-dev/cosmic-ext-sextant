//! What "?" lists: things that can be typed, each filled into the field by Enter. The rows
//! belong to the actions provider, which fills them in.

use cosmic::widget::icon;

use super::{Item, Kind, ProviderId};

/// (what is filled in, what it does).
const EXAMPLES: &[(&str, &str)] = &[
    ("12*34", "Calculate"),
    ("5 miles in km", "Convert units"),
    ("100 usd to eur", "Convert money"),
    ("3pm pst in london", "Time somewhere else"),
    ("quit ", "Quit a program"),
    ("> df -h", "Run a command"),
    ("/file report", "Search files only"),
    ("/ask why is the sky blue", "Ask AI"),
    ("gh libcosmic", "Search GitHub"),
    ("yt piano lesson", "Search YouTube"),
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
            subtitle: Some(does.to_string()),
            icon: Some(glyph.clone()),
            score: 0,
            kind: Kind::Example,
            date: None,
        })
        .collect()
}

/// What an example row fills into the field.
pub fn filled(item: &Item) -> Option<&str> {
    item.key.strip_prefix(PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_mark_alone_asks_for_the_examples() {
        assert!(asked("?"));
        assert!(asked(" ? "));
        assert!(!asked("??"));
        assert!(!asked("what?"));
    }

    #[test]
    fn an_example_fills_in_what_it_says_with_the_space_a_command_needs() {
        let rows = rows();
        let quit = rows.iter().find(|r| r.title == "quit").expect("listed");
        assert_eq!(filled(quit), Some("quit "));
        assert!(
            crate::providers::programs::parse(filled(quit).unwrap()).is_some(),
            "it lists the running programs"
        );
    }
}
