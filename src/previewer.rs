//! Handing a file to cosmic-ext-previewer: the key that opens it, and the call that does.
//!
//! The previewer binds its quick preview in COSMIC's custom shortcuts (Alt+Space unless the
//! user moved it); Sextant uses the same key so Files and Sextant agree.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cosmic::iced::keyboard::{
    Key, Modifiers,
    key::{Code, Named, Physical},
};
use serde::Deserialize;

const PROGRAM: &str = "cosmic-ext-previewer";
const QUICK_PREVIEW_FLAG: &str = "--quick-preview";
const SHORTCUTS_ID: &str = "com.system76.CosmicSettings.Shortcuts";
/// How long the previewer has to answer a `ShowFile` call, including the bus starting it.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Modifier {
    Super,
    Ctrl,
    Alt,
    Shift,
}

/// The base key of a [`PreviewKey`], limited to what a key event can be matched against.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Base {
    Space,
    Tab,
    Enter,
    /// A letter or digit, lowercase.
    Char(char),
}

/// The key combination that previews the selected file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewKey {
    alt: bool,
    ctrl: bool,
    shift: bool,
    logo: bool,
    base: Base,
}

impl Default for PreviewKey {
    fn default() -> Self {
        PreviewKey {
            alt: true,
            ctrl: false,
            shift: false,
            logo: false,
            base: Base::Space,
        }
    }
}

impl PreviewKey {
    /// The key as the pane hint shows it, in words as libcosmic writes key bindings:
    /// `Alt + Space`, `Super + Shift + Space`.
    pub fn label(&self) -> String {
        let mut out = String::new();
        for (on, word) in [
            (self.logo, "Super"),
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ] {
            if on {
                out.push_str(word);
                out.push('+');
            }
        }
        match &self.base {
            Base::Space => out.push_str("Space"),
            Base::Tab => out.push_str("Tab"),
            Base::Enter => out.push_str("Enter"),
            Base::Char(c) => out.push(c.to_ascii_uppercase()),
        }
        out
    }

    /// Whether this key press, with exactly these modifiers held, is the preview key.
    /// A letter or digit is compared by the Latin key it stands for, so the binding holds
    /// on other layouts and with Shift held.
    pub fn matches(&self, key: &Key, physical: Physical, modifiers: Modifiers) -> bool {
        if modifiers.alt() != self.alt
            || modifiers.control() != self.ctrl
            || modifiers.shift() != self.shift
            || modifiers.logo() != self.logo
        {
            return false;
        }
        match (&self.base, key.as_ref()) {
            (Base::Space, Key::Character(" ")) => true,
            (Base::Tab, Key::Named(Named::Tab)) => true,
            (Base::Enter, Key::Named(Named::Enter)) => true,
            (Base::Char(want), Key::Character(_)) => {
                latin_char(key, physical).is_some_and(|c| c == *want)
                    || digit_key(physical) == Some(*want)
            }
            _ => false,
        }
    }
}

/// What a key event is to the preview key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// The key went down: preview.
    Fresh,
    /// The key is held down and repeating: swallowed, so the field does not type it and
    /// the preview does not toggle again.
    Repeat,
}

impl PreviewKey {
    /// Whether `event` is this key going down (or repeating).
    pub fn press(&self, event: &cosmic::iced::Event) -> Option<Press> {
        use cosmic::iced::{Event, keyboard};
        let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            repeat,
            ..
        }) = event
        else {
            return None;
        };
        self.matches(key, *physical_key, *modifiers)
            .then_some(if *repeat { Press::Repeat } else { Press::Fresh })
    }
}

/// The lowercase Latin letter or character a key press stands for.
fn latin_char(key: &Key, physical: Physical) -> Option<char> {
    key.to_latin(physical).map(|c| c.to_ascii_lowercase())
}

