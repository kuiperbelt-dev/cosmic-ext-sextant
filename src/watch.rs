//! Starts a program on its own and watches its first seconds: one that ends with an error
//! then is reported, so that nothing Sextant was asked to start fails unseen. Those that
//! run on are all waited for by one thread, so none stays behind as a zombie.

use std::io::{Read, Seek, SeekFrom};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::ipc::log;

/// How long after its start a program's failure still counts as not having opened.
pub const WINDOW: Duration = Duration::from_secs(10);
/// How often what a program left running has written to its error output is dropped.
const EMPTY_EVERY: Duration = Duration::from_secs(30);
/// The most of a program's error output that goes to the log.
const LOGGED: usize = 600;
const NO_FLATPAK: &str =
    "Flatpak apps can't start right now. Signing out and in again usually fixes it.";

/// What to tell when a program fails.
pub struct Report {
    /// The notification's line: "Brave didn't open".
    pub summary: String,
    /// What was searched for or opened; left out of the log.
    pub private: Vec<String>,
}

/// Starts `command` in a session of its own, returning its process ID. `tell` gets a
/// notification's two lines when it cannot start, or ends with an error within `window`.
pub fn spawn(
    mut command: Command,
    report: Report,
    window: Duration,
    tell: impl FnOnce(&str, &str) + Send + 'static,
) -> Option<u32> {
    let errors = error_file();
    command.stdin(Stdio::null()).stdout(Stdio::null());
    match errors.as_ref().and_then(|f| f.try_clone().ok()) {
        Some(file) => command.stderr(file),
        None => command.stderr(Stdio::null()),
    };
    // SAFETY: setsid is async-signal-safe.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let flatpak = is_flatpak(&command);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => {
            log(&format!("could not start a program: {e}"));
            tell(&report.summary, "");
            return None;
        }
    };
    let pid = child.id();
    let started = Instant::now();
    let watch = move || {
        let mut errors = errors;
        while started.elapsed() < window {
            match child.try_wait() {
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Ok(Some(status)) if failed(status) => {
                    let said = errors.as_mut().map(read).unwrap_or_default();
                    log(&format!(
                        "a started program ended with {status}: {}",
                        for_log(&said, &report.private)
                    ));
                    let body = if flatpak && sandbox_missing(&said) {
                        NO_FLATPAK
                    } else {
                        ""
                    };
                    tell(&report.summary, body);
                    return;
                }
                _ => return,
            }
        }
        leave_running(child, errors);
    };
    if let Err(e) = std::thread::Builder::new()
        .name("started".into())
        .spawn(watch)
    {
        log(&format!("cannot watch a started program: {e}"));
    }
    Some(pid)
}

/// A program that outlived its start, with its error output.
type Running = (Child, Option<std::fs::File>);

/// The programs still running; `None` while no thread waits for them.
static RUNNING: Mutex<Option<Vec<Running>>> = Mutex::new(None);

/// Hands a program that runs on to the one thread that reaps them all, started when
/// there is none and ending with the last program.
fn leave_running(child: Child, errors: Option<std::fs::File>) {
    let Ok(mut running) = RUNNING.lock() else {
        return;
    };
    if let Some(list) = running.as_mut() {
        list.push((child, errors));
        return;
    }
    *running = Some(vec![(child, errors)]);
    if let Err(e) = std::thread::Builder::new()
        .name("reaper".into())
        .spawn(reap)
    {
        log(&format!("cannot wait for started programs: {e}"));
        *running = None;
    }
}

