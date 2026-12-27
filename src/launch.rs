//! Starts programs detached from the service, each app in its own systemd scope,
//! `app-cosmic-<id>-<pid>.scope`, the name `providers::programs` reads back. `token` is
//! the xdg-activation token that lets what starts come to the front. A start that fails
//! is said in a notification.

use std::path::Path;
use std::process::Command;

use zbus::zvariant::{OwnedValue, Value};

use crate::browser::Places;
use crate::watch::{self, Report};

/// What runs for a desktop entry's Exec line, inside `terminal` when the entry asks for
/// one. Field codes are dropped: nothing is handed to the app. `None` for a line that
/// names no program.
fn argv(exec: &str, terminal: Option<&str>) -> Option<Vec<String>> {
    let line = match terminal {
        Some(terminal) => format!("{terminal} -e {exec}"),
        None => exec.to_string(),
    };
    let mut words = shlex::Shlex::new(&line);
    let program = words.next().filter(|p| !p.contains('='))?;
    Some(
        std::iter::once(program)
            .chain(words.filter(|word| !word.starts_with('%')))
            .collect(),
    )
}

/// Starts the app `id` from its Exec line.
pub async fn app(exec: &str, id: &str, in_terminal: bool, token: Option<&str>) {
    let terminal = in_terminal.then(|| {
        crate::command_run::cosmic_terminal(&crate::superkey::config_home())
            .unwrap_or_else(|| "cosmic-term".into())
    });
    let Some(argv) = argv(exec, terminal.as_deref()) else {
        return;
    };
    let name = if id == crate::providers::programs::table::COMMAND_UNIT {
        "The terminal".to_string()
    } else {
        Places::from_env()
            .entry(id)
            .and_then(|e| e.name)
            .unwrap_or_else(|| id.to_string())
    };
    let report = Report {
        summary: did_not_open(&name),
        private: Vec::new(),
    };
    start(&argv, id, report, token).await;
}

fn did_not_open(name: &str) -> String {
    format!("{name} didn't open")
}

/// Runs `argv` as it is: a system action, a program's own page, emptying the trash.
/// `xdg-open` of a target goes by [`open`].
pub async fn run(argv: &[String], token: Option<&str>) {
    if let [program, target] = argv
        && program == "xdg-open"
    {
        return open(target, token).await;
    }
    let Some(program) = argv.first() else {
        return;
    };
    let program = Path::new(program)
        .file_name()
        .map_or_else(|| program.clone(), |n| n.to_string_lossy().into_owned());
    let summary = match program.as_str() {
        "gio" => "Couldn't empty the trash".to_string(),
        "cosmic-settings" => did_not_open("Settings"),
        "cosmic-files" => did_not_open("Files"),
        _ if argv.get(1).is_some_and(|a| a == "settings") => did_not_open("Settings"),
        other => did_not_open(other),
    };
    let report = Report {
        summary,
        private: Vec::new(),
    };
    start(argv, &program, report, token).await;
}

/// Opens a file, folder or address with its default app.
pub async fn open(target: &str, token: Option<&str>) {
    let found = {
        let target = target.to_string();
        tokio::task::spawn_blocking(move || handler(&target)).await
    };
    let found = found.unwrap_or_default();
    let (argv, id, summary) = match found {
        Some(app) => {
            let summary = match scheme(target) {
                Some(_) => did_not_open(&app.name),
                None => could_not_open(target),
            };
            (app.argv, app.id, summary)
        }
        // Nothing is known to open it: let xdg-open try, and say why it cannot.
        None => (
            vec!["xdg-open".to_string(), target.to_string()],
            "xdg-open".to_string(),
            could_not_open(target),
        ),
    };
    let report = Report {
        summary,
        private: vec![target.to_string()],
    };
    start(&argv, &id, report, token).await;
}

/// The address's scheme; `None` for a file's path.
fn scheme(target: &str) -> Option<&str> {
    let (scheme, _) = target.split_once(':')?;
    let valid = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c));
    valid.then_some(scheme)
}

fn could_not_open(target: &str) -> String {
    match scheme(target) {
        Some("http" | "https") => "Couldn't open the link".to_string(),
        Some("mailto") => "Couldn't open a new email".to_string(),
        _ => {
            let name = Path::new(target)
                .file_name()
                .map_or_else(|| target.into(), |n| n.to_string_lossy());
            format!("Couldn't open {name}")
        }
    }
}

struct Handler {
    argv: Vec<String>,
    id: String,
    name: String,
}

