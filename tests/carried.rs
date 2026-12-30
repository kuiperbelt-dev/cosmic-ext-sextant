//! The first start under the new ID, as the program does it, in a made-up home.

use std::fs;
use std::path::Path;
use std::process::Command;

const OLD: &str = "io.github.prestonbrown.cosmic-ext-sextant";
const NEW: &str = "dev.kuiperbelt.Sextant";

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// Runs the program with nothing of the real session: no display, no bus, and a socket of its own.
fn sextant(home: &Path, argument: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_cosmic-ext-sextant"))
        .arg(argument)
        .env_clear()
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", home)
        .env("SEXTANT_SOCKET", home.join("sextant.sock"))
        .env("SEXTANT_NO_START", "1")
        .env("KUIPERBELT_LOG", "stderr")
        .output()
        .unwrap()
}

/// A setting and a login item that the user has turned off.
fn earlier(home: &Path) {
    let config = home.join(".config");
    put(
        &config.join(format!("cosmic/{OLD}/v1/clipboard_keep_days")),
        "7",
    );
    put(
        &config.join(format!("autostart/{OLD}.desktop")),
        "[Desktop Entry]\nHidden=true\n",
    );
}

#[test]
fn any_first_start_takes_the_settings_and_the_login_item_along() {
    let home = tempfile::tempdir().unwrap();
    earlier(home.path());
    assert!(sextant(home.path(), "--version").status.success());
    let config = home.path().join(".config");
    for id in [OLD, NEW] {
        assert_eq!(
            read(&config.join(format!("cosmic/{id}/v1/clipboard_keep_days"))),
            "7"
        );
        let item = read(&config.join(format!("autostart/{id}.desktop")));
        assert!(item.contains("Hidden=true"), "{id}");
    }
}

#[test]
fn a_login_start_that_the_user_had_turned_off_ends() {
    let home = tempfile::tempdir().unwrap();
    earlier(home.path());
    // Without the login item's word the service would go on and fail for want of a desktop.
    let output = sextant(home.path(), "serve");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let item = home.path().join(format!(".config/autostart/{NEW}.desktop"));
    assert!(read(&item).contains("Hidden=true"));
}

#[test]
fn a_login_item_left_on_takes_the_new_name_and_the_service_goes_on() {
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join(".config/autostart");
    put(
        &config.join(format!("{OLD}.desktop")),
        "[Desktop Entry]\nName=Mine\n",
    );
    // It goes on, to find that there is no desktop to draw on.
    assert!(!sextant(home.path(), "serve").status.success());
    assert!(read(&config.join(format!("{NEW}.desktop"))).contains("Name=Mine"));
    assert!(!config.join(format!("{OLD}.desktop")).exists());
}
