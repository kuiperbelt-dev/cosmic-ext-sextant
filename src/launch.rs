//! Starts programs detached from the service, each app in its own systemd scope,
//! `app-cosmic-<id>-<pid>.scope`, the name `providers::programs` reads back. `token` is
//! the xdg-activation token that lets what starts come to the front.

use std::process::Command;

use zbus::zvariant::{OwnedValue, Value};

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
    scoped(&argv, id, token).await;
}

/// Starts `argv`, as it is, in the scope of the app `id`.
pub async fn scoped(argv: &[String], id: &str, token: Option<&str>) {
    let Some((program, args)) = argv.split_first() else {
        return;
    };
    let mut command = Command::new(program);
    command.args(args);
    crate::activation::with_token(&mut command, token);
    let Some(pid) = cosmic_launch::process::spawn(command).await else {
        crate::log(&format!("could not start {id}"));
        return;
    };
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

/// Starts `command` on its own, returning whether it started.
pub async fn detached(command: Command) -> bool {
    cosmic_launch::process::spawn(command).await.is_some()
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
    use super::argv;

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
}
