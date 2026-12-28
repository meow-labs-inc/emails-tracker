use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const ADMIN_TOKEN: &str = "integration-test-secret";
// base64("admin:integration-test-secret")
const ADMIN_BASIC_AUTH: &str = "Basic YWRtaW46aW50ZWdyYXRpb24tdGVzdC1zZWNyZXQ=";

struct WranglerHarness {
    port: u16,
    child: Child,
    persist_dir: PathBuf,
}

impl Drop for WranglerHarness {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.persist_dir);
    }
}

impl WranglerHarness {
    fn start() -> Self {
        let port = pick_free_port();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let persist_dir = std::env::temp_dir().join(format!("emails-tracker-it-{nanos}"));
        std::fs::create_dir_all(&persist_dir).expect("create temp persist dir");

        // 1. Apply D1 migrations locally into isolated persist_dir using wrangler.example.toml
        let migrate = Command::new("npx")
            .args([
                "wrangler@latest",
                "d1",
                "migrations",
                "apply",
                "DB",
                "--local",
                "-c",
                "wrangler.example.toml",
                "--persist-to",
                persist_dir.to_str().unwrap(),
            ])
            .stdin(Stdio::null())
            .output()
            .expect("failed to run wrangler d1 migrations apply");
        assert!(
            migrate.status.success(),
            "D1 migrations failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&migrate.stdout),
            String::from_utf8_lossy(&migrate.stderr)
        );

        // 2. Start local wrangler dev with real WASM Worker, local D1, and Static Assets
        let child = Command::new("npx")
            .args([
                "wrangler@latest",
                "dev",
                "--local",
                "-c",
                "wrangler.example.toml",
                "--ip",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--persist-to",
                persist_dir.to_str().unwrap(),
                "--var",
                &format!("ADMIN_TOKEN:{ADMIN_TOKEN}"),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("failed to spawn wrangler dev");

        let harness = Self {
            port,
            child,
            persist_dir,
        };
        harness.wait_until_ready();
        harness
    }

    fn wait_until_ready(&self) {
        let deadline = Instant::now() + Duration::from_secs(45);
        while Instant::now() < deadline {
            if let Ok(resp) = self.request(
                "GET",
                "/admin/api/settings",
                &[("Authorization", &format!("Bearer {ADMIN_TOKEN}"))],
                None,
            ) && resp.status == 200
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        panic!("wrangler dev did not become ready on port {}", self.port);
    }

    fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> std::io::Result<HttpResp> {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port))?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;

        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n",
            self.port
        );
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        if let Some(b) = body {
            req.push_str(&format!("Content-Length: {}\r\n", b.len()));
        }
        req.push_str("\r\n");
        stream.write_all(req.as_bytes())?;
        if let Some(b) = body {
            stream.write_all(b.as_bytes())?;
        }
        stream.flush()?;

        let mut raw = Vec::new();
        stream.read_to_end(&mut raw)?;
        Ok(parse_http_response(&raw, method == "HEAD"))
    }

    fn admin_request(&self, method: &str, path: &str, body: Option<&Value>) -> HttpResp {
        let auth = format!("Bearer {ADMIN_TOKEN}");
        let body_str = body.map(|v| v.to_string());
        let mut headers = vec![("Authorization", auth.as_str())];
        if body_str.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        self.request(method, path, &headers, body_str.as_deref())
            .expect("admin HTTP request failed")
    }
}

struct HttpResp {
    status: u16,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

impl HttpResp {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|e| panic!("invalid JSON ({e}): {}", self.text()))
    }
}

fn pick_free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().unwrap().port()
}

fn parse_http_response(raw: &[u8], is_head: bool) -> HttpResp {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("missing HTTP header separator");
    let head = std::str::from_utf8(&raw[..split]).expect("UTF-8 HTTP headers");
    let mut lines = head.split("\r\n");
    let status_line = lines.next().expect("status line");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .expect("HTTP status code")
        .parse()
        .expect("numeric status code");

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let raw_body = &raw[split + 4..];
    let body = if is_head || status == 204 {
        Vec::new()
    } else if headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
    {
        decode_chunked(raw_body)
    } else {
        raw_body.to_vec()
    };

    HttpResp {
        status,
        headers,
        body,
    }
}

