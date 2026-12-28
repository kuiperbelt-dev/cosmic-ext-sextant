//! Local models through Ollama's HTTP API. Only a loopback address is ever
//! contacted (see [`super::loopback`]): no proxy, no redirect, so nothing a
//! question holds leaves the computer through this client. Models Ollama runs
//! in its own cloud are never offered.

use std::time::{Duration, Instant};

use tokio::sync::mpsc::Sender;

use super::Event;
use super::loopback::{self, Error};
pub use super::stream::Line;
use super::stream::{Driver, chat_body};

/// Where Ollama listens by default.
pub const BASE: &str = "http://127.0.0.1:11434";

/// A running Ollama answers the model list at once; waiting longer only
/// delays the settings window.
const LIST_TIMEOUT: Duration = Duration::from_millis(800);
/// The most time a model gets to load and to produce each next part of its
/// answer; an answer that keeps coming may take longer in all.
const ANSWER_IDLE: Duration = Duration::from_secs(180);
const LIST_LIMIT: usize = 4 * 1024 * 1024;

/// The installed models' names, newest API first; empty when Ollama is not
/// running or has none. Blocks for at most about [`LIST_TIMEOUT`] twice over.
pub fn models(base: &str) -> Vec<String> {
    let start = Instant::now();
    let mut body = Vec::new();
    let status = loopback::exchange(
        base,
        "GET",
        "/api/tags",
        None,
        LIST_TIMEOUT,
        &|| start.elapsed() > LIST_TIMEOUT * 3,
        &mut |data| {
            body.extend_from_slice(data);
            body.len() <= LIST_LIMIT
        },
    );
    match status {
        Ok(200) => parse_models(&String::from_utf8_lossy(&body)),
        _ => Vec::new(),
    }
}

