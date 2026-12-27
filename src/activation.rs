//! xdg-activation: what Sextant starts gets a token of Sextant's own window, so the
//! compositor lets it come to the front.

use std::process::Command;
use std::time::Duration;

use cosmic::iced::platform_specific::shell::commands::activation;
use cosmic::iced::window;

/// How long the compositor has to answer before the start goes ahead without a token.
const WAIT: Duration = Duration::from_millis(200);

/// What waits for its token. The answer and the end of the wait both try to take it;
/// the first one does.
#[derive(Debug)]
pub struct Pending<T> {
    n: u64,
    held: Option<T>,
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Pending { n: 0, held: None }
    }
}

impl<T> Pending<T> {
    /// Holds `value`, returning the number its answers carry.
    pub fn hold(&mut self, value: T) -> u64 {
        self.n += 1;
        self.held = Some(value);
        self.n
    }

    pub fn take(&mut self, n: u64) -> Option<T> {
        if n == self.n { self.held.take() } else { None }
    }

    pub fn waiting(&self) -> bool {
        self.held.is_some()
    }
}

/// Asks for a token of the surface `id`, sending `answer(n, token)` with what came back,
/// and `answer(n, None)` once the wait is over.
pub fn request<M: Send + 'static>(
    app_id: &str,
    id: window::Id,
    n: u64,
    answer: impl Fn(u64, Option<String>) -> M + Clone + Send + 'static,
) -> cosmic::app::Task<M> {
    let late = answer.clone();
    cosmic::app::Task::batch([
        activation::request_token(Some(app_id.to_string()), Some(id))
            .map(move |token| cosmic::Action::App(answer(n, token))),
        cosmic::task::future(async move {
            tokio::time::sleep(WAIT).await;
            late(n, None)
        }),
    ])
}

/// Hands `token` to the program `command` starts. Without one, a token Sextant itself
/// was started with is not passed on.
pub fn with_token(command: &mut Command, token: Option<&str>) {
    for name in ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"] {
        match token {
            Some(token) => command.env(name, token),
            None => command.env_remove(name),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_answer_takes_what_waits_and_an_old_one_takes_nothing() {
        let mut pending = Pending::default();
        let first = pending.hold("a");
        assert!(pending.waiting());
        assert_eq!(pending.take(first), Some("a"));
        assert_eq!(pending.take(first), None);
        assert!(!pending.waiting());
        let second = pending.hold("b");
        assert_eq!(pending.take(first), None);
        assert_eq!(pending.take(second), Some("b"));
    }

    #[test]
    fn a_token_goes_in_both_variables_and_none_clears_them() {
        let vars = |token| {
            let mut command = Command::new("x");
            with_token(&mut command, token);
            let mut vars: Vec<_> = command
                .get_envs()
                .map(|(k, v)| (k.to_owned(), v.map(|v| v.to_owned())))
                .collect();
            vars.sort();
            vars
        };
        let set = |name: &str, value: Option<&str>| (name.into(), value.map(Into::into));
        assert_eq!(
            vars(Some("t1")),
            [
                set("DESKTOP_STARTUP_ID", Some("t1")),
                set("XDG_ACTIVATION_TOKEN", Some("t1"))
            ]
        );
        assert_eq!(
            vars(None),
            [
                set("DESKTOP_STARTUP_ID", None),
                set("XDG_ACTIVATION_TOKEN", None)
            ]
        );
    }
}