fn decode_chunked(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(pos) = data.windows(2).position(|w| w == b"\r\n") {
        let size_str = std::str::from_utf8(&data[..pos]).unwrap_or("0").trim();
        let size_hex = size_str.split(';').next().unwrap_or("0");
        let size = usize::from_str_radix(size_hex, 16).unwrap_or(0);
        data = &data[pos + 2..];
        if size == 0 || data.len() < size {
            break;
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    out
}

#[test]
fn end_to_end_worker_routing_slashes_d1_and_admin() {
    let app = WranglerHarness::start();

    // ------------------------------------------------------------------
    // 1. Admin auth & Static Assets
    // ------------------------------------------------------------------
    let unauth_api = app
        .request("GET", "/admin/api/settings", &[], None)
        .unwrap();
    assert_eq!(unauth_api.status, 401);
    assert!(
        unauth_api
            .header("www-authenticate")
            .unwrap_or("")
            .contains("Basic")
    );

    let unauth_ui = app.request("GET", "/admin/", &[], None).unwrap();
    assert_eq!(unauth_ui.status, 401);

    let wrong_auth = app
        .request(
            "GET",
            "/admin/api/settings",
            &[("Authorization", "Bearer wrong-token")],
            None,
        )
        .unwrap();
    assert_eq!(wrong_auth.status, 401);

    let admin_no_slash = app
        .request(
            "GET",
            "/admin",
            &[("Authorization", ADMIN_BASIC_AUTH)],
            None,
        )
        .unwrap();
    assert!(
        matches!(admin_no_slash.status, 200 | 307 | 308),
        "expected 200 or redirect for /admin, got {}",
        admin_no_slash.status
    );

    let admin_html = app
        .request(
            "GET",
            "/admin/",
            &[("Authorization", ADMIN_BASIC_AUTH)],
            None,
        )
        .unwrap();
    assert_eq!(admin_html.status, 200);
    assert!(admin_html.text().contains("<div id=\"app\"></div>"));
    assert!(admin_html.text().contains("/admin/app.js"));

    let admin_css = app
        .request(
            "GET",
            "/admin/styles.css",
            &[("Authorization", ADMIN_BASIC_AUTH)],
            None,
        )
        .unwrap();
    assert_eq!(admin_css.status, 200);
    assert!(
        admin_css
            .header("content-type")
            .unwrap_or("")
            .contains("text/css")
    );

    let admin_js = app
        .request(
            "GET",
            "/admin/app.js",
            &[("Authorization", ADMIN_BASIC_AUTH)],
            None,
        )
        .unwrap();
    assert_eq!(admin_js.status, 200);
    assert!(!admin_js.body.is_empty());

    // ------------------------------------------------------------------
    // 2. Non-tracked routes return 204 (and /card/* returns HTML) without D1 writes
    // ------------------------------------------------------------------
    for path in [
        "/",
        "/favicon.ico",
        "/robots.txt",
        "/wp-login.php",
        "/img",
        "/img/",
        "/img///",
        "/go",
        "/go/",
        "/go///",
        "/imgs/future/per-rcpt.png",
    ] {
        let resp = app.request("GET", path, &[], None).unwrap();
        assert_eq!(resp.status, 204, "expected 204 for {path}");
    }

    let card = app.request("GET", "/card/holiday", &[], None).unwrap();
    assert_eq!(card.status, 200);
    assert!(card.text().contains("Merry Christmas"));

    // ------------------------------------------------------------------
    // 3. Tracked /img/* routes WITH nested slashes, probes, and CORS preflight
    // ------------------------------------------------------------------
    // Preflight OPTIONS must return 204 + CORS headers and MUST NOT create a pixel
    let preflight = app
        .request("OPTIONS", "/img/2026/12/preflight-only.woff2", &[], None)
        .unwrap();
    assert_eq!(preflight.status, 204);
    assert_eq!(preflight.header("access-control-allow-origin"), Some("*"));
    assert!(
        preflight
            .header("access-control-allow-methods")
            .unwrap_or("")
            .contains("GET")
    );

    // Simple pixel without nested slashes (prime 5x3 PNG with per-pixel tEXt hash chunk)
    let simple = app.request("GET", "/img/simple.png", &[], None).unwrap();
    assert_eq!(simple.status, 200);
    assert_eq!(simple.header("content-type"), Some("image/png"));
    assert_eq!(simple.header("cache-control"), Some("max-age=60, private"));
    assert_eq!(simple.header("x-frame-options"), Some("deny"));
    assert_eq!(simple.header("x-robots-tag"), Some("noindex, nofollow"));
    assert_eq!(simple.header("pragma"), None);
    assert_eq!(simple.header("expires"), None);
    assert!(simple.body.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(&simple.body[16..20], &5u32.to_be_bytes());
    assert_eq!(&simple.body[20..24], &3u32.to_be_bytes());
    assert!(simple.body.windows(12).any(|w| w == b"tEXtComment\0"));

    // Multi-slash path under /img/ with full proxy/client headers
    let nested_img = app
        .request(
            "GET",
            "/img/2026/12/campaign/alice.png",
            &[
                ("User-Agent", "IntegrationTestAgent/1.0"),
                ("Referer", "https://mail.example.com/"),
                ("Accept-Language", "en-CA,en;q=0.9"),
                ("X-Real-Ip", "203.0.113.42"),
                ("X-Forwarded-For", "203.0.113.42, 198.51.100.1"),
                ("Via", "1.1 proxy.example.net"),
                ("Forwarded", "for=203.0.113.42;proto=https"),
            ],
            None,
        )
        .unwrap();
    assert_eq!(nested_img.status, 200);
    assert_eq!(nested_img.header("content-type"), Some("image/png"));
    assert!(nested_img.body.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(nested_img.body.windows(12).any(|w| w == b"tEXtComment\0"));
    assert_ne!(
        simple.body, nested_img.body,
        "different pixel names should embed different tEXt hashes"
    );

    // Experimental probes with slashes: .woff2, .css, .svg, and HEAD
    let woff2 = app
        .request("GET", "/img/2026/12/exp-font.WOFF2", &[], None)
        .unwrap();
    assert_eq!(woff2.status, 200);
    assert_eq!(woff2.header("content-type"), Some("font/woff2"));
    assert_eq!(woff2.header("access-control-allow-origin"), Some("*"));
    assert!(woff2.body.is_empty());

    let css = app
        .request("GET", "/img/2026/12/exp-style.css", &[], None)
        .unwrap();
    assert_eq!(css.status, 200);
    assert_eq!(css.header("content-type"), Some("text/css; charset=utf-8"));
    assert_eq!(css.text(), "/* */");

    let svg = app
        .request("GET", "/img/2026/12/exp-icon.svg", &[], None)
        .unwrap();
    assert_eq!(svg.status, 200);
    assert_eq!(
        svg.header("content-type"),
        Some("image/svg+xml; charset=utf-8")
    );
    assert!(svg.text().starts_with("<svg"));

    let head_img = app
        .request("HEAD", "/img/2026/12/head-check.png", &[], None)
        .unwrap();
    assert_eq!(head_img.status, 200);
    assert_eq!(head_img.header("content-type"), Some("image/png"));

    // Proxy classification end-to-end checks (Google, Yahoo CIDR, Apple MPP)
    let google_hit = app
        .request(
            "GET",
            "/img/2026/12/proxy-check.png",
            &[(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 5.1; rv:11.0) Gecko Firefox/11.0 (via ggpht.com GoogleImageProxy)",
            )],
            None,
        )
        .unwrap();
    assert_eq!(google_hit.status, 200);

    let yahoo_hit = app
        .request(
            "GET",
            "/img/2026/12/proxy-check.png",
            &[
                ("X-Real-Ip", "67.195.50.12"),
                ("User-Agent", "Mozilla/5.0"),
            ],
            None,
        )
        .unwrap();
    assert_eq!(yahoo_hit.status, 200);

    let apple_mpp_hit = app
        .request(
            "GET",
            "/img/2026/12/proxy-check.png",
            &[
                ("X-Real-Ip", "2a09:bac2:1c40:1ed2::312:60"),
                ("User-Agent", "Mozilla/5.0"),
            ],
            None,
        )
        .unwrap();
    assert_eq!(apple_mpp_hit.status, 200);

    // ------------------------------------------------------------------
    // 4. Tracked /go/* routes WITH nested slashes
    // ------------------------------------------------------------------
    let go_ok = app
        .request(
            "GET",
            "/go/2026/12/promo?to=https://example.com/landing",
            &[],
            None,
        )
        .unwrap();
    assert_eq!(go_ok.status, 302);
    assert_eq!(
        go_ok.header("location"),
        Some("https://example.com/landing")
    );

    let go_no_target = app
        .request("GET", "/go/2026/12/no-target", &[], None)
        .unwrap();
    assert_eq!(go_no_target.status, 204);

    let go_bad_scheme = app
        .request(
            "GET",
            "/go/2026/12/bad-scheme?to=javascript:alert(1)",
            &[],
            None,
        )
        .unwrap();
    assert_eq!(go_bad_scheme.status, 204);

    // Give ctx.wait_until async D1 writes a brief moment to settle
    std::thread::sleep(Duration::from_millis(400));

    // ------------------------------------------------------------------
    // 5. Admin API + D1 verification
    // ------------------------------------------------------------------
    let pixels_resp = app.admin_request("GET", "/admin/api/pixels", None);
    assert_eq!(pixels_resp.status, 200);
    let pixels = pixels_resp.json()["pixels"].as_array().unwrap().clone();
    let pixel_ids: Vec<&str> = pixels.iter().map(|p| p["id"].as_str().unwrap()).collect();

    for expected in [
        "img/simple.png",
        "img/2026/12/campaign/alice.png",
        "img/2026/12/exp-font.WOFF2",
        "img/2026/12/exp-style.css",
        "img/2026/12/exp-icon.svg",
        "img/2026/12/head-check.png",
        "go/2026/12/promo",
        "go/2026/12/no-target",
        "go/2026/12/bad-scheme",
    ] {
        assert!(
            pixel_ids.contains(&expected),
            "expected pixel '{expected}' in {pixel_ids:?}"
        );
    }

    // Ensure none of the non-tracked routes or OPTIONS preflight created pixels
    for forbidden in [
        "",
        "favicon.ico",
        "robots.txt",
        "wp-login.php",
        "card/holiday",
        "imgs/future/per-rcpt.png",
        "img/2026/12/preflight-only.woff2",
    ] {
        assert!(
            !pixel_ids.contains(&forbidden),
            "unexpected pixel '{forbidden}' in {pixel_ids:?}"
        );
    }

    // Verify all persisted event fields for multi-slash pixel
    let encoded_pid = "img%2F2026%2F12%2Fcampaign%2Falice.png";
    let ev_resp = app.admin_request(
        "GET",
        &format!("/admin/api/events?pixel_id={encoded_pid}"),
        None,
    );
    assert_eq!(ev_resp.status, 200);
    let ev_json = ev_resp.json();
    assert_eq!(ev_json["total"], 1);
    let ev = &ev_json["events"][0];
    assert_eq!(ev["path"], "/img/2026/12/campaign/alice.png");
    assert_eq!(ev["ua"], "IntegrationTestAgent/1.0");
    assert_eq!(ev["referer"], "https://mail.example.com/");
    assert_eq!(ev["lang"], "en-CA,en;q=0.9");
    assert_eq!(ev["xrip"], "203.0.113.42");
    assert_eq!(ev["xff"], "203.0.113.42, 198.51.100.1");
    assert_eq!(ev["via"], "1.1 proxy.example.net");
    assert_eq!(ev["forwarded"], "for=203.0.113.42;proto=https");

    let event_ts = ev["ts"].as_i64().expect("event ts");
    let event_utc = ev["time_utc"].as_str().expect("event time_utc");

    // Update pixel metadata and per-pixel TG toggle
    let patch_resp = app.admin_request(
        "PATCH",
        &format!("/admin/api/pixel?id={encoded_pid}"),
        Some(&json!({
            "label": "Q3 Roadmap",
            "recipient": "Alice Rivera",
            "notify_tg": false,
        })),
    );
    assert_eq!(patch_resp.status, 200);
    let patched = &patch_resp.json()["pixel"];
    assert_eq!(patched["label"], "Q3 Roadmap");
    assert_eq!(patched["recipient"], "Alice Rivera");
    assert_eq!(patched["notify_tg"], 0);

    // Toggle global Telegram notifications
    let put_off = app.admin_request(
        "PUT",
        "/admin/api/settings",
        Some(&json!({ "tg_enabled": false })),
    );
    assert_eq!(put_off.status, 200);
    let get_off = app.admin_request("GET", "/admin/api/settings", None);
    assert_eq!(get_off.json()["tg_enabled"], false);
    assert_eq!(get_off.json()["auth_configured"], true);

    let put_on = app.admin_request(
        "PUT",
        "/admin/api/settings",
        Some(&json!({ "tg_enabled": true })),
    );
    assert_eq!(put_on.status, 200);

    // Match Mailsuite event against the multi-slash pixel (preview -> commit -> verify -> delete)
    let ms_minute_ts = event_ts - (event_ts % 60);
    let preview = app.admin_request(
        "POST",
        "/admin/api/mailsuite/match",
        Some(&json!({
            "pixel_id": "/img/2026/12/campaign/alice.png",
            "window_secs": 120,
            "commit": false,
            "events": [{
                "ts": ms_minute_ts,
                "time_utc": event_utc,
                "recipient": "Alice Rivera",
                "subject": "Q3 Roadmap Sync",
                "event_type": "open",
                "has_seconds": false
            }]
        })),
    );
    assert_eq!(preview.status, 200);
    assert_eq!(preview.json()["matched_count"], 1);
    assert_eq!(preview.json()["inserted_count"], 0);

    let commit = app.admin_request(
        "POST",
        "/admin/api/mailsuite/match",
        Some(&json!({
            "pixel_id": "img/2026/12/campaign/alice.png",
            "window_secs": 120,
            "commit": true,
            "events": [{
                "ts": ms_minute_ts,
                "time_utc": event_utc,
                "recipient": "Alice Rivera",
                "subject": "Q3 Roadmap Sync",
                "event_type": "open",
                "has_seconds": false
            }]
        })),
    );
    assert_eq!(commit.status, 200);
    assert_eq!(commit.json()["inserted_count"], 1);

    let linked_ev = app.admin_request(
        "GET",
        &format!("/admin/api/events?pixel_id={encoded_pid}"),
        None,
    );
    assert_eq!(
        linked_ev.json()["events"][0]["ms_recipient"],
        "Alice Rivera"
    );

    let clear_ms = app.admin_request(
        "DELETE",
        &format!("/admin/api/mailsuite?pixel_id={encoded_pid}"),
        None,
    );
    assert_eq!(clear_ms.status, 200);

    // Verify backend proxy classification tags on /img/2026/12/proxy-check.png
    let proxy_ev_resp = app.admin_request(
        "GET",
        "/admin/api/events?pixel_id=img%2F2026%2F12%2Fproxy-check.png",
        None,
    );
    assert_eq!(proxy_ev_resp.status, 200);
    let proxy_events = proxy_ev_resp.json()["events"].as_array().unwrap().clone();
    assert_eq!(proxy_events.len(), 3);
    let all_tag_ids: Vec<String> = proxy_events
        .iter()
        .flat_map(|ev| {
            ev["tags"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["id"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(all_tag_ids.contains(&"google".to_string()), "{all_tag_ids:?}");
    assert!(all_tag_ids.contains(&"yahoo".to_string()), "{all_tag_ids:?}");
    assert!(
        all_tag_ids.contains(&"apple_mpp".to_string()),
        "{all_tag_ids:?}"
    );

    // ------------------------------------------------------------------
    // 6. Recipient behaviors: updated on Mailsuite match, exact email key, idempotent rebuild
    // ------------------------------------------------------------------
    let proxy_ts = proxy_events[0]["ts"].as_i64().unwrap();
    let proxy_utc = proxy_events[0]["time_utc"].as_str().unwrap();
    let beh_commit = app.admin_request(
        "POST",
        "/admin/api/mailsuite/match",
        Some(&json!({
            "pixel_id": "img/2026/12/proxy-check.png",
            "window_secs": 120,
            "commit": true,
            "update_pixel_meta": true,
            "sent_to": "Bella Cat <Bella.Cat+vip@Example.com>, Jack Cat <jack@example.com>",
            "events": [
                {
                    "ts": proxy_ts,
                    "time_utc": proxy_utc,
                    "recipient": "Bella Cat",
                    "event_type": "open",
                    "has_seconds": true
                },
                {
                    "ts": proxy_ts,
                    "time_utc": proxy_utc,
                    "recipient": "Bella.Cat+vip@Example.com",
                    "event_type": "open",
                    "has_seconds": true
                },
                {
                    "ts": proxy_ts,
                    "time_utc": proxy_utc,
                    "recipient": "bella.cat+vip@example.com",
                    "event_type": "open",
                    "has_seconds": true
                }
            ]
        })),
    );
    assert_eq!(beh_commit.status, 200);
    assert_eq!(beh_commit.json()["inserted_count"], 3);

    // Exact email key without canonicalization: uppercase & lowercase keys must remain separate
    let beh_list = app.admin_request("GET", "/admin/api/behaviors", None);
    assert_eq!(beh_list.status, 200);
    let beh_map = beh_list.json()["behaviors"].as_object().unwrap().clone();
    assert!(
        beh_map.contains_key("Bella.Cat+vip@Example.com"),
        "missing exact-case email key in {beh_map:?}"
    );
    assert!(
        beh_map.contains_key("bella.cat+vip@example.com"),
        "missing lowercase distinct email key in {beh_map:?}"
    );
    let bella_beh = &beh_map["Bella.Cat+vip@Example.com"];
    assert_eq!(bella_beh["total_events"], 2);
    let prob_sum: f64 = bella_beh["clients"]
        .as_object()
        .unwrap()
        .values()
        .map(|v| v["probability"].as_f64().unwrap())
        .sum();
    assert!((prob_sum - 1.0).abs() < 1e-6, "prob_sum={prob_sum}");

    // Single-email lookup via ?email=...
    let beh_one = app.admin_request(
        "GET",
        "/admin/api/behaviors?email=Bella.Cat%2Bvip%40Example.com",
        None,
    );
    assert_eq!(beh_one.status, 200);
    assert_eq!(beh_one.json()["behavior"]["total_events"], 2);

    // Separate rebuild endpoint must be idempotent across repeated invocations
    let rebuild1 = app.admin_request("POST", "/admin/api/behaviors/rebuild", None);
    assert_eq!(rebuild1.status, 200);
    let r1 = rebuild1.json();
    assert_eq!(r1["rebuilt_count"], 2);

    let rebuild2 = app.admin_request("POST", "/admin/api/behaviors/rebuild", None);
    assert_eq!(rebuild2.status, 200);
    let r2 = rebuild2.json();
    assert_eq!(r2["rebuilt_count"], 2);
    assert_eq!(
        r1["behaviors"]["Bella.Cat+vip@Example.com"]["clients"],
        r2["behaviors"]["Bella.Cat+vip@Example.com"]["clients"]
    );
    assert_eq!(
        r1["behaviors"]["bella.cat+vip@example.com"]["clients"],
        r2["behaviors"]["bella.cat+vip@example.com"]["clients"]
    );

    // Also match a second pixel for an unrelated recipient to prove per-email updates stay isolated
    let simple_ev_resp = app.admin_request(
        "GET",
        "/admin/api/events?pixel_id=img%2Fsimple.png",
        None,
    );
    let simple_ev = &simple_ev_resp.json()["events"][0];
    let simple_commit = app.admin_request(
        "POST",
        "/admin/api/mailsuite/match",
        Some(&json!({
            "pixel_id": "img/simple.png",
            "window_secs": 120,
            "commit": true,
            "events": [{
                "ts": simple_ev["ts"],
                "time_utc": simple_ev["time_utc"],
                "recipient": "Jack@Proton.me",
                "event_type": "open",
                "has_seconds": true
            }]
        })),
    );
    assert_eq!(simple_commit.status, 200);
    let beh_with_jack = app.admin_request("GET", "/admin/api/behaviors", None);
    assert_eq!(
        beh_with_jack.json()["behaviors"].as_object().unwrap().len(),
        3
    );

    // Clearing Mailsuite matches for proxy-check removes Bella's entries while keeping Jack intact
    let clear_proxy_ms = app.admin_request(
        "DELETE",
        "/admin/api/mailsuite?pixel_id=img%2F2026%2F12%2Fproxy-check.png",
        None,
    );
    assert_eq!(clear_proxy_ms.status, 200);
    let beh_after_clear = app.admin_request("GET", "/admin/api/behaviors", None);
    let remaining = beh_after_clear.json()["behaviors"]
        .as_object()
        .unwrap()
        .clone();
    assert_eq!(remaining.len(), 1);
    assert!(remaining.contains_key("Jack@Proton.me"));

    // Clean up Jack's match too
    let clear_simple_ms = app.admin_request(
        "DELETE",
        "/admin/api/mailsuite?pixel_id=img%2Fsimple.png",
        None,
    );
    assert_eq!(clear_simple_ms.status, 200);
    let beh_empty = app.admin_request("GET", "/admin/api/behaviors", None);
    assert_eq!(beh_empty.json()["behaviors"].as_object().unwrap().len(), 0);

    // Unknown API route returns 404 JSON
    let not_found = app.admin_request("GET", "/admin/api/does-not-exist", None);
    assert_eq!(not_found.status, 404);
}
