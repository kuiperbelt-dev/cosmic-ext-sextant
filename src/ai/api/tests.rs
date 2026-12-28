use super::super::fake_api::{Reply, serve};
use super::super::keyring::MemoryKeyring;
use super::*;
use crate::ai::stream::CUT_NOTE;

fn api(kind: Kind, address: &str) -> Api {
    Api {
        kind,
        address: address.into(),
        model: "test-model".into(),
    }
}

/// Everything one question sends, in order, and the host it went to.
fn run(api: &Api, keyring: Arc<dyn Keyring>, prompt: &str) -> Vec<Event> {
    let (tx, mut rx) = tokio::sync::mpsc::channel(10_000);
    ask(api, keyring, prompt, &tx);
    let mut got = Vec::new();
    while let Ok(e) = rx.try_recv() {
        got.push(e);
    }
    got
}

fn host_of(base: &str) -> String {
    base.trim_start_matches("http://").to_string()
}

fn keyed(base: &str) -> Arc<dyn Keyring> {
    let k = MemoryKeyring::default();
    k.set(&host_of(base), &Key::new("sk-test-123").unwrap())
        .unwrap();
    Arc::new(k)
}

fn failed(events: &[Event]) -> String {
    match events.last() {
        Some(Event::Failed(m)) => m.clone(),
        other => panic!("expected a failure, got {other:?} in {events:?}"),
    }
}

#[test]
fn addresses_become_the_endpoint_of_their_api() {
    let cases = [
        (
            Kind::OpenAi,
            "https://api.openai.com/v1",
            "https://api.openai.com/v1/chat/completions",
        ),
        (
            Kind::OpenAi,
            "https://api.openai.com",
            "https://api.openai.com/v1/chat/completions",
        ),
        (
            Kind::OpenAi,
            " https://Example.test/api/v2/ ",
            "https://example.test/api/v2/chat/completions",
        ),
        (
            Kind::OpenAi,
            "http://localhost:11434/v1/",
            "http://localhost:11434/v1/chat/completions",
        ),
        (
            Kind::OpenAi,
            "http://127.0.0.1:8080",
            "http://127.0.0.1:8080/v1/chat/completions",
        ),
        (
            Kind::OpenAi,
            "http://[::1]:8080/v1",
            "http://[::1]:8080/v1/chat/completions",
        ),
        (
            Kind::Anthropic,
            "https://api.anthropic.com",
            "https://api.anthropic.com/v1/messages",
        ),
        (
            Kind::Anthropic,
            "https://api.anthropic.com/v1",
            "https://api.anthropic.com/v1/messages",
        ),
        (
            Kind::Anthropic,
            "https://gw.example.test/claude",
            "https://gw.example.test/claude/v1/messages",
        ),
    ];
    for (kind, address, want) in cases {
        assert_eq!(
            api(kind, address).endpoint().as_deref(),
            Ok(want),
            "{address}"
        );
    }
}

#[test]
fn addresses_that_could_leak_a_key_or_are_not_addresses_are_refused() {
    for address in [
        "",
        "https://",
        "api.openai.com/v1",
        "ftp://api.example.test",
        "http://api.example.test/v1",
        "http://127.evil.test/v1",
        "http://localhost.evil.test/v1",
        "https://user:pw@api.example.test/v1",
        "https://api.example test/v1",
        "https://api.example.test/v1?key=abc",
    ] {
        assert!(api(Kind::OpenAi, address).endpoint().is_err(), "{address}");
        assert_eq!(api(Kind::OpenAi, address).host(), None, "{address}");
    }
    assert_eq!(
        api(Kind::OpenAi, "https://Api.Example.test:8443/v1")
            .host()
            .as_deref(),
        Some("api.example.test:8443")
    );
}

#[test]
fn an_openai_answer_streams_and_the_request_carries_the_key_only_in_its_header() {
    let server = serve(Reply::ok(&[
        "data: {\"choices\":[{\"delta\":{\"content\":\"Pa\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"ris\"}}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
    ]));
    let got = run(
        &api(Kind::OpenAi, &server.base),
        keyed(&server.base),
        "capital of France?",
    );
    assert_eq!(
        got,
        [
            Event::Text("Pa".into()),
            Event::Text("ris".into()),
            Event::Finished
        ]
    );
    let seen = server.seen.recv().unwrap();
    assert_eq!(seen.request_line(), "POST /v1/chat/completions HTTP/1.1");
    assert_eq!(
        seen.header("authorization").as_deref(),
        Some("Bearer sk-test-123")
    );
    assert_eq!(seen.header("x-api-key"), None);
    let body: serde_json::Value = serde_json::from_str(&seen.body).unwrap();
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["stream"], true);
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["messages"][1]["role"], "user");
    assert_eq!(body["messages"][1]["content"], "capital of France?");
    assert!(!seen.body.contains("sk-test"), "the key is in the body");
    assert!(
        !seen.request_line().contains("sk-test"),
        "the key is in the URL"
    );
}

#[test]
fn an_anthropic_answer_streams_with_its_own_headers_and_body() {
    let server = serve(Reply::ok(&[
        "event: message_start\ndata: {\"type\":\"message_start\"}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Paris\"}}\n\n",
        "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
    ]));
    let got = run(
        &api(Kind::Anthropic, &server.base),
        keyed(&server.base),
        "q?",
    );
    assert_eq!(got, [Event::Text("Paris".into()), Event::Finished]);
    let seen = server.seen.recv().unwrap();
    assert_eq!(seen.request_line(), "POST /v1/messages HTTP/1.1");
    assert_eq!(seen.header("x-api-key").as_deref(), Some("sk-test-123"));
    assert_eq!(
        seen.header("anthropic-version").as_deref(),
        Some("2023-06-01")
    );
    assert_eq!(seen.header("authorization"), None);
    let body: serde_json::Value = serde_json::from_str(&seen.body).unwrap();
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["stream"], true);
    assert_eq!(body["max_tokens"], 1024);
    assert_eq!(body["system"], SYSTEM_PROMPT);
    assert_eq!(body["messages"][0]["content"], "q?");
    assert!(!seen.body.contains("sk-test"));
}