/// The models that run on this computer. Ollama lists the ones it forwards to
/// its cloud as well: they carry `remote_host` or `remote_model`, and by
/// convention a name ending in "cloud".
pub fn parse_models(body: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let named = |m: &serde_json::Value, key: &str| {
        m.get(key)
            .and_then(|x| x.as_str())
            .is_some_and(|x| !x.is_empty())
    };
    v.get("models")
        .and_then(|m| m.as_array())
        .map(|list| {
            list.iter()
                .filter(|m| !named(m, "remote_host") && !named(m, "remote_model"))
                .filter_map(|m| m.get("name")?.as_str())
                .filter(|n| !n.ends_with(":cloud") && !n.ends_with("-cloud"))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// A model's name as shown to the user: without the ":latest" tag.
pub fn short_name(model: &str) -> &str {
    model.strip_suffix(":latest").unwrap_or(model)
}

pub fn parse_line(line: &str) -> Line {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        return Line::Nothing;
    };
    if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
        return Line::Error(e.to_string());
    }
    if v.get("done").and_then(|d| d.as_bool()) == Some(true) {
        return match v.get("done_reason").and_then(|r| r.as_str()) {
            Some("length") => Line::Truncated,
            _ => Line::Done,
        };
    }
    match v.pointer("/message/content").and_then(|c| c.as_str()) {
        Some(t) if !t.is_empty() => Line::Text(t.to_string()),
        _ => Line::Nothing,
    }
}

/// Asks `model` one question and sends the answer as it streams in. Blocks
/// until the answer ends or nobody is listening, noticing the latter within a
/// tenth of a second.
pub fn chat(base: &str, model: &str, prompt: &str, out: &Sender<Event>) {
    chat_within(base, model, prompt, out, ANSWER_IDLE);
}

/// [`chat`] with the longest silence between two parts of the answer given.
fn chat_within(base: &str, model: &str, prompt: &str, out: &Sender<Event>, idle: Duration) {
    let body = chat_body(model, prompt);
    let mut driver = Driver::new(out, parse_line);
    let mut result = loopback::exchange(
        base,
        "POST",
        "/api/chat",
        Some(&body.to_string()),
        idle,
        &|| out.is_closed(),
        &mut |data| driver.push(data),
    );
    if result.is_ok() && !driver.finish() {
        result = Err(Error::Cancelled);
    }
    match result {
        _ if driver.reported() => {}
        Err(Error::Cancelled) => {}
        Err(Error::Connect) => fail(out, "Ollama is not running on this computer."),
        Err(Error::Idle) => fail(out, "Ollama stopped answering."),
        Err(Error::Broken) => fail(out, "Ollama stopped before the answer was complete."),
        Ok(200..=299) if driver.end() => {}
        Ok(200..=299) => fail(out, "Ollama stopped before the answer was complete."),
        Ok(status) => fail(out, &format!("Ollama answered with status {status}.")),
    }
}

fn fail(out: &Sender<Event>, message: &str) {
    let _ = out.blocking_send(Event::Failed(message.into()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A stand-in Ollama on a free loopback port. Answers each request with
    /// `respond(request_text) -> (status line, body)` and records requests.
    fn fake(
        respond: impl Fn(&str) -> (&'static str, String) + Send + 'static,
    ) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { return };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                // Read the headers, then as much body as Content-Length says.
                loop {
                    let n = s.read(&mut chunk).unwrap_or(0);
                    buf.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&buf).to_string();
                    if let Some(split) = text.find("\r\n\r\n") {
                        let len = text[..split]
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        if buf.len() >= split + 4 + len {
                            break;
                        }
                    }
                    if n == 0 {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&buf).to_string();
                let (status, body) = respond(&request);
                let _ = tx.send(request);
                let _ = write!(
                    s,
                    "HTTP/1.1 {status}\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (base, rx)
    }

    fn collect(base: &str, model: &str, prompt: &str) -> Vec<Event> {
        let (tx, mut rx) = tokio::sync::mpsc::channel(10_000);
        chat(base, model, prompt, &tx);
        let mut got = Vec::new();
        while let Ok(e) = rx.try_recv() {
            got.push(e);
        }
        got
    }

    /// Runs `test` in a new copy of this test program with every proxy variable
    /// pointing at `proxy`, and says whether it passed.
    fn passes_with_proxies_at(test: &str, proxy: &str) -> bool {
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args([test, "--exact", "--test-threads=1"]);
        for var in [
            "HTTP_PROXY",
            "http_proxy",
            "ALL_PROXY",
            "all_proxy",
            "HTTPS_PROXY",
        ] {
            cmd.env(var, proxy);
        }
        cmd.env_remove("NO_PROXY").env_remove("no_proxy");
        cmd.output().unwrap().status.success()
    }

    #[test]
    fn proxy_variables_do_not_carry_the_traffic_elsewhere() {
        // A proxy that records any connection it gets.
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        proxy.set_nonblocking(true).unwrap();
        let url = format!("http://{}", proxy.local_addr().unwrap());
        assert!(passes_with_proxies_at(
            "ai::ollama::tests::an_answer_streams_text_then_finishes_and_sends_the_model_and_question",
            &url
        ));
        assert!(proxy.accept().is_err(), "something connected to the proxy");
    }

    #[test]
    fn an_answer_streams_text_then_finishes_and_sends_the_model_and_question() {
        let body = concat!(
            r#"{"message":{"role":"assistant","content":"Pa"},"done":false}"#,
            "\n",
            r#"{"message":{"role":"assistant","content":"ris"},"done":false}"#,
            "\n",
            r#"{"message":{"role":"assistant","content":""},"done":true}"#,
            "\n",
        );
        let (base, seen) = fake(move |_| ("200 OK", body.into()));
        let got = collect(&base, "tiny:latest", "capital of France?");
        assert_eq!(
            got,
            [
                Event::Text("Pa".into()),
                Event::Text("ris".into()),
                Event::Finished
            ]
        );
        let request = seen.recv().unwrap();
        assert!(request.starts_with("POST /api/chat "), "{request}");
        let json: serde_json::Value =
            serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(json["model"], "tiny:latest");
        assert_eq!(json["stream"], true);
        assert_eq!(json["messages"][1]["role"], "user");
        assert_eq!(json["messages"][1]["content"], "capital of France?");
        assert_eq!(json["messages"][0]["role"], "system");
    }

    #[test]
    fn a_stream_that_ends_early_is_a_failure_not_a_finished_answer() {
        let (base, _) = fake(|_| {
            (
                "200 OK",
                "{\"message\":{\"content\":\"Pa\"},\"done\":false}\n".into(),
            )
        });
        let got = collect(&base, "m", "q");
        assert_eq!(got[0], Event::Text("Pa".into()));
        assert!(
            matches!(&got[1], Event::Failed(m) if m.contains("stopped")),
            "{got:?}"
        );
    }

    #[test]
    fn models_that_run_in_ollamas_cloud_are_not_listed() {
        let body = r#"{"models":[
            {"name":"gemma4:cloud","remote_model":"gemma4","remote_host":"https://ollama.com:443"},
            {"name":"big:latest","remote_host":"https://ollama.com:443"},
            {"name":"big2:latest","remote_model":"big2"},
            {"name":"gpt-oss:120b-cloud"},
            {"name":"tiny:latest","remote_host":"","remote_model":""},
            {"name":"cloudy:7b"}]}"#;
        assert_eq!(parse_models(body), ["tiny:latest", "cloudy:7b"]);
    }
}
