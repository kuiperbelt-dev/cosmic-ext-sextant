//! Looks up UI strings in the Fluent files under `i18n/`. English only.

use std::sync::LazyLock;

use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use i18n_embed::{I18nAssets, LanguageLoader};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

/// The desktop's language, with English behind it.
pub static LANGUAGE_LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let loader = english_loader();
    let requested = i18n_embed::DesktopLanguageRequester::requested_languages();
    if i18n_embed::select(&loader, &Localizations as &dyn I18nAssets, &requested).is_err() {
        cosmic_ext_log::warning!(
            "language-fallback",
            "The desktop's language could not be chosen"
        );
    }
    // Choosing a language builds the messages anew.
    loader.set_use_isolating(false);
    loader
});

/// English alone, for the English names that stay findable under every language.
pub static ENGLISH: LazyLock<FluentLanguageLoader> = LazyLock::new(english_loader);

fn english_loader() -> FluentLanguageLoader {
    let loader: FluentLanguageLoader = fluent_language_loader!();
    loader
        .load_fallback_language(&Localizations)
        .expect("the fallback language loads");
    // Without this, every argument is wrapped in invisible direction marks.
    loader.set_use_isolating(false);
    loader
}

/// The text of a message, with optional `name = value` arguments.
macro_rules! fl {
    ($message_id:literal) => {{ i18n_embed_fl::fl!($crate::fl::LANGUAGE_LOADER, $message_id) }};
    ($message_id:literal, $($args:expr),*) => {{
        i18n_embed_fl::fl!($crate::fl::LANGUAGE_LOADER, $message_id, $($args), *)
    }};
}

/// A message that takes no arguments, looked up once: for rows built on every key press.
macro_rules! word {
    ($message_id:literal) => {{
        static WORD: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| fl!($message_id));
        WORD.clone()
    }};
}
