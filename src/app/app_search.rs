//! Asking other apps for matches and opening one of them.

use std::sync::Arc;

use cosmic::app::Task;

use super::{Message, Sextant, selection_after_late_rows};
use crate::providers::Kind;
use crate::providers::app_search::{self, Bus, Found, Resting, Searchable};

#[derive(Default)]
pub(super) struct AppSearch {
    pub(super) apps: Vec<Arc<Searchable>>,
    resting: Resting,
    bus: Bus,
    /// The words of the query the apps are asked for.
    terms: Vec<String>,
    /// Files whose rows an app's result has taken in this search.
    taken: Vec<String>,
}

/// Reads which apps answer searches, off the UI thread.
pub(super) fn load() -> Task<Message> {
    cosmic::task::future(async {
        let apps = tokio::task::spawn_blocking(app_search::installed).await;
        Message::SearchableApps(apps.unwrap_or_default())
    })
}

impl Sextant {
    /// Waits for typing to rest before asking apps about search `n`.
    pub(super) fn apps_later(&mut self, n: u64) -> Option<Task<Message>> {
        self.app_search.taken.clear();
        self.app_search.terms = app_search::terms(&self.query, self.mode)?;
        let (on, off) = (&self.config.apps_on, &self.config.apps_off);
        if !self.app_search.apps.iter().any(|a| a.on(on, off)) {
            return None;
        }
        Some(cosmic::task::future(async move {
            tokio::time::sleep(app_search::PAUSE).await;
            Message::AskApps(n)
        }))
    }

    /// Asks every app that is on, all at once.
    pub(super) fn ask_apps(&mut self, n: u64) -> Task<Message> {
        if n != self.file_search || self.surface.is_none() {
            return Task::none();
        }
        let search = &self.app_search;
        let asked = search.apps.iter().filter(|a| {
            a.on(&self.config.apps_on, &self.config.apps_off) && !search.resting.is(&a.id)
        });
        Task::batch(asked.map(|app| {
            let (app, bus) = (app.clone(), search.bus.clone());
            let (terms, resting) = (search.terms.clone(), search.resting.clone());
            cosmic::task::future(async move {
                let started = std::time::Instant::now();
                let found: Vec<Found> = app_search::search(bus, &app, &terms, &resting).await;
                cosmic_ext_log::debug!(
                    "app-search",
                    "an app answered with {} rows in {:.1} ms",
                    found.len(),
                    started.elapsed().as_secs_f64() * 1000.0
                );
                Message::AppAnswered(n, app, found)
            })
        }))
    }

    /// Lists an answer, unless the search has moved on or something else holds the list.
    pub(super) fn app_answered(&mut self, n: u64, app: &Searchable, found: Vec<Found>) {
        let listing = n == self.file_search
            && self.surface.is_some()
            && self.open_with.is_none()
            && self.ai.is_none()
            && self.confirm.is_none();
        if !listing || found.is_empty() {
            return;
        }
        // As a late file does: a row takes the selection from the AI or web row until the
        // user moves.
        let fallback = !self.moved
            && self
                .results
                .get(self.selected)
                .is_some_and(|i| matches!(i.kind, Kind::Ask | Kind::Web));
        let held = (!fallback).then_some(self.selected);
        let taken = app_search::place(&mut self.results, held, app, found);
        self.app_search.taken.extend(taken);
        if fallback {
            self.selected = selection_after_late_rows(&self.results, None, self.moved);
        }
    }

    /// Leaves out of late `rows` the files an app's result already stands for.
    pub(super) fn without_taken(
        &self,
        mut rows: Vec<crate::providers::Item>,
    ) -> Vec<crate::providers::Item> {
        rows.retain(|r| !self.app_search.taken.contains(&r.key));
        rows
    }

    /// Opens a result in its app. The app's open window is raised first: the contract has no
    /// place for an activation token, so the app could not raise it itself.
    pub(super) fn open_in_app(&mut self, app: &str, id: String) -> Task<Message> {
        let Some(app) = self.app_search.apps.iter().find(|a| a.id == app).cloned() else {
            return Task::none();
        };
        self.windows.show(&app.window_ids());
        let (bus, terms) = (self.app_search.bus.clone(), self.app_search.terms.clone());
        let open = cosmic::task::future(async move {
            if app_search::open(bus, &app, &id, &terms).await.is_err() {
                cosmic_ext_log::warning!("app-search-open-failed", "An app did not open a result");
                let summary = app_search::text::did_not_open(app.name);
                let _ = tokio::task::spawn_blocking(move || crate::notify::say(&summary, "")).await;
            }
            Message::Done
        });
        Task::batch([open, self.hide()])
    }
}
