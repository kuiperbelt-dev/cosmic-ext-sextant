//! What goes by the app's ID, taken over from the one before: the settings, and the user's own login item.

use cosmic_ext_new_id::{Carried, LoginItem, carry, carry_login_item, home_folders, xdg};

use crate::app::APP_ID;

/// The ID up to version 0.8.0. A service started at login under it runs in a unit of that name until the next login.
pub const BEFORE: &str = "io.github.prestonbrown.cosmic-ext-sextant";

/// Call before anything reads the settings. False: this is the service, started at login although the user has turned
/// that off under the earlier ID, and it has to end.
pub fn take_over(command: Option<&str>) -> bool {
    if let Carried::Failed(_) = carry(&home_folders(BEFORE, APP_ID)) {
        cosmic_ext_log::warning!(
            "settings-not-carried",
            "The settings of the earlier version were not taken over"
        );
    }
    // Every command comes here, so only a login before any other start finds the item still to be taken over: a
    // service that the Super key or a client starts never ends here.
    match xdg("XDG_CONFIG_HOME", ".config").map(|config| carry_login_item(&config, BEFORE, APP_ID))
    {
        Some(Ok(LoginItem::Off)) => command != Some("serve"),
        Some(Err(_)) => {
            cosmic_ext_log::warning!(
                "login-item-not-carried",
                "The login item of the earlier version was not taken over"
            );
            true
        }
        _ => true,
    }
}
