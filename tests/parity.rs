//! The commands, flags, requests, and output of the last Go release.

use serde_json::{Value, json};
use std::{
    path::Path,
    process::{Command, Output},
    time::Duration,
};

struct Fixture {
    url: String,
    worker: std::thread::JoinHandle<Vec<(String, String, Value)>>,
}

impl Fixture {
    fn new(responses: Vec<(u16, Value)>) -> Self {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.server_addr());
        let worker = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for (code, body) in responses {
                let mut request = server
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap()
                    .expect("local API request");
                let payload = match request.body_length() {
                    None | Some(0) => Value::Null,
                    Some(_) => serde_json::from_reader(request.as_reader()).unwrap(),
                };
                requests.push((
                    request.method().to_string(),
                    request.url().to_owned(),
                    payload,
                ));
                request
                    .respond(
                        tiny_http::Response::from_string(body.to_string()).with_status_code(code),
                    )
                    .unwrap();
            }
            requests
        });
        Self { url, worker }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = cli(args);
        command.env("FIRECRAWL_API_URL", &self.url);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn body(self) -> Value {
        self.worker.join().unwrap().remove(0).2
    }
}

fn cli(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_firecrawl"));
    for name in ["FIRECRAWL_API_URL", "FIRECRAWL_API_KEY", "AGENT"] {
        command.env_remove(name);
    }
    command.args(args);
    command
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn page() -> Vec<(u16, Value)> {
    vec![(
        200,
        json!({"success":true,"data":{
            "markdown":"# Title","html":"<h1>Title</h1>","json":{"n":1},
            "metadata":{"description":["a","b"],"custom:key":"kept"}
        }}),
    )]
}

#[test]
fn direct_urls_and_scrape_accept_every_page_option_and_print_content() {
    for (args, expected) in [
        (vec!["https://example.com"], "# Title\n"),
        (vec!["https://example.com", "--html"], "# Title\n"),
        (vec!["scrape", "https://example.com"], "# Title\n"),
        (vec!["scrape", "example.com"], "# Title\n"),
        (vec!["page", "scrape", "https://example.com"], "# Title\n"),
        (
            vec!["scrape", "https://example.com", "--format", "html"],
            "# Title\n",
        ),
    ] {
        let fixture = Fixture::new(page());
        assert_eq!(stdout(&fixture.run(&args)), expected, "{args:?}");
        let body = fixture.body();
        let url = args.iter().find(|arg| arg.contains("example")).unwrap();
        assert_eq!(body["url"], *url);
        let html = args.iter().any(|arg| arg.contains("html"));
        assert_eq!(
            body["formats"],
            json!([if html { "html" } else { "markdown" }])
        );
    }
    // Agent mode prints the same content; only --json selects JSON.
    let fixture = Fixture::new(page());
    let output = fixture
        .command(&["scrape", "https://example.com"])
        .env("AGENT", "1")
        .output()
        .unwrap();
    assert_eq!(stdout(&output), "# Title\n");
    fixture.worker.join().unwrap();
}

#[test]
fn scrape_json_is_indented_and_keeps_every_server_field() {
    for (agent, lines) in [("0", 14), ("1", 1)] {
        let fixture = Fixture::new(page());
        let output = fixture
            .command(&["scrape", "https://example.com", "--json=true"])
            .env("AGENT", agent)
            .output()
            .unwrap();
        let text = stdout(&output);
        assert_eq!(text.lines().count(), lines, "{text}");
        let document: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(document["metadata"]["description"], json!(["a", "b"]));
        assert_eq!(document["metadata"]["custom:key"], "kept");
        assert_eq!(document["markdown"], "# Title");
        fixture.worker.join().unwrap();
    }
}

#[test]
fn values_the_server_defines_pass_through_unchanged() {
    let fixture = Fixture::new(page());
    let output = fixture.run(&[
        "scrape",
        "https://example.com",
        "--format",
        "markdown,futureFormat",
        "--proxy",
        "enhanced",
        "--mobile=1",
        "--block-ads=F",
        "--timeout",
        "1.5m",
        "--actions",
        r##"[{"type":"click","selector":"#a","all":true},{"type":"future","x":1}]"##,
    ]);
    assert!(output.status.success(), "{output:?}");
    let body = fixture.body();
    assert_eq!(body["formats"], json!(["markdown", "futureFormat"]));
    assert_eq!(body["proxy"], "enhanced");
    assert_eq!(body["mobile"], true);
    assert_eq!(body["blockAds"], false);
    assert_eq!(
        body["actions"],
        json!([{"type":"click","selector":"#a","all":true},{"type":"future","x":1}])
    );
    assert!(body.get("timeout").is_none(), "the deadline is client-side");

    let fixture = Fixture::new(vec![(200, json!({"success":true,"data":{}}))]);
    let output = fixture.run(&[
        "search",
        "query",
        "--sources",
        "future",
        "--categories",
        "gov",
        "--timeout",
        "5000",
    ]);
    assert!(output.status.success(), "{output:?}");
    let body = fixture.body();
    assert_eq!(body["sources"], json!(["future"]));
    assert_eq!(body["categories"], json!(["gov"]));
    assert_eq!(body["timeout"], 5000);

    let fixture = Fixture::new(vec![(200, json!({"success":true,"links":[]}))]);
    let output = fixture.run(&[
        "map",
        "example.com",
        "--sitemap",
        "https://example.com/sitemap.xml",
        "--timeout",
        "30",
        "--wait",
    ]);
    assert_eq!(stdout(&output), "No URLs discovered.\n");
    let body = fixture.body();
    assert_eq!(body["url"], "example.com");
    assert_eq!(body["sitemap"], "https://example.com/sitemap.xml");
    assert_eq!(body["timeout"], 30_000, "seconds become milliseconds");
}

#[test]
fn client_deadlines_accept_go_durations() {
    for (value, valid) in [
        ("30s", true),
        ("5m0s", true),
        ("1.5h", true),
        ("250ms", true),
        ("5000000us", true),
        ("5000000000ns", true),
        ("2 minutes", true),
        ("0", true),
        ("0s", true),
        ("5", false),
        ("1.5x", false),
        ("", false),
    ] {
        let fixture = valid.then(|| Fixture::new(page()));
        let mut command = cli(&["scrape", "https://example.com", "--timeout", value]);
        if let Some(fixture) = &fixture {
            command.env("FIRECRAWL_API_URL", &fixture.url);
        }
        let output = command.output().unwrap();
        assert_eq!(output.status.success(), valid, "{value}: {output:?}");
        if let Some(fixture) = fixture {
            fixture.worker.join().unwrap();
        } else {
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert!(stderr.contains("invalid value"), "{value}: {stderr}");
        }
    }
}

#[test]
fn map_output_matches_go() {
    let links = || {
        vec![(
            200,
            json!({"success":true,"links":[
                {"url":"https://e/a","title":"A","description":"d"},
                {"url":"https://e/b","title":"B"},
                "https://e/c"
            ]}),
        )]
    };
    for (args, expected) in [
        (
            vec!["map", "https://e"],
            "https://e/a\nhttps://e/b\nhttps://e/c\n",
        ),
        (
            vec!["map", "https://e", "--detailed"],
            "https://e/a (Title: A) - d\nhttps://e/b (Title: B)\nhttps://e/c\n",
        ),
        (
            vec!["map", "https://e", "--json"],
            "{\"links\":[{\"description\":\"d\",\"title\":\"A\",\"url\":\"https://e/a\"},{\"title\":\"B\",\"url\":\"https://e/b\"},{\"url\":\"https://e/c\"}]}\n",
        ),
    ] {
        let fixture = Fixture::new(links());
        assert_eq!(stdout(&fixture.run(&args)), expected, "{args:?}");
        fixture.worker.join().unwrap();
    }
    let fixture = Fixture::new(vec![(200, json!({"success":true,"data":{"links":["u"]}}))]);
    assert_eq!(stdout(&fixture.run(&["map", "https://e"])), "u\n");
    fixture.worker.join().unwrap();
    for response in [json!({"success":true,"links":3}), json!({"success":false})] {
        let fixture = Fixture::new(vec![(200, response)]);
        assert_eq!(fixture.run(&["map", "https://e"]).status.code(), Some(1));
        fixture.worker.join().unwrap();
    }
}

#[test]
fn search_output_matches_go_and_keeps_scraped_result_fields() {
    let results = || {
        vec![(
            200,
            json!({"success":true,"creditsUsed":2,"data":{
                "web":[
                    {"title":"T","url":"https://e/1","description":"D","position":1,"markdown":"mdé","metadata":{"x":1}},
                    {"title":"U","url":"https://e/2"}
                ],
                "news":[{"title":"N","url":"https://n","snippet":"S"}],
                "images":[{"title":"I","url":"https://i","imageUrl":"https://i/i.png"}]
            }}),
        )]
    };
    let fixture = Fixture::new(results());
    assert_eq!(
        stdout(&fixture.run(&["search", "q"])),
        "=== Web Results ===\n\n\
         [1] T\n    URL: https://e/1\n    Snippet: D\n    Markdown Length: 4 characters\n\n\
         [2] U\n    URL: https://e/2\n\n\
         === News Results ===\n\n[1] N\n    URL: https://n\n    Snippet: S\n\n\
         === Image Results ===\n\n[1] I\n    URL: https://i\n\n\n"
    );
    fixture.worker.join().unwrap();
    let fixture = Fixture::new(results());
    let data: Value =
        serde_json::from_str(&stdout(&fixture.run(&["search", "q", "--json"]))).unwrap();
    assert_eq!(data["web"][0]["title"], "T");
    assert_eq!(data["web"][0]["markdown"], "mdé");
    assert_eq!(data["web"][0]["position"], 1);
    assert_eq!(data["images"][0]["imageUrl"], "https://i/i.png");
    assert_eq!(data["creditsUsed"], 2);
    assert!(data.get("data").is_none() && data.get("success").is_none());
    fixture.worker.join().unwrap();
    let fixture = Fixture::new(vec![(200, json!({"success":true,"web":[]}))]);
    assert_eq!(
        stdout(&fixture.run(&["search", "q", "--json"])),
        "{\"web\":[]}\n"
    );
    fixture.worker.join().unwrap();
    for data in [json!([]), json!({"web":3})] {
        let fixture = Fixture::new(vec![(200, json!({"success":true,"data":data}))]);
        assert_eq!(fixture.run(&["search", "q"]).status.code(), Some(1));
        fixture.worker.join().unwrap();
    }
}

#[test]
fn agent_prompt_waits_and_prints_the_go_report() {
    let done = json!({"success":true,"status":"completed","data":{"n":1},"model":"custom-model","creditsUsed":14});
    let report = "=== Agent Execution Results ===\n\
                  Status:       completed\n\
                  Success:      true\n\
                  Model Used:   custom-model\n\
                  Credits Used: 14\n\
                  \nExtracted Data:\n{\n  \"n\": 1\n}\n";
    for json_output in [false, true] {
        let fixture = Fixture::new(vec![
            (200, json!({"success":true,"id":"job-1"})),
            (200, json!({"success":true,"status":"queued"})),
            (200, done.clone()),
        ]);
        let mut args = vec![
            "agent",
            "find prices",
            "--wait",
            "--model",
            "custom-model",
            "--urls",
            "example.com",
            "--poll-interval",
            "1",
            "--timeout",
            "20",
        ];
        if json_output {
            args.push("--json");
        }
        let text = stdout(&fixture.run(&args));
        if json_output {
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), done);
            assert!(text.lines().count() > 1, "JSON is indented");
        } else {
            assert_eq!(text, report);
        }
        let requests = fixture.worker.join().unwrap();
        assert_eq!(requests[0].2["model"], "custom-model");
        assert_eq!(requests[0].2["urls"], json!(["example.com"]));
        assert_eq!(requests[2].1, "/v2/agent/job-1");
    }
    let fixture = Fixture::new(vec![(200, done)]);
    assert_eq!(
        stdout(&fixture.run(&["agent", "job-1", "--status"])),
        report
    );
    fixture.worker.join().unwrap();
}

