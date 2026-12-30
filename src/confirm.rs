//! "Empty Trash" asks inside the panel before anything is deleted: the question in the
//! chips' place, and two rows, Delete and Cancel.

use cosmic::widget::icon;

use crate::providers::{Item, Kind, ProviderId};

pub const DELETE_KEY: &str = "trash:delete";
pub const CANCEL_KEY: &str = "trash:cancel";

/// What the line over the two rows asks. `count` is None when it could not be found out.
pub fn question(count: Option<usize>) -> String {
    match count {
        Some(n) => fl!("confirm-count", count = n),
        None => fl!("confirm-all"),
    }
}

/// Delete, then Cancel.
pub fn rows() -> Vec<Item> {
    [
        (DELETE_KEY, fl!("confirm-delete"), "edit-delete"),
        (CANCEL_KEY, fl!("confirm-cancel"), "window-close"),
    ]
    .into_iter()
    .map(|(key, title, name)| Item {
        provider: ProviderId::Actions,
        key: key.to_string(),
        title,
        subtitle: None,
        icon: Some(icon::from_name(name).size(32).handle()),
        score: 0,
        kind: Kind::Action,
        extra: Default::default(),
    })
    .collect()
}

/// How many things are in the trash, on every drive; None if `gio` cannot say.
pub fn count_trash() -> Option<usize> {
    let listed = std::process::Command::new("gio")
        .args(["trash", "--list"])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(listed.stdout.iter().filter(|b| **b == b'\n').count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_is_selected_and_delete_waits_to_be_chosen() {
        let rows = rows();
        assert_eq!(rows[0].title, "Delete");
        let selected = crate::app::default_selection(&rows);
        assert_eq!(rows[selected].title, "Cancel");
        assert!(crate::providers::cautious(&rows[0]));
    }
}