/// The digit on a physical top-row or keypad-less digit key, whatever Shift made of it.
fn digit_key(physical: Physical) -> Option<char> {
    let Physical::Code(code) = physical else {
        return None;
    };
    Some(match code {
        Code::Digit0 => '0',
        Code::Digit1 => '1',
        Code::Digit2 => '2',
        Code::Digit3 => '3',
        Code::Digit4 => '4',
        Code::Digit5 => '5',
        Code::Digit6 => '6',
        Code::Digit7 => '7',
        Code::Digit8 => '8',
        Code::Digit9 => '9',
        _ => return None,
    })
}

/// The key the previewer's quick preview is bound to in the user's custom shortcuts file;
/// Alt+Space when there is no such binding or the file cannot be read.
pub fn preview_key() -> PreviewKey {
    let text = shortcuts_path().and_then(|p| std::fs::read_to_string(p).ok());
    preview_key_in(text.as_deref())
}

/// [`preview_key`] for the text of a custom shortcuts file.
pub fn preview_key_in(text: Option<&str>) -> PreviewKey {
    text.and_then(quick_preview_binding).unwrap_or_default()
}

fn shortcuts_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("cosmic").join(SHORTCUTS_ID).join("v1/custom"))
}

#[derive(Deserialize)]
struct RawBinding {
    #[serde(default)]
    modifiers: Vec<Modifier>,
    /// `key: "space"`: a bare string, not `Some("space")`.
    #[serde(default, deserialize_with = "bare_some")]
    key: Option<String>,
}

fn bare_some<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

#[derive(Deserialize)]
enum RawAction {
    Spawn(String),
}

/// The binding of the first entry that spawns the previewer's quick preview and whose key
/// can be matched against a key event.
fn quick_preview_binding(text: &str) -> Option<PreviewKey> {
    use ron::value::RawValue;
    struct Entries;
    impl<'de> serde::de::Visitor<'de> for Entries {
        type Value = Vec<(String, String)>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a map of shortcuts")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> Result<Self::Value, M::Error> {
            let mut out = Vec::new();
            while let Some((k, v)) = map.next_entry::<&RawValue, &RawValue>()? {
                out.push((k.get_ron().to_string(), v.get_ron().to_string()));
            }
            Ok(out)
        }
    }
    let mut de = ron::Deserializer::from_str(text).ok()?;
    let entries = serde::Deserializer::deserialize_map(&mut de, Entries).ok()?;
    entries.into_iter().find_map(|(binding, action)| {
        let RawAction::Spawn(command) = ron::from_str(&action).ok()?;
        if !is_quick_preview_command(&command) {
            return None;
        }
        key_from_binding(ron::from_str(&binding).ok()?)
    })
}

fn key_from_binding(raw: RawBinding) -> Option<PreviewKey> {
    let name = raw.key?;
    let base = match name.to_ascii_lowercase().as_str() {
        "space" => Base::Space,
        "tab" => Base::Tab,
        "return" => Base::Enter,
        n => {
            let mut chars = n.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphanumeric() => Base::Char(c),
                _ => return None,
            }
        }
    };
    let has = |m| raw.modifiers.contains(&m);
    Some(PreviewKey {
        alt: has(Modifier::Alt),
        ctrl: has(Modifier::Ctrl),
        shift: has(Modifier::Shift),
        logo: has(Modifier::Super),
        base,
    })
}

/// Whether a shortcut command runs the previewer's quick preview: its program is
/// `cosmic-ext-previewer` (any directory) and one argument is `--quick-preview`.
fn is_quick_preview_command(command: &str) -> bool {
    let words = shell_words(command);
    words
        .first()
        .is_some_and(|w| Path::new(w).file_name().is_some_and(|n| n == PROGRAM))
        && words.iter().skip(1).any(|w| w == QUICK_PREVIEW_FLAG)
}