#[test]
fn agent_status_cancel_and_failures_keep_their_details() {
    let failed = json!({"success":false,"status":"failed","error":"boom"});
    let report = "=== Agent Execution Results ===\n\
                  Status:       failed\n\
                  Success:      false\n\
                  Error Details: boom\n\n";
    let fixture = Fixture::new(vec![(200, failed.clone())]);
    assert_eq!(
        stdout(&fixture.run(&["agent", "job-1", "--status"])),
        report
    );
    fixture.worker.join().unwrap();

    let fixture = Fixture::new(vec![
        (200, json!({"success":true,"id":"job-1"})),
        (200, failed),
    ]);
    let output = fixture.run(&["agent", "find prices"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), report);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("Job: job-1\n"), "{stderr}");
    assert!(stderr.contains("boom"), "{stderr}");
    fixture.worker.join().unwrap();

    let fixture = Fixture::new(vec![(200, json!({"success":true}))]);
    let text = stdout(&fixture.run(&["agent", "job-1", "--cancel"]));
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["success"],
        true
    );
    let requests = fixture.worker.join().unwrap();
    assert_eq!(
        (requests[0].0.as_str(), requests[0].1.as_str()),
        ("DELETE", "/v2/agent/job-1")
    );
    for flag in ["--status", "--cancel"] {
        let output = cli(&["agent", "../other", flag])
            .env("FIRECRAWL_API_URL", "http://127.0.0.1:1")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8(output.stderr).unwrap().contains("job ID"));
    }
}

