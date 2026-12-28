//! Behavior of the process runner and the Ollama client against stand-in programs
//! and servers: output handling, limits, and stopping what was started.
use super::process::run_process;
use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}
fn run_of(script: &str) -> Run {
    Run {
        argv: vec!["sh".into(), "-c".into(), script.into()],
        stdin: None,
        env_remove: &[],
        output: Output::Plain,
        name: "sh".into(),
    }
}
/// Events, how long the run took, and whether it ended within `limit`.
fn play(run: Run, limit: Duration) -> (Vec<Event>, Duration, bool) {
    let rt = rt();
    let (tx, mut rx) = mpsc::channel(10_000);
    let t = Instant::now();
    let ended = rt.block_on(async {
        tokio::time::timeout(limit, run_process(run, dir(), tx))
            .await
            .is_ok()
    });
    let took = t.elapsed();
    let mut got = vec![];
    while let Ok(e) = rx.try_recv() {
        got.push(e)
    }
    (got, took, ended)
}
fn dir() -> Workdir {
    Workdir::create_in(&std::env::temp_dir().join(format!("sextant-ai-beh-{}", std::process::id())))
        .unwrap()
}
fn alive(pid: &str) -> bool {
    std::fs::read_to_string(format!("/proc/{}/stat", pid.trim())).is_ok_and(|s| !s.contains(") Z "))
}

#[test]
fn dismissing_stops_the_tools_own_child_too() {
    let f = std::env::temp_dir().join(format!("sextant-ai-{}.pid", std::process::id()));
    let rt = rt();
    let (tx, rx) = mpsc::channel(10_000);
    let script = format!("sleep 20 & echo $! > {}; wait", f.display());
    rt.block_on(async {
        let t = tokio::spawn(run_process(run_of(&script), dir(), tx));
        tokio::time::sleep(Duration::from_millis(500)).await;
        drop(rx);
        tokio::time::timeout(Duration::from_secs(3), t)
            .await
            .unwrap()
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    });
    let pid = std::fs::read_to_string(&f).unwrap();
    std::fs::remove_file(&f).unwrap();
    let running = alive(&pid);
    if running {
        let _ = std::process::Command::new("kill").arg(pid.trim()).status();
    }
    assert!(
        !running,
        "grandchild {} still runs after the answer was dismissed",
        pid.trim()
    );
}

#[test]
fn an_answer_ends_when_the_tool_exits_even_if_a_helper_lingers() {
    let (got, took, ended) = play(run_of("sleep 6 & echo Paris"), Duration::from_secs(4));
    assert!(
        ended && got.last() == Some(&Event::Finished),
        "{took:?} {got:?}"
    );
}

#[test]
fn output_that_is_not_utf8_is_kept_not_cut() {
    let (got, _, _) = play(
        run_of("printf 'one\\ncaf\\351\\nthree\\n'"),
        Duration::from_secs(4),
    );
    let text: String = got
        .iter()
        .filter_map(|e| {
            if let Event::Text(t) = e {
                Some(t.as_str())
            } else {
                None
            }
        })
        .collect();
    assert!(text.contains("three"), "{got:?}");
}

#[test]
fn terminal_escapes_are_removed() {
    let (got, _, _) = play(
        run_of("printf '\\033[1;32mParis\\033[0m\\n'"),
        Duration::from_secs(4),
    );
    assert_eq!(got[0], Event::Text("Paris".into()));
}

fn serve_once(l: TcpListener, resp: String) -> std::sync::mpsc::Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            s.set_read_timeout(Some(Duration::from_millis(400)))
                .unwrap();
            let mut buf = vec![];
            let mut c = [0u8; 4096];
            while let Ok(n) = s.read(&mut c) {
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&c[..n]);
            }
            let _ = tx.send(String::from_utf8_lossy(&buf).into_owned());
            let _ = s.write_all(resp.as_bytes());
        }
    });
    rx
}
fn chat_events(base: &str) -> Vec<Event> {
    let (tx, mut rx) = mpsc::channel(10_000);
    ollama::chat(base, "m", "SECRETQ", &tx);
    let mut v = vec![];
    while let Ok(e) = rx.try_recv() {
        v.push(e)
    }
    v
}

#[test]
fn a_redirect_is_never_followed() {
    let mut followed = false;
    for code in [
        "302 Found",
        "307 Temporary Redirect",
        "308 Permanent Redirect",
    ] {
        // 127.0.0.2 stands for another machine.
        let away = TcpListener::bind("127.0.0.2:0").unwrap();
        let to = away.local_addr().unwrap();
        let seen = serve_once(
            away,
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
        );
        let here = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", here.local_addr().unwrap());
        let _r = serve_once(
            here,
            format!(
                "HTTP/1.1 {code}\r\nLocation: http://{to}/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            ),
        );
        println!("{code}: chat {:?}", chat_events(&base));
        let hit = seen.recv_timeout(Duration::from_secs(1)).ok();
        println!("{code}: POST reached the other address: {hit:?}");
        ollama::models(&base);
        println!(
            "{code}: GET reached the other address: {:?}",
            seen.recv_timeout(Duration::from_secs(1)).ok().map(|s| s
                .lines()
                .next()
                .unwrap_or("")
                .to_string())
        );
        followed |= hit.is_some();
    }
    assert!(!followed);
}

#[test]
fn a_cloud_model_is_never_offered_as_local() {
    // Field names from ollama/ollama api/types.go, ListModelResponse.
    let body = r#"{"models":[{"name":"gemma4:cloud","model":"gemma4:cloud","remote_model":"gemma4","remote_host":"https://ollama.com:443","size":384}]}"#;
    assert!(ollama::parse_models(body).is_empty());
}
