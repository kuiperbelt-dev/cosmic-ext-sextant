//! The desktop's choice between a 12-hour and a 24-hour clock, as COSMIC's time applet has it.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static MILITARY: AtomicBool = AtomicBool::new(false);

/// Reads the choice. 12-hour unless the desktop says otherwise, as COSMIC does.
fn read(config_home: &Path) -> bool {
    let file = config_home.join("cosmic/com.system76.CosmicAppletTime/v1/military_time");
    std::fs::read_to_string(file).is_ok_and(|s| s.trim() == "true")
}

/// Takes up the choice as it is now.
pub fn refresh(config_home: &Path) {
    MILITARY.store(read(config_home), Ordering::Relaxed);
}

/// Whether the clock is a 24-hour one.
pub fn military() -> bool {
    MILITARY.load(Ordering::Relaxed)
}

/// A "23:00" as the desktop writes it; anything else unchanged.
pub fn on_clock(time: &str, military: bool) -> String {
    let parts = time
        .split_once(':')
        .and_then(|(h, m)| Some((h.parse::<u32>().ok()?, m)))
        .filter(|(h, m)| *h < 24 && m.len() == 2);
    match parts {
        Some((h, m)) if !military => {
            let half = if h < 12 { "AM" } else { "PM" };
            format!("{}:{m} {half}", (h + 11) % 12 + 1)
        }
        _ => time.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_applets_setting_decides_and_twelve_hours_is_the_default() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!read(dir.path()));
        let v1 = dir.path().join("cosmic/com.system76.CosmicAppletTime/v1");
        std::fs::create_dir_all(&v1).unwrap();
        std::fs::write(v1.join("military_time"), "true").unwrap();
        assert!(read(dir.path()));
        std::fs::write(v1.join("military_time"), "false").unwrap();
        assert!(!read(dir.path()));
    }

    #[test]
    fn a_time_is_written_on_the_desktops_clock() {
        assert_eq!(on_clock("23:00", false), "11:00 PM");
        assert_eq!(on_clock("00:05", false), "12:05 AM");
        assert_eq!(on_clock("12:00", false), "12:00 PM");
        assert_eq!(on_clock("23:00", true), "23:00");
        assert_eq!(on_clock("soon", false), "soon");
    }
}