#[test]
fn a_stream_without_its_end_is_not_a_finished_answer() {
    let server = serve(Reply::ok(&[
        "data: {\"choices\":[{\"delta\":{\"content\":\"Par\"}}]}\n\n",
    ]));
    let got = run(&api(Kind::OpenAi, &server.base), keyed(&server.base), "q");
    assert_eq!(got[0], Event::Text("Par".into()));
    assert_eq!(
        failed(&got),
        "The service stopped before the answer was complete."
    );
}

#[test]
fn every_failure_status_shows_its_line_and_never_what_the_server_wrote() {
    for (status, line) in [
        ("401 Unauthorized", status_message(401)),
        ("404 Not Found", status_message(404)),
        ("429 Too Many Requests", status_message(429)),
        ("500 Internal Server Error", status_message(500)),
        ("302 Found", status_message(302)),
    ] {
        let mut reply = Reply::status(status);
        reply.parts = vec![(
            Duration::ZERO,
            "{\"error\":{\"message\":\"Incorrect key sk-test-123\"}}".into(),
        )];
        let server = serve(reply);
        let got = run(&api(Kind::OpenAi, &server.base), keyed(&server.base), "q");
        assert_eq!(got, [Event::Failed(line)], "{status}");
    }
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
        "https_proxy",
    ] {
        cmd.env(var, proxy);
    }
    cmd.env_remove("NO_PROXY").env_remove("no_proxy");
    cmd.output().unwrap().status.success()
}

#[test]
fn proxy_variables_never_carry_a_loopback_question_and_its_key_elsewhere() {
    let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    proxy.set_nonblocking(true).unwrap();
    let url = format!("http://{}", proxy.local_addr().unwrap());
    assert!(passes_with_proxies_at(
        "ai::api::tests::an_openai_answer_streams_and_the_request_carries_the_key_only_in_its_header",
        &url
    ));
    assert!(proxy.accept().is_err(), "something connected to the proxy");
}

/// A keyring whose lookup takes `for_how_long`.
struct SlowKeyring(Duration);

impl Keyring for SlowKeyring {
    fn get(&self, _host: &str) -> Result<Option<Key>, KeyringError> {
        std::thread::sleep(self.0);
        Ok(Some(Key::new("sk-test-123").unwrap()))
    }
    fn set(&self, _: &str, _: &Key) -> Result<(), KeyringError> {
        Ok(())
    }
    fn remove(&self, _: &str) -> Result<(), KeyringError> {
        Ok(())
    }
}

#[test]
fn addresses_whose_host_could_differ_between_parsers_are_refused() {
    for tail in [
        "#.api.openai.com",
        "?.api.openai.com",
        "/v1?x=1",
        "\\.api.openai.com",
        "%2eapi.openai.com",
        "@evil.test",
        ".api.openai.com\u{2024}x",
        " .evil.test",
        "\u{ff1a}80",
    ] {
        let address = format!("http://127.0.0.1:1{tail}");
        assert!(
            api(Kind::OpenAi, &address).endpoint().is_err(),
            "{address} was accepted"
        );
        assert_eq!(api(Kind::OpenAi, &address).host(), None, "{address}");
        let remote = format!("https://gw.example.test{tail}");
        assert!(api(Kind::OpenAi, &remote).endpoint().is_err(), "{remote}");
    }
}

#[test]
fn the_host_shown_and_keyed_is_the_host_of_the_endpoint() {
    for (address, host) in [
        ("https://API.Example.test/v1", "api.example.test"),
        ("https://api.example.test:8443", "api.example.test:8443"),
        ("http://[::1]:9/v1", "[::1]:9"),
        ("http://localhost", "localhost"),
    ] {
        let a = api(Kind::OpenAi, address);
        assert_eq!(a.host().as_deref(), Some(host));
        let url: ureq::http::Uri = a.endpoint().unwrap().parse().unwrap();
        assert_eq!(url.authority().unwrap().as_str(), host);
    }
}

#[test]
fn an_answer_cut_at_the_length_limit_says_so() {
    let openai = serve(Reply::ok(&[
        "data: {\"choices\":[{\"delta\":{\"content\":\"Half\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n",
    ]));
    let got = run(&api(Kind::OpenAi, &openai.base), keyed(&openai.base), "q");
    assert_eq!(
        got,
        [
            Event::Text("Half".into()),
            Event::Text(CUT_NOTE.into()),
            Event::Finished
        ]
    );
    let anthropic = serve(Reply::ok(&[
        "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Half\"}}\n\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n",
    ]));
    let got = run(
        &api(Kind::Anthropic, &anthropic.base),
        keyed(&anthropic.base),
        "q",
    );
    assert_eq!(
        got,
        [
            Event::Text("Half".into()),
            Event::Text(CUT_NOTE.into()),
            Event::Finished
        ]
    );
    // An ordinary end of turn is not a cut.
    let plain = serve(Reply::ok(&[
        "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Done\"}}\n\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n",
    ]));
    let got = run(&api(Kind::Anthropic, &plain.base), keyed(&plain.base), "q");
    assert_eq!(got, [Event::Text("Done".into()), Event::Finished]);
}
