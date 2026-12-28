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