/// Splits on whitespace the way `/bin/sh` does for single quotes and backslashes, which is
/// all the shortcut command is written with.
fn shell_words(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut quoted = false;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if !quoted => {
                if let Some(next) = chars.next() {
                    word.push(next);
                    started = true;
                }
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// Whether the previewer is installed; decided once at startup.
pub fn installed() -> bool {
    crate::thumbnails::previewer_installed()
}

/// What to run when the D-Bus call fails.
pub fn fallback_argv(path: &Path) -> Vec<String> {
    vec![PROGRAM.to_string(), path.to_string_lossy().into_owned()]
}

/// Asks the running (or D-Bus activated) previewer to show `path`; the same file again
/// closes it. Blocks on the bus: call it off the UI thread. Only when no previewer is there
/// to answer, starts `cosmic-ext-previewer <path>` instead.
pub fn show(path: &Path) {
    let error = match show_over_dbus(path) {
        Ok(()) => {
            cosmic_ext_log::debug!("previewer", "previewer: ShowFile sent");
            return;
        }
        Err(e) => e,
    };
    if !service_absent(&error) {
        cosmic_ext_log::error!("preview-failed", "The previewer answered with an error");
        return;
    }
    cosmic_ext_log::debug!("previewer", "previewer is not running; spawning it");
    let argv = fallback_argv(path);
    let started = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    match started {
        Ok(mut child) => {
            // Reaped so it does not linger as a zombie.
            std::thread::spawn(move || child.wait());
        }
        Err(e) => cosmic_ext_log::error!(
            "preview-failed",
            "The previewer could not be started: {:?}",
            e.kind()
        ),
    }
}

/// Whether a failed call means nobody is there to show the file: the bus does not know the
/// name or could not start its owner, or there is no session bus. An error from a previewer
/// that did answer is not, and neither is silence: the bus still delivers the call to a
/// previewer that is slow to start, so spawning one as well would open the file twice.
fn service_absent(error: &zbus::Error) -> bool {
    use zbus::Error::{Address, Connection, FDO, Handshake, InputOutput, MethodError};
    use zbus::fdo::Error as Fdo;
    match error {
        MethodError(name, ..) => {
            matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.ServiceUnknown"
                    | "org.freedesktop.DBus.Error.NameHasNoOwner"
            ) || name
                .as_str()
                .starts_with("org.freedesktop.DBus.Error.Spawn.")
        }
        FDO(e) => matches!(**e, Fdo::ServiceUnknown(_) | Fdo::NameHasNoOwner(_)),
        InputOutput(e) => e.kind() != std::io::ErrorKind::TimedOut,
        Address(_) | Connection(..) | Handshake(_) => true,
        _ => false,
    }
}

/// The previewer's bus name, object and interface: as it is named now, then as it was before its ID changed.
const SERVICES: [(&str, &str, &str); 2] = [
    (
        "dev.kuiperbelt.Previewer",
        "/dev/kuiperbelt/Previewer",
        "dev.kuiperbelt.Previewer1",
    ),
    (
        "io.github.prestonbrown.cosmic-ext-previewer",
        "/io/github/prestonbrown/cosmic_ext_previewer",
        "io.github.prestonbrown.cosmic_ext_previewer1",
    ),
];

fn show_over_dbus(path: &Path) -> zbus::Result<()> {
    let connection = zbus::blocking::connection::Builder::session()?
        .method_timeout(CALL_TIMEOUT)
        .build()?;
    show_on(&connection, path)
}

/// Calls the first of [`SERVICES`] that is there. The error is the last one's when none is.
fn show_on(connection: &zbus::blocking::Connection, path: &Path) -> zbus::Result<()> {
    let body = (crate::thumbnails::file_uri(path), "");
    let call = |(name, object, interface): (&str, &str, &str)| {
        connection
            .call_method(Some(name), object, Some(interface), "ShowFile", &body)
            .map(drop)
    };
    let [now, before] = SERVICES;
    match call(now) {
        Err(e) if service_absent(&e) => call(before),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn ch(c: &str) -> Key {
        Key::Character(c.into())
    }

    fn code(c: Code) -> Physical {
        Physical::Code(c)
    }

    #[test]
    fn a_moved_binding_wins_and_other_spawns_are_ignored() {
        let text = r#"{
            (modifiers: [Alt, Shift], key: "4"): System(Screenshot),
            (modifiers: [Super], key: "e"): Spawn("cosmic-files"),
            (modifiers: [Super, Shift], key: "space", description: Some("Quick preview (cosmic-ext-previewer)")): Spawn("/usr/bin/cosmic-ext-previewer --quick-preview"),
        }"#;
        let key = preview_key_in(Some(text));
        assert_eq!(key.label(), "Super+Shift+Space");
        let space = code(Code::Space);
        assert!(key.matches(&ch(" "), space, Modifiers::SHIFT | Modifiers::LOGO));
        assert!(!key.matches(&ch(" "), space, Modifiers::ALT));
    }

    #[test]
    fn modifiers_must_match_exactly_one_at_a_time() {
        let key = PreviewKey::default();
        let space = code(Code::Space);
        assert!(key.matches(&ch(" "), space, Modifiers::ALT));
        assert!(!key.matches(&ch(" "), space, Modifiers::empty()));
        assert!(!key.matches(&ch(" "), space, Modifiers::ALT | Modifiers::CTRL));
        assert!(!key.matches(&ch(" "), space, Modifiers::ALT | Modifiers::SHIFT));
        assert!(!key.matches(&ch(" "), space, Modifiers::ALT | Modifiers::LOGO));
        assert!(!key.matches(&ch("y"), code(Code::KeyY), Modifiers::ALT));
        let shifted = preview_key_in(Some(
            r#"{(modifiers: [Shift], key: "space"): Spawn("cosmic-ext-previewer --quick-preview")}"#,
        ));
        assert!(shifted.matches(&ch(" "), space, Modifiers::SHIFT));
        assert!(!shifted.matches(&ch(" "), space, Modifiers::empty()));
        let logo = preview_key_in(Some(
            r#"{(modifiers: [Super], key: "space"): Spawn("cosmic-ext-previewer --quick-preview")}"#,
        ));
        assert!(logo.matches(&ch(" "), space, Modifiers::LOGO));
        assert!(!logo.matches(&ch(" "), space, Modifiers::empty()));
    }

    /// Answers `ShowFile` and counts the calls.
    struct Now(Arc<std::sync::atomic::AtomicUsize>);
    struct Before(Arc<std::sync::atomic::AtomicUsize>);

    #[zbus::interface(name = "dev.kuiperbelt.Previewer1")]
    impl Now {
        fn show_file(&self, _uri: &str, _token: &str) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[zbus::interface(name = "io.github.prestonbrown.cosmic_ext_previewer1")]
    impl Before {
        fn show_file(&self, _uri: &str, _token: &str) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn a_previewer_is_called_by_its_new_name_and_else_by_its_old_one() {
        use zbus::blocking::connection::Builder;
        let bus = crate::ai::private_bus::PrivateBus::empty();
        let open = || Builder::address(bus.address.as_str()).unwrap();
        let caller = open().build().unwrap();
        let [now_calls, before_calls] =
            [0, 0].map(|n| Arc::new(std::sync::atomic::AtomicUsize::new(n)));
        let counts =
            || [&now_calls, &before_calls].map(|n| n.load(std::sync::atomic::Ordering::SeqCst));
        let show = || show_on(&caller, Path::new("/x/a.pdf"));

        assert!(service_absent(&show().unwrap_err()));
        let _before = open()
            .name("io.github.prestonbrown.cosmic-ext-previewer")
            .unwrap()
            .serve_at(
                "/io/github/prestonbrown/cosmic_ext_previewer",
                Before(before_calls.clone()),
            )
            .unwrap()
            .build()
            .unwrap();
        show().unwrap();
        assert_eq!(counts(), [0, 1]);
        let _now = open()
            .name("dev.kuiperbelt.Previewer")
            .unwrap()
            .serve_at("/dev/kuiperbelt/Previewer", Now(now_calls.clone()))
            .unwrap()
            .build()
            .unwrap();
        show().unwrap();
        assert_eq!(counts(), [1, 1]);
    }
}