/// The default app for `target` and how to start it on it. Runs `gio`: off the UI thread.
fn handler(target: &str) -> Option<Handler> {
    let openers = match scheme(target) {
        Some(scheme) => crate::open_with::openers_of_type(&format!("x-scheme-handler/{scheme}")),
        None => crate::open_with::openers(Path::new(target)),
    };
    let id = openers
        .has_default
        .then(|| openers.ids.into_iter().next())??;
    let entry = Places::from_env().entry(&id)?;
    let exec = entry.exec?;
    let uri = match scheme(target) {
        Some(_) => target.to_string(),
        None => crate::thumbnails::file_uri(Path::new(target)),
    };
    let mut argv = crate::open_with::argv_for(&exec, target, &uri)?;
    if entry.terminal {
        let terminal = crate::command_run::cosmic_terminal(&crate::superkey::config_home())
            .unwrap_or_else(|| "cosmic-term".into());
        argv = [terminal, "-e".to_string()]
            .into_iter()
            .chain(argv)
            .collect();
    }
    Some(Handler {
        argv,
        name: entry.name.unwrap_or_else(|| id.clone()),
        id,
    })
}

/// Starts `argv`, as it is, in the scope of the app `id`, and watches its start.
pub async fn start(argv: &[String], id: &str, report: Report, token: Option<&str>) {
    let Some((program, args)) = argv.split_first() else {
        return;
    };
    let mut command = Command::new(program);
    command.args(args);
    crate::activation::with_token(&mut command, token);
    let tell = |summary: &str, body: &str| crate::notify::say(summary, body);
    // The notification's call blocks: none of it belongs on the async threads.
    let id_owned = id.to_string();
    let pid =
        tokio::task::spawn_blocking(move || watch::spawn(command, report, watch::WINDOW, tell))
            .await
            .ok()
            .flatten();
    let Some(pid) = pid else {
        return;
    };
    let id = id_owned;
    if let Ok(session) = zbus::Connection::session().await
        && let Ok(systemd) = SystemdProxy::new(&session).await
    {
        let property = |name: &str, value: Value<'_>| {
            Some((name.to_string(), OwnedValue::try_from(value).ok()?))
        };
        let properties: Vec<(String, OwnedValue)> = [
            property("Description", Value::from("Application launched by COSMIC")),
            property("PIDs", Value::from(vec![pid])),
            property("CollectMode", Value::from("inactive-or-failed")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let unit = format!("app-cosmic-{id}-{pid}.scope");
        let _ = systemd
            .start_transient_unit(&unit, "fail", &properties, &[])
            .await;
    }
}

#[zbus::proxy(
    interface = "org.freedesktop.systemd1.Manager",
    default_service = "org.freedesktop.systemd1",
    default_path = "/org/freedesktop/systemd1"
)]
trait Systemd {
    async fn start_transient_unit(
        &self,
        name: &str,
        mode: &str,
        properties: &[(String, OwnedValue)],
        aux: &[(String, Vec<(String, OwnedValue)>)],
    ) -> zbus::Result<zbus::zvariant::OwnedObjectPath>;
}

#[cfg(test)]
mod tests {
    use super::{argv, could_not_open, scheme};

    #[test]
    fn an_exec_line_keeps_its_arguments_and_loses_its_field_codes() {
        assert_eq!(
            argv(r#"viewer --name "My Files" %U --new-window %i"#, None).unwrap(),
            ["viewer", "--name", "My Files", "--new-window"]
        );
    }

    #[test]
    fn a_terminal_app_runs_inside_the_terminal() {
        assert_eq!(
            argv("htop -d 5 %F", Some("ghostty --title=top")).unwrap(),
            ["ghostty", "--title=top", "-e", "htop", "-d", "5"]
        );
    }

    #[test]
    fn a_line_that_names_no_program_starts_nothing() {
        assert_eq!(argv("", None), None);
        assert_eq!(argv("LANG=C viewer", None), None);
    }

    #[test]
    fn a_path_has_no_scheme() {
        assert_eq!(scheme("https://example.org/a"), Some("https"));
        assert_eq!(scheme("mailto:ada@home.example"), Some("mailto"));
        assert_eq!(scheme("/home/u/a:b.txt"), None);
    }

    #[test]
    fn what_could_not_be_opened_is_named_by_its_file() {
        assert_eq!(
            could_not_open("/home/u/Tax 2026.pdf"),
            "Couldn't open Tax 2026.pdf"
        );
        assert_eq!(
            could_not_open("https://example.org/?q=x"),
            "Couldn't open the link"
        );
        assert_eq!(
            could_not_open("mailto:a@b.example"),
            "Couldn't open a new email"
        );
    }
}