#[test]
fn server_error_messages_reach_the_user() {
    for (code, body, expected) in [
        (
            404,
            json!({"success":false,"error":"Agent job not found"}),
            "Agent job not found",
        ),
        (401, json!({"error":"Unauthorized"}), "Unauthorized"),
        (400, json!({"message":"bad request"}), "bad request"),
        (429, json!({"error":null}), "429"),
        (403, json!({"error":{"code":7}}), "{\"code\":7}"),
    ] {
        let fixture = Fixture::new(vec![(code, body)]);
        let output = fixture.run(&["agent", "job-1", "--status"]);
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(expected), "{stderr}");
        fixture.worker.join().unwrap();
    }
    let fixture = Fixture::new(vec![(
        200,
        json!({"success":false,"error":"blocked","details":{"site":"x"}}),
    )]);
    let output = fixture.run(&["scrape", "https://example.com"]);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("blocked") && stderr.contains("site"),
        "{stderr}"
    );
    fixture.worker.join().unwrap();
}

#[test]
fn empty_settings_count_as_unset_and_bare_invocation_prints_help() {
    let output = cli(&["map", "https://example.com"])
        .env("FIRECRAWL_API_URL", "")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("set --api-url or FIRECRAWL_API_URL")
    );
    for args in [&[][..], &["--json"]] {
        let output = cli(args).env("FIRECRAWL_API_URL", "").output().unwrap();
        assert!(stdout(&output).contains("scrape"));
        assert!(output.stderr.is_empty());
    }
    let output = cli(&["--format", "html", "scrape", "https://example.com"])
        .env("FIRECRAWL_API_URL", "http://127.0.0.1:1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("put format after scrape"), "{stderr}");
}

