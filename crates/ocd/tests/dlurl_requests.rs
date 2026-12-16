//! PKB command-line tests against a local HTTP server, with a
//! stub `rumdl` on `PATH`. No network access or installed formatter is needed.

// Tests may panic: a failed `unwrap` is a failed test. The workspace lints
// exempt `#[test]` functions but not the helper functions of an integration
// test, so this file opts out as a whole.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "test code"
)]

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

// Bounded local fixture: accept never blocks, sockets have deadlines, and every
// CLI process has a watchdog. Regressions fail tests instead of hanging the suite.
struct Server {
    url: String,
    requests: Requests,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

/// Builds the raw HTTP reply from the request text and its zero-based index.
type Handler = dyn Fn(&str, usize) -> Vec<u8> + Send + Sync;
type Requests = Arc<Mutex<Vec<String>>>;

/// Accept until stopped, serving each connection on its own thread.
fn accept_loop(
    listener: &TcpListener,
    stop: &AtomicBool,
    requests: &Requests,
    handler: &Arc<Handler>,
) {
    let mut connections = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((socket, _)) => {
                let requests = requests.clone();
                let handler = handler.clone();
                connections.push(thread::spawn(move || serve(socket, &requests, &*handler)));
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("fixture accept failed: {error}"),
        }
    }
    for connection in connections {
        connection.join().unwrap();
    }
}

/// Read one request, record it, and send the handler's reply.
fn serve(mut socket: TcpStream, requests: &Requests, handler: &Handler) {
    // Accepted sockets may inherit O_NONBLOCK on macOS.
    // A header read must wait for data, not race the client.
    socket.set_nonblocking(false).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let Some(request) = read_request(&mut socket) else {
        return;
    };
    let index = {
        let mut requests = requests.lock().unwrap();
        let index = requests.len();
        requests.push(request.clone());
        index
    };
    // Timeouts intentionally close clients before the fixture replies.
    let _ = socket.write_all(&handler(&request, index));
    // Half-close the response, then drain the request side. Dropping
    // a socket with unread bytes can send RST and discard a response.
    let _ = socket.shutdown(std::net::Shutdown::Write);
    let mut buf = [0; 1024];
    while matches!(socket.read(&mut buf), Ok(n) if n > 0) {}
}

/// Read up to the end of the request headers. `None` when the client closes
/// or stalls first.
fn read_request(socket: &mut TcpStream) -> Option<String> {
    let mut request = Vec::new();
    let mut buf = [0; 1024];
    while !request.windows(4).any(|part| part == b"\r\n\r\n") {
        let n = match socket.read(&mut buf) {
            Ok(n) if n > 0 => n,
            _ => return None,
        };
        request.extend_from_slice(buf.get(..n)?);
        assert!(request.len() < 16 * 1024);
    }
    Some(String::from_utf8(request).unwrap())
}

impl Server {
    fn new(handler: impl Fn(&str, usize) -> Vec<u8> + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let requests: Requests = Arc::new(Mutex::new(Vec::new()));
        let worker = {
            let stop = stop.clone();
            let requests = requests.clone();
            let handler: Arc<Handler> = Arc::new(handler);
            thread::spawn(move || accept_loop(&listener, &stop, &requests, &handler))
        };
        Self {
            url,
            requests,
            stop,
            worker: Some(worker),
        }
    }

    fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take().unwrap().join().unwrap();
    }
}

