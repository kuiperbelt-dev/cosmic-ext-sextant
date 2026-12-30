//! The command-line surface that needs no service and no display.

use std::process::Command;

/// The program in a made-up home: every command looks for settings to take over.
fn sextant() -> (Command, tempfile::TempDir) {
    let home = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_cosmic-ext-sextant"));
    command.env("HOME", home.path());
    command.env("KUIPERBELT_LOG", "stderr");
    for variable in ["XDG_CONFIG_HOME", "XDG_STATE_HOME", "XDG_DATA_HOME"] {
        command.env_remove(variable);
    }
    (command, home)
}

#[test]
fn without_a_compositor_serve_and_toggle_say_so_in_one_line_and_fail() {
    let dir = std::env::temp_dir().join(format!("sextant-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("s.sock");
    for cmd in ["serve", "toggle"] {
        let (mut command, _home) = sextant();
        let out = command
            .arg(cmd)
            .env("SEXTANT_SOCKET", &sock)
            .env("XDG_RUNTIME_DIR", &dir)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .output()
            .expect("run the binary");
        assert_eq!(out.status.code(), Some(1), "{cmd}");
        let err = String::from_utf8_lossy(&out.stderr);
        let errors: Vec<&str> = err.lines().filter(|l| l.contains(" error: ")).collect();
        assert_eq!(errors.len(), 1, "{cmd}: {err}");
        assert!(errors[0].contains("Wayland"), "{cmd}: {err}");
        assert!(!err.contains("panicked"), "{cmd}: {err}");
        assert!(!sock.exists(), "{cmd} left a socket behind");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