fn save(fixture: Fixture, path: &Path) {
    let output = fixture.run(&[
        "scrape",
        "https://example.com",
        "--output",
        path.to_str().unwrap(),
    ]);
    assert_eq!(stdout(&output), "");
    fixture.worker.join().unwrap();
}

#[cfg(unix)]
#[test]
fn output_files_get_ordinary_permissions_and_keep_existing_ones() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = tempfile::tempdir().unwrap();
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let plain = dir.path().join("plain");
    std::fs::write(&plain, "").unwrap();
    let created = dir.path().join("created.md");
    save(Fixture::new(page()), &created);
    assert_eq!(mode(&created), mode(&plain));
    assert_eq!(std::fs::read_to_string(&created).unwrap(), "# Title");

    let existing = dir.path().join("existing.md");
    std::fs::write(&existing, "old").unwrap();
    std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o640)).unwrap();
    let link = dir.path().join("link.md");
    symlink(&existing, &link).unwrap();
    save(Fixture::new(page()), &link);
    assert_eq!(std::fs::read_to_string(&existing).unwrap(), "# Title");
    assert_eq!(mode(&existing), 0o640);
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());

    let fixture = Fixture::new(page());
    let output = fixture.run(&["scrape", "https://example.com", "--output", "/dev/stdout"]);
    assert_eq!(stdout(&output), "# Title");
    fixture.worker.join().unwrap();
}