struct Fixture {
    root: PathBuf,
    output: PathBuf,
    bin: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("dlurl-test-{}", Uuid::now_v7()));
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        Self {
            output: root.join("archive"),
            root,
            bin,
        }
    }

    #[cfg(unix)]
    fn rumdl(&self, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = self.bin.join("rumdl");
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn run(&self, server: &Server, args: &[&str]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ocd"))
            .args(["pkb", "dlurl"])
            .arg(&server.url)
            .arg("--output")
            .arg(&self.output)
            .args(args)
            .env("NO_PROXY", "127.0.0.1")
            .env("PATH", &self.bin)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = Instant::now().checked_add(Duration::from_secs(12)).unwrap();
        loop {
            if child.try_wait().unwrap().is_some() {
                return child.wait_with_output().unwrap();
            }
            if Instant::now() >= deadline {
                child.kill().unwrap();
                let output = child.wait_with_output().unwrap();
                panic!("CLI exceeded fixture deadline: {}", stderr(&output));
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn archive(&self) -> PathBuf {
        std::fs::read_dir(&self.output)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn response(status: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
    let mut response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ).into_bytes();
    response.extend_from_slice(body);
    response
}

#[test]
fn bmcleaner_preserves_order_and_records_title_failures() {
    let server = Server::new(|request, _| {
        if request.starts_with("GET /good ") {
            article("content")
        } else if request.starts_with("GET /empty ") {
            response("200 OK", "text/html", b"<p>No heading</p>")
        } else {
            response("404 Not Found", "text/plain", b"missing")
        }
    });
    let url = &server.url;
    let dir = assert_fs::TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("in.md"),
        format!("- []({url}/good)\n- []({url}/empty)\n- []({url}/missing)\n"),
    )
    .unwrap();
    assert_cmd::Command::cargo_bin("ocd")
        .unwrap()
        .current_dir(dir.path())
        .env("NO_PROXY", "127.0.0.1")
        .timeout(Duration::from_secs(20))
        .args(["pkb", "bmcleaner", "in.md"])
        .assert()
        .success();
    assert_eq!(server.count(), 3);
    let output = std::fs::read_to_string(dir.path().join("output.md")).unwrap();
    assert_eq!(
        output,
        format!(
            "- [Article]({url}/good)\n- [TITLE UNKNOWN: No title found]({url}/empty)\n- [TITLE UNKNOWN: 404 Not Found]({url}/missing)\n"
        )
    );
    let log = std::fs::read_to_string(dir.path().join("bmcleaner.log")).unwrap();
    assert_eq!(log.lines().count(), 2);
    assert!(log.contains(&format!("No title found: {url}/empty")));
    assert!(log.contains(&format!("404 Not Found: {url}/missing")));
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn article(body: &str) -> Vec<u8> {
    response(
        "200 OK",
        "text/html",
        format!("<title>Article</title>{body}").as_bytes(),
    )
}

#[test]
#[cfg(unix)]
fn redirected_url_names_archives_and_repeated_downloads_never_overwrite() {
    use sha2::{Digest, Sha256};

    let server = Server::new(|request, _| {
        if request.starts_with("GET / ") {
            b"HTTP/1.1 302 Found\r\nLocation: /final?edition=2\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
        } else {
            assert!(request.starts_with("GET /final?edition=2 "));
            article("<link rel='canonical' href='https://elsewhere.example/canonical'><p>hello</p>")
        }
    });
    let fixture = Fixture::new();
    fixture.rumdl("exit 0");
    let final_url = format!("{}/final?edition=2", server.url);
    let hash = format!("{:x}", Sha256::digest(final_url.as_bytes()));
    let base = format!("article-{}", hash.get(..12).unwrap());
    let first = fixture.output.join(&base);
    let mut original = Vec::new();
    for number in 1..=3 {
        let output = fixture.run(&server, &[]);
        assert!(output.status.success(), "{}", stderr(&output));
        let name = if number == 1 {
            base.clone()
        } else {
            format!("{base}-{number}")
        };
        let markdown = fixture.output.join(name).join("article.md");
        assert!(markdown.is_file());
        let text = std::fs::read_to_string(&markdown).unwrap();
        assert!(text.contains(&final_url));
        if number == 1 {
            std::fs::write(first.join("keep.png"), b"original image").unwrap();
            original = std::fs::read(markdown).unwrap();
        } else {
            assert_eq!(std::fs::read(first.join("article.md")).unwrap(), original);
            assert_eq!(
                std::fs::read(first.join("keep.png")).unwrap(),
                b"original image"
            );
        }
    }
    assert_eq!(std::fs::read_dir(&fixture.output).unwrap().count(), 3);
}

#[test]
fn custom_user_agent_and_non_html_rejection() {
    let server = Server::new(|_, _| response("200 OK", "application/json", b"{}"));
    let fixture = Fixture::new();
    let output = fixture.run(
        &server,
        &["--user-agent", "archive-test/1", "--timeout", "5"],
    );
    assert!(!output.status.success());
    assert_eq!(server.count(), 1, "non-HTML content must not be retried");
    assert!(
        server.requests.lock().unwrap()[0]
            .to_ascii_lowercase()
            .contains("user-agent: archive-test/1\r\n")
    );
    let error = stderr(&output);
    assert!(
        error.contains("non-HTML")
            && error.contains("application/json")
            && error.contains(&server.url),
        "{error}"
    );
    assert!(!fixture.output.exists());
}

#[test]
fn invalid_user_agent_has_configuration_context() {
    let server = Server::new(|_, _| article("hello"));
    let fixture = Fixture::new();
    let output = fixture.run(&server, &["--user-agent", "bad\nheader"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("failed to configure HTTP client"));
    assert_eq!(server.count(), 0);
}

#[test]
fn webpage_timeout_retries_are_bounded() {
    let server = Server::new(|_, _| {
        thread::sleep(Duration::from_millis(1200));
        article("hello")
    });
    let fixture = Fixture::new();
    let output = fixture.run(&server, &["--timeout", "1"]);
    assert!(!output.status.success());
    let error = stderr(&output);
    assert!(
        error.contains("timed out") && error.contains("attempt 3/3") && error.contains(&server.url),
        "{error}"
    );
    assert_eq!(server.count(), 3);
    assert!(!fixture.output.exists());
}

#[test]
#[cfg(unix)]
fn interrupted_response_body_is_retried() {
    let server = Server::new(|_, index| {
        if index == 0 {
            b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 100\r\nConnection: close\r\n\r\nx".to_vec()
        } else {
            article("<p>recovered</p>")
        }
    });
    let fixture = Fixture::new();
    fixture.rumdl("exit 0");
    let output = fixture.run(&server, &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(server.count(), 2);
}

#[test]
fn oversized_chunked_webpage_is_not_retried_or_saved() {
    let server = Server::new(|_, _| {
        let body = "x".repeat(1024);
        format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n", body.len()).into_bytes()
    });
    let fixture = Fixture::new();
    let output = fixture.run(&server, &["--max-page-bytes", "32"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("32-byte body limit"));
    assert_eq!(server.count(), 1);
    assert!(!fixture.output.exists());
}

#[test]
fn compressed_body_limits_and_invalid_compression() {
    // gzip of 1024 zero characters: compressed size is below the 32-byte limit.
    const GZIP: &[u8] = &[
        31, 139, 8, 0, 0, 0, 0, 0, 0, 3, 51, 48, 24, 5, 163, 96, 20, 140, 84, 0, 0, 252, 118, 222,
        172, 0, 4, 0, 0,
    ];
    for (body, expected) in [
        (GZIP, "32-byte body limit"),
        (
            b"not gzip content".as_slice(),
            "failed to read the response body",
        ),
    ] {
        let server = Server::new(move |_, _| {
            let mut reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            ).into_bytes();
            reply.extend_from_slice(body);
            reply
        });
        let fixture = Fixture::new();
        let output = fixture.run(&server, &["--max-page-bytes", "32"]);
        assert!(!output.status.success());
        assert!(stderr(&output).contains(expected), "{}", stderr(&output));
        assert_eq!(server.count(), 1);
        assert!(!fixture.output.exists());
    }
}

#[test]
fn permanent_http_errors_and_long_retry_after_are_not_retried() {
    for reply in [
        response("404 Not Found", "text/html", b"missing"),
        b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 60\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    ] {
        let server = Server::new(move |_, _| reply.clone());
        let fixture = Fixture::new();
        let output = fixture.run(&server, &[]);
        assert!(!output.status.success());
        assert!(stderr(&output).contains("error HTTP status"), "{}", stderr(&output));
        assert_eq!(server.count(), 1);
    }
}

#[test]
#[cfg(unix)]
fn transient_status_is_retried_then_archive_succeeds() {
    let server = Server::new(|_, index| {
        if index == 0 {
            b"HTTP/1.1 503 Service Unavailable\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
        } else {
            article("<p>hello</p>")
        }
    });
    let fixture = Fixture::new();
    fixture.rumdl("printf '\nformatted\n' >> \"$2\"");
    let output = fixture.run(&server, &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(server.count(), 2);
    let markdown = std::fs::read_to_string(fixture.archive().join("article.md")).unwrap();
    assert!(markdown.contains("hello") && markdown.contains("formatted"));
    assert_eq!(std::fs::read_dir(fixture.archive()).unwrap().count(), 1);
}

#[test]
#[cfg(unix)]
fn resource_failures_warn_and_report_incomplete_archive() {
    for (content_type, body, limit, expected) in [
        ("text/html", b"login".as_slice(), "100", "non-image"),
        (
            "image/png",
            b"too large".as_slice(),
            "4",
            "4-byte body limit",
        ),
    ] {
        let server = Server::new(move |request, _| {
            if request.starts_with("GET /image.png ") {
                response("200 OK", content_type, body)
            } else {
                article("<img src='/image.png' alt='image'>")
            }
        });
        let fixture = Fixture::new();
        fixture.rumdl("exit 0");
        let output = fixture.run(&server, &["--max-image-bytes", limit]);
        assert!(output.status.success(), "{}", stderr(&output));
        let error = stderr(&output);
        assert!(
            error.contains(expected)
                && error.contains("0 downloaded, 1 failed")
                && error.contains("archive is incomplete"),
            "{error}"
        );
        let image_url = format!("{}/image.png", server.url);
        let warning = error
            .lines()
            .find(|line| line.contains(expected))
            .unwrap_or_default();
        assert_eq!(warning.matches(&image_url).count(), 1, "{warning}");
        assert!(warning.contains("(attempt 1/3)"), "{warning}");
        assert_eq!(
            server.count(),
            2,
            "permanent resource errors must not be retried"
        );
        assert!(!fixture.archive().join("001-image.png").exists());
    }
}

#[test]
#[cfg(unix)]
fn image_requests_share_user_agent_and_retry_policy() {
    let image_attempts = Arc::new(Mutex::new(0));
    let attempts = image_attempts.clone();
    let server = Server::new(move |request, _| {
        if request.starts_with("GET /image.png ") {
            let mut attempts = attempts.lock().unwrap();
            *attempts += 1;
            if *attempts == 1 {
                response("502 Bad Gateway", "text/html", b"temporary")
            } else {
                response("200 OK", "image/png", b"image bytes")
            }
        } else {
            article("<img src='/image.png' alt='image'>")
        }
    });
    let fixture = Fixture::new();
    fixture.rumdl("exit 0");
    let output = fixture.run(&server, &["--user-agent", "archive-test/1"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(*image_attempts.lock().unwrap(), 2, "{}", stderr(&output));
    assert!(server.requests.lock().unwrap().iter().all(|request| {
        request
            .to_ascii_lowercase()
            .contains("user-agent: archive-test/1\r\n")
    }));
    assert_eq!(
        std::fs::read(fixture.archive().join("001-image.png")).unwrap(),
        b"image bytes"
    );
    assert!(stderr(&output).contains("1 downloaded, 0 failed"));
    assert!(
        std::fs::read_to_string(fixture.archive().join("article.md"))
            .unwrap()
            .contains("001-image.png")
    );
}

#[test]
fn resource_storage_failure_is_fatal_and_identifies_destination() {
    let fixture = Fixture::new();
    let output_dir = fixture.output.clone();
    let server = Server::new(move |request, _| {
        if request.starts_with("GET /image.png ") {
            let archive = std::fs::read_dir(&output_dir)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            // A directory at the destination makes rename fail on every platform.
            std::fs::create_dir(archive.join("001-image.png")).unwrap();
            response("200 OK", "image/png", b"image bytes")
        } else {
            article("<img src='/image.png' alt='image'>")
        }
    });
    let output = fixture.run(&server, &[]);
    assert!(!output.status.success());
    let error = stderr(&output);
    assert!(
        error.contains("failed to save image")
            && error.contains("failed to publish")
            && error.contains("001-image.png"),
        "{error}"
    );
    assert_eq!(server.count(), 2);
    assert!(!fixture.archive().join("article.md").exists());
    assert_eq!(
        std::fs::read_dir(fixture.archive()).unwrap().count(),
        1,
        "temporary files should be cleaned up"
    );
}

#[test]
fn storage_failure_stops_new_resource_requests() {
    let fixture = Fixture::new();
    let output_dir = fixture.output.clone();
    let server = Server::new(move |request, _| {
        if request.starts_with("GET /000.png ") {
            let archive = std::fs::read_dir(&output_dir)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            std::fs::create_dir(archive.join("001-000.png")).unwrap();
            response("200 OK", "image/png", b"image bytes")
        } else if request.starts_with("GET /0") {
            thread::sleep(Duration::from_millis(250));
            response("200 OK", "image/png", b"image bytes")
        } else {
            let images = (0..20)
                .map(|index| format!("<img src='/{index:03}.png'>"))
                .collect::<Vec<_>>()
                .concat();
            article(&images)
        }
    });
    let output = fixture.run(&server, &[]);
    assert!(!output.status.success());
    assert!(
        server.count() < 21,
        "storage failure should stop unscheduled requests"
    );
    let error = stderr(&output);
    assert!(
        error.contains("skipped (20 discovered)") && !error.contains("0 skipped"),
        "{error}"
    );
    assert!(!fixture.archive().join("article.md").exists());
    assert!(std::fs::read_dir(fixture.archive()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".dlurl-")
    }));
}

#[test]
#[cfg(unix)]
fn prepared_dom_is_used_by_the_complete_cli_pipeline() {
    let server = Server::new(|request, _| {
        if request.starts_with("GET /cover.png ") {
            response("200 OK", "image/png", b"image bytes")
        } else {
            response("200 OK", "text/html", br#"<head><title>Fallback</title>
                <meta property="og:title" content="Clean page">
                <script type="application/ld+json">{"@type":"Article","author":{"name":"Horia"},"datePublished":"2022-09-06"}</script>
                <script>LEAKED_HEAD</script></head><body><p>Important prose.</p>
                <img src=cover.png><script>LEAKED_BODY</script></body>"#)
        }
    });
    let fixture = Fixture::new();
    fixture.rumdl("exit 0");
    let output = fixture.run(&server, &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    let markdown = std::fs::read_to_string(fixture.archive().join("clean-page.md")).unwrap();
    assert!(markdown.starts_with("---\ntitle: \"Clean page\"\n"));
    assert!(markdown.contains("author: [\"Horia\"]"));
    assert!(markdown.contains("published: \"2022-09-06\""));
    assert!(markdown.contains("Important prose.") && markdown.contains("001-cover.png"));
    assert!(!markdown.contains("LEAKED_") && !markdown.contains("@type"));
    assert_eq!(server.count(), 2);
}

#[test]
#[cfg(unix)]
fn extraction_modes_and_explicit_selector_errors_reach_the_cli() {
    let server = Server::new(|_, _| {
        response("200 OK", "text/html", b"<title>Modes</title><nav>MENUNOISE</nav><article><h2>Section</h2><p>Retain me.</p></article><aside>SIDEBARNOISE</aside>")
    });
    for args in [
        vec![],
        vec!["--extract", "full"],
        vec!["--content-selector", "article"],
    ] {
        let fixture = Fixture::new();
        fixture.rumdl("exit 0");
        let output = fixture.run(&server, &args);
        assert!(output.status.success(), "{}", stderr(&output));
        let md = std::fs::read_to_string(fixture.archive().join("modes.md")).unwrap();
        assert!(md.contains("Retain me.") && md.contains("## Section"));
        assert_eq!(md.contains("MENUNOISE"), args.contains(&"full"));
    }
    for args in [
        vec!["--content-selector", "["],
        vec!["--content-selector", "missing"],
        vec!["--content-selector", "article", "--extract", "auto"],
    ] {
        let fixture = Fixture::new();
        let output = fixture.run(&server, &args);
        assert!(!output.status.success());
        assert!(!fixture.output.exists());
    }
}

#[test]
#[cfg(unix)]
#[ignore = "requires the installed rumdl executable; formatter stubs remain the default"]
fn supplied_article_survives_real_rumdl_with_local_cover_and_exact_code() {
    let real = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join("rumdl"))
        .find(|p| p.is_file())
        .expect("install rumdl to run this acceptance test");
    let html = include_str!("../../dlurl/tests/fixtures/sql-antipatterns.html").replace("</article>", "<pre><code class='language-sql'>select `x`;\n\n\n  -- keep \\path and &lt;script&gt;\n</code></pre></article>");
    let server = Server::new(move |request, _| {
        if request.starts_with("GET /cover.png ") {
            response("200 OK", "image/png", b"cover bytes")
        } else {
            response("200 OK", "text/html", html.as_bytes())
        }
    });
    let fixture = Fixture::new();
    std::os::unix::fs::symlink(real, fixture.bin.join("rumdl")).unwrap();
    let output = fixture.run(&server, &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    let md = std::fs::read_to_string(fixture.archive().join("book-summary-sql-antipatterns.md"))
        .unwrap();
    assert_eq!(
        md.lines()
            .filter(|s| s.starts_with("## ") || s.starts_with("### "))
            .count(),
        31
    );
    assert!(md.contains("001-cover.png"), "{md}");
    assert_eq!(
        std::fs::read(fixture.archive().join("001-cover.png")).unwrap(),
        b"cover bytes"
    );
    assert!(
        md.contains("```sql\nselect `x`;\n\n\n  -- keep \\path and <script>\n```"),
        "{md}"
    );
    assert!(!md.contains("DLURL") && !md.contains("SIDEBAR") && !md.contains("LEAKED"));
}

#[test]
fn missing_rumdl_is_fatal_and_retains_markdown() {
    let server = Server::new(|_, _| article("<p>preserve me</p>"));
    let fixture = Fixture::new();
    let output = fixture.run(&server, &[]);
    assert!(!output.status.success());
    let error = stderr(&output);
    assert!(
        error.contains("failed to invoke") && error.contains("unformatted Markdown retained at"),
        "{error}"
    );
    assert!(
        std::fs::read_to_string(fixture.archive().join("article.md"))
            .unwrap()
            .contains("preserve me")
    );
    assert_eq!(std::fs::read_dir(fixture.archive()).unwrap().count(), 1);
}

#[test]
#[cfg(unix)]
fn failed_or_timed_out_rumdl_cannot_corrupt_saved_markdown() {
    for (script, expected) in [
        (
            "printf 'corrupted' > \"$2\"; echo 'formatter broke' >&2; exit 7",
            "formatter broke",
        ),
        (
            "printf 'corrupted' > \"$2\"; exec /bin/sleep 3",
            "timed out after 1 seconds",
        ),
    ] {
        let server = Server::new(|_, _| article("<p>preserve me</p>"));
        let fixture = Fixture::new();
        fixture.rumdl(script);
        let output = fixture.run(&server, &["--rumdl-timeout", "1"]);
        assert!(!output.status.success());
        let error = stderr(&output);
        assert!(
            error.contains(expected) && error.contains("unformatted Markdown retained at"),
            "{error}"
        );
        let markdown = std::fs::read_to_string(fixture.archive().join("article.md")).unwrap();
        assert!(markdown.contains("preserve me") && !markdown.contains("corrupted"));
        assert_eq!(std::fs::read_dir(fixture.archive()).unwrap().count(), 1);
    }
}