fn reap() {
    let mut emptied = Instant::now() - EMPTY_EVERY;
    loop {
        {
            let Ok(mut running) = RUNNING.lock() else {
                return;
            };
            let Some(list) = running.as_mut() else {
                return;
            };
            list.retain_mut(|(child, _)| matches!(child.try_wait(), Ok(None)));
            if list.is_empty() {
                *running = None;
                return;
            }
            // Their error output is dropped now and then, so it takes no room.
            if emptied.elapsed() >= EMPTY_EVERY {
                for file in list.iter().filter_map(|(_, errors)| errors.as_ref()) {
                    let _ = file.set_len(0);
                }
                emptied = Instant::now();
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Flatpak's sandbox could not be set up: the desktop's document folder is gone.
fn sandbox_missing(said: &str) -> bool {
    said.lines()
        .any(|l| l.starts_with("bwrap: Can't find source path") && l.contains("/doc/by-app"))
}

/// A file in memory for a program's error output. Unlike a pipe, the program can go on
/// writing to it after Sextant has stopped.
fn error_file() -> Option<std::fs::File> {
    // SAFETY: the name is a C string; a descriptor that comes back is owned by the File.
    let fd = unsafe { libc::memfd_create(c"sextant-started".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    // Writes keep going to the end after the file is emptied.
    unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETFL, libc::O_APPEND) };
    Some(file)
}

fn read(file: &mut std::fs::File) -> String {
    let mut bytes = Vec::new();
    let from = file
        .metadata()
        .map_or(0, |m| m.len().saturating_sub(4 * LOGGED as u64));
    let _ = file.seek(SeekFrom::Start(from));
    let _ = file.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether a program ended badly. One that was told to stop did not fail.
fn failed(status: ExitStatus) -> bool {
    match status.signal() {
        Some(signal) => {
            ![libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGKILL].contains(&signal)
        }
        None => !status.success(),
    }
}

fn is_flatpak(command: &Command) -> bool {
    std::path::Path::new(command.get_program())
        .file_name()
        .is_some_and(|n| n == "flatpak")
}

/// The end of the error output on one line, without what was searched for or opened.
fn for_log(said: &str, private: &[String]) -> String {
    let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut line = lines[lines.len().saturating_sub(5)..].join(" | ");
    for p in private.iter().filter(|p| !p.is_empty()) {
        line = line.replace(p.as_str(), "…");
    }
    let skip = line.chars().count().saturating_sub(LOGGED);
    line.chars().skip(skip).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    const SOON: Duration = Duration::from_secs(5);

    fn sh(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    fn report() -> Report {
        Report {
            summary: "Maker didn't open".into(),
            private: Vec::new(),
        }
    }

    /// The process ID, and what was told within two seconds of the program's end or of
    /// `window`.
    fn run(command: Command, window: Duration) -> (Option<u32>, Option<(String, String)>) {
        let (tx, rx) = mpsc::channel();
        let pid = spawn(command, report(), window, move |summary, body| {
            let _ = tx.send((summary.to_string(), body.to_string()));
        });
        (pid, rx.recv_timeout(SOON).ok())
    }

    fn gone(pid: u32) -> bool {
        (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(30));
            !std::path::Path::new(&format!("/proc/{pid}")).exists()
        })
    }

    #[test]
    fn an_error_at_the_start_is_told_and_leaves_no_zombie() {
        let (pid, told) = run(sh("echo broken >&2; exit 3"), SOON);
        assert_eq!(told, Some(("Maker didn't open".into(), String::new())));
        assert!(gone(pid.unwrap()));
    }

    #[test]
    fn a_crash_is_told_and_a_stop_is_not() {
        assert!(run(sh("kill -SEGV $$"), SOON).1.is_some());
        assert_eq!(run(sh("kill -TERM $$"), SOON).1, None);
    }

    #[test]
    fn a_program_that_ends_well_is_left_alone() {
        let (pid, told) = run(sh("echo noise >&2"), SOON);
        assert_eq!(told, None);
        assert!(gone(pid.unwrap()));
    }

    #[test]
    fn one_that_fails_after_the_window_is_left_alone_and_still_reaped() {
        let (pid, told) = run(sh("sleep 1; exit 1"), Duration::from_millis(200));
        assert_eq!(told, None);
        assert!(gone(pid.unwrap()));
    }

    #[test]
    fn a_started_program_leads_its_own_session() {
        let pid = spawn(sh("sleep 2"), report(), SOON, |_, _| {}).unwrap();
        // SAFETY: getsid only reads.
        assert_eq!(unsafe { libc::getsid(pid as i32) }, pid as i32);
    }

    #[test]
    fn a_program_that_is_not_there_is_told() {
        let (pid, told) = run(Command::new("/nonexistent/maker"), SOON);
        assert_eq!(pid, None);
        assert!(told.is_some());
    }

    #[test]
    fn a_flatpak_whose_sandbox_fails_is_explained() {
        let dir = tempfile::tempdir().unwrap();
        let flatpak = dir.path().join("flatpak");
        // A link, so no file just written is run.
        std::os::unix::fs::symlink("/bin/sh", &flatpak).unwrap();
        let fail = |said: &str| {
            let mut command = Command::new(&flatpak);
            command.args(["-c", r#"printf '%s\n' "$1" >&2; exit 1"#, "sh", said]);
            run(command, SOON).1.unwrap().1
        };
        let gone =
            "bwrap: Can't find source path /run/user/0/doc/by-app/a.b: No such file or directory";
        assert_eq!(fail(gone), NO_FLATPAK);
        assert_eq!(
            fail("bwrap: Can't find source path /opt/x: No such file"),
            ""
        );
        assert_eq!(fail("error: app not installed"), "");
    }

    #[test]
    fn the_log_line_leaves_out_what_was_searched_for() {
        let said = "one\n\nfailed on secret words\n";
        assert_eq!(
            for_log(said, &["secret words".to_string()]),
            "one | failed on …"
        );
    }
}