/// Runs the command against a fixture and returns the body it received.
fn sent(args: &[&str], response: Value) -> Value {
    let fixture = Fixture::new(vec![(200, response)]);
    let output = fixture.run(args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    let mut body = fixture.body();
    // The client identifies itself on these two endpoints only.
    if args.iter().any(|arg| matches!(*arg, "scrape" | "search")) {
        let origin = body.as_object_mut().unwrap().remove("origin").unwrap();
        assert!(origin.as_str().unwrap().starts_with("rust-sdk@"));
    }
    body
}

#[test]
fn unset_options_are_absent_from_request_bodies() {
    let data = || json!({"success":true,"data":{"markdown":"x"}});
    let links = || json!({"success":true,"links":[]});
    for (args, response, expected) in [
        (
            vec!["scrape", "https://e"],
            data(),
            json!({"url":"https://e","formats":["markdown"]}),
        ),
        (
            vec!["scrape", "https://e", "--html"],
            data(),
            json!({"url":"https://e","formats":["html"]}),
        ),
        (
            vec!["scrape", "https://e", "--only-main-content"],
            data(),
            json!({"url":"https://e","formats":["markdown"],"onlyMainContent":true}),
        ),
        (
            vec!["scrape", "https://e", "--only-main-content=false"],
            data(),
            json!({"url":"https://e","formats":["markdown"],"onlyMainContent":false}),
        ),
        (
            vec!["scrape", "https://e", "--schema", r#"{"type":"object"}"#],
            data(),
            json!({"url":"https://e","formats":["markdown",{"type":"json","schema":{"type":"object"}}]}),
        ),
        (
            vec!["map", "https://e"],
            links(),
            json!({"url":"https://e"}),
        ),
        (
            vec!["map", "https://e", "--limit", "100"],
            links(),
            json!({"url":"https://e","limit":100}),
        ),
        (vec!["search", "q"], data(), json!({"query":"q"})),
        (
            vec![
                "search",
                "q",
                "--limit",
                "5",
                "--country",
                "US",
                "--timeout",
                "60000",
            ],
            data(),
            json!({"query":"q","limit":5,"country":"US","timeout":60000}),
        ),
        (
            vec!["search", "q", "--scrape"],
            data(),
            json!({"query":"q","scrapeOptions":{"formats":["markdown"],"onlyMainContent":true}}),
        ),
        (
            vec!["agent", "create", "p"],
            json!({"success":true,"id":"job-1"}),
            json!({"prompt":"p"}),
        ),
    ] {
        assert_eq!(sent(&args, response), expected, "{args:?}");
    }
    // The shortcut has its own copy of the options.
    let fixture = Fixture::new(page());
    stdout(&fixture.run(&["https://e"]));
    assert!(fixture.body().get("onlyMainContent").is_none());
}

#[test]
fn transient_failures_are_repeated_three_times_with_doubling_delays() {
    let workers = [
        (408, vec!["scrape", "https://e"]),
        (409, vec!["map", "https://e"]),
        (500, vec!["search", "q"]),
        (503, vec!["agent", "job-1", "--status"]),
        (599, vec!["agent", "job-1", "--cancel"]),
    ]
    .map(|(code, args)| {
        std::thread::spawn(move || {
            let error = (code, json!({"success":false,"error":"still broken"}));
            let fixture = Fixture::new(vec![error; 4]);
            let started = std::time::Instant::now();
            let output = fixture.run(&args);
            let elapsed = started.elapsed();
            assert_eq!(output.status.code(), Some(1), "{args:?}");
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert!(stderr.contains("still broken"), "{stderr}");
            // 0.5, 1 and 2 seconds.
            assert!(elapsed >= Duration::from_millis(3500), "{elapsed:?}");
            assert!(elapsed < Duration::from_secs(9), "{elapsed:?}");
            let requests = fixture.worker.join().unwrap();
            assert_eq!(requests.len(), 4);
            assert!(requests.windows(2).all(|pair| pair[0] == pair[1]));
        })
    });
    for worker in workers {
        worker.join().unwrap();
    }
}

#[test]
fn a_repeated_request_can_succeed_and_final_errors_are_not_repeated() {
    let mut responses = vec![(502, json!({"error":"bad gateway"}))];
    responses.extend(page());
    let fixture = Fixture::new(responses);
    assert_eq!(stdout(&fixture.run(&["scrape", "https://e"])), "# Title\n");
    assert_eq!(fixture.worker.join().unwrap().len(), 2);

    // Polling survives one failure and the task is created once.
    let fixture = Fixture::new(vec![
        (200, json!({"success":true,"id":"job-1"})),
        (500, json!({})),
        (200, json!({"success":true,"status":"completed"})),
    ]);
    stdout(&fixture.run(&["agent", "find prices"]));
    let requests = fixture.worker.join().unwrap();
    let methods: Vec<_> = requests.iter().map(|request| request.0.as_str()).collect();
    assert_eq!(methods, ["POST", "GET", "GET"]);

    for code in [400, 401, 402, 404, 429] {
        let fixture = Fixture::new(vec![(code, json!({"error":"final"}))]);
        let output = fixture.run(&["scrape", "https://e"]);
        assert_eq!(output.status.code(), Some(1));
        // A second attempt would report the closed fixture instead.
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("final"), "{code}: {stderr}");
        assert_eq!(fixture.worker.join().unwrap().len(), 1);
    }
}

#[test]
fn dropped_connections_repeat_reads_but_never_agent_creation() {
    use std::io::Read;
    for (args, expected) in [
        (vec!["map", "https://e"], 4),
        (vec!["agent", "create", "p"], 1),
        (vec!["agent", "p"], 1),
    ] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let mut child = cli(&args)
            .env("FIRECRAWL_API_URL", url)
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut accepted = 0;
        let status = loop {
            if let Ok((mut stream, _)) = listener.accept() {
                accepted += 1;
                // Receive the request, then close without answering.
                stream
                    .set_nonblocking(false)
                    .and_then(|()| stream.read(&mut [0; 4096]))
                    .unwrap();
            }
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(status.code(), Some(1));
        assert_eq!(accepted, expected, "{args:?}");
    }
}

#[test]
fn agent_creation_repeats_only_while_the_server_is_unreachable() {
    let reserved = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = reserved.local_addr().unwrap();
    drop(reserved);
    let started = std::time::Instant::now();
    let output = cli(&["agent", "create", "p"])
        .env("FIRECRAWL_API_URL", format!("http://{address}"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(started.elapsed() >= Duration::from_millis(3500));
    for code in [408, 409, 500, 502, 503] {
        let fixture = Fixture::new(vec![(code, json!({"success":true,"id":"job-1"}))]);
        assert_eq!(
            fixture.run(&["agent", "create", "p"]).status.code(),
            Some(1)
        );
        assert_eq!(fixture.worker.join().unwrap().len(), 1, "{code}");
    }
}

#[cfg(unix)]
#[test]
fn cancellation_interrupts_the_delay_between_attempts() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let mut child = cli(&["scrape", "https://e"])
        .env(
            "FIRECRAWL_API_URL",
            format!("http://{}", server.server_addr()),
        )
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // Two failures leave the command in its one-second delay.
    for _ in 0..2 {
        let request = server
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        request.respond(tiny_http::Response::empty(503)).unwrap();
    }
    std::thread::sleep(Duration::from_millis(200));
    let interrupted = std::time::Instant::now();
    let sent = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    assert_eq!(child.wait().unwrap().code(), Some(130));
    assert!(interrupted.elapsed() < Duration::from_millis(700));
    assert!(server.try_recv().unwrap().is_none());
}

#[test]
fn attempts_have_their_own_deadline() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr());
    let output = std::thread::spawn(move || {
        cli(&["scrape", "https://e", "--timeout", "300ms"])
            .env("FIRECRAWL_API_URL", url)
            .output()
            .unwrap()
    });
    let mut held = Vec::new();
    while let Some(request) = server.recv_timeout(Duration::from_secs(4)).unwrap() {
        held.push(request);
        if held.len() == 4 {
            break;
        }
    }
    let output = output.join().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(held.len(), 4);
}
