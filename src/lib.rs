mod admin;
mod consts;
mod db;
mod png;
mod telegram;

use serde::Serialize;
use worker::*;

const CF_PING_IP: &str = "2a06:98c0:3600::103";

#[derive(Serialize)]
struct LogEntry {
    time_utc: String,
    path: String,
    ip: Option<String>,
    xff: Option<String>,
    xrip: Option<String>,
    via: Option<String>,
    forwarded: Option<String>,
    country: Option<String>,
    region: Option<String>,
    city: Option<String>,
    postal: Option<String>,
    isp: Option<String>,
    asn: Option<u32>,
    lang: Option<String>,
    ua: Option<String>,
    referer: Option<String>,
}

fn probe_payload(path: &str, pixel_id: &str) -> (&'static str, Vec<u8>) {
    let ext = path
        .rsplit('/')
        .next()
        .and_then(|seg| seg.rsplit_once('.'))
        .map(|(_, ext)| ext.to_ascii_lowercase());

    match ext.as_deref() {
        Some("woff2") => ("font/woff2", Vec::new()),
        Some("css") => ("text/css; charset=utf-8", b"/* */".to_vec()),
        Some("svg") => (
            "image/svg+xml; charset=utf-8",
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#.to_vec(),
        ),
        _ => ("image/png", png::transparent_pixel(pixel_id)),
    }
}

fn quiet_204() -> Result<Response> {
    Ok(Response::empty()?.with_status(204))
}

/// Logs hit to console, optional KV, D1 (auto-creating pixel), and conditional Telegram.
/// Returns `Ok(false)` when the request should be ignored (e.g. Cloudflare ping IP).
fn track_request(req: &Request, env: &Env, worker_ctx: &Context, path: &str) -> Result<bool> {
    let headers = req.headers();
    let ip = headers.get("CF-Connecting-IP")?;
    if ip.as_deref() == Some(CF_PING_IP) {
        return Ok(false);
    }

    let cf = req.cf();
    let now_ms = js_sys::Date::now();
    let ts = (now_ms / 1000.0) as i64;
    let time_utc =
        String::from(js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(now_ms)).to_iso_string());
    let pixel_id = db::normalize_pixel_id(path);

    let log = LogEntry {
        time_utc,
        path: path.to_string(),
        referer: headers.get("Referer")?,
        ua: headers.get("User-Agent")?,
        ip,
        xrip: headers.get("X-Real-Ip")?,
        xff: headers.get("X-Forwarded-For")?,
        via: headers.get("Via")?,
        forwarded: headers.get("Forwarded")?,
        country: cf.and_then(|c| c.country()),
        region: cf.and_then(|c| c.region()),
        city: cf.and_then(|c| c.city()),
        postal: cf.and_then(|c| c.postal_code()),
        lang: headers.get("Accept-Language")?,
        isp: cf.and_then(|c| c.as_organization()),
        asn: cf.and_then(|c| c.asn()),
    };

    let log_json = serde_json::to_string(&log).unwrap_or_default();

    // 1. Built-in Workers Logs
    console_log!("{log_json}");

    // 2. Optional write to KV (if LOGS binding is configured)
    if let Ok(kv) = env.kv("LOGS") {
        let suffix = (js_sys::Math::random() * 1e9) as u32;
        let key = format!("{}_{:08x}", log.time_utc, suffix);
        let value = log_json.clone();
        worker_ctx.wait_until(async move {
            if let Ok(put) = kv.put(&key, value) {
                let _ = put.execute().await;
            }
        });
    }

    // 3. Persist pixel (auto-create) & event in D1, then conditionally push to Telegram
    let db_opt = env.d1("DB").ok();
    let tg_opt = telegram::TelegramClient::from_env(env);
    let tg_text = tg_opt.as_ref().map(|_| telegram::format_tg(&log));

    if db_opt.is_some() || tg_opt.is_some() {
        worker_ctx.wait_until(async move {
            let should_notify = if let Some(d1) = db_opt {
                match db::record_hit_and_should_notify(&d1, &pixel_id, ts, &log).await {
                    Ok(notify) => notify,
                    Err(e) => {
                        console_error!("D1 record error: {e}");
                        true
                    }
                }
            } else {
                true
            };

            if should_notify && let (Some(tg), Some(text)) = (tg_opt, tg_text) {
                tg.send(&text).await;
            }
        });
    }

    Ok(true)
}

fn handle_img_preflight(_req: Request, _ctx: RouteContext<Context>) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set("Access-Control-Allow-Methods", "GET, HEAD, OPTIONS")?;
    headers.set("Access-Control-Max-Age", "86400")?;
    Ok(Response::empty()?.with_status(204).with_headers(headers))
}

async fn handle_img(req: Request, ctx: RouteContext<Context>) -> Result<Response> {
    if ctx
        .param("id")
        .is_none_or(|id| id.trim_matches('/').is_empty())
    {
        return quiet_204();
    }
    let path = req.url()?.path().to_string();
    if !track_request(&req, &ctx.env, &ctx.data, &path)? {
        return quiet_204();
    }

    let pixel_id = db::normalize_pixel_id(&path);
    let (content_type, body) = probe_payload(&path, &pixel_id);
    let out_headers = Headers::new();
    out_headers.set("Expires", "Thu, 01 Jan 1970 00:00:00 GMT")?;
    out_headers.set("Content-Type", content_type)?;
    out_headers.set("Access-Control-Allow-Origin", "*")?;
    out_headers.set(
        "Cache-Control",
        "private, no-store, no-cache, must-revalidate, proxy-revalidate, max-age=0",
    )?;
    out_headers.set("Cross-Origin-Resource-Policy", "cross-origin")?;
    out_headers.set("Pragma", "no-cache")?;
    out_headers.set("X-Content-Type-Options", "nosniff")?;
    out_headers.set("X-Frame-Options", "deny")?;
    out_headers.set("X-Robots-Tag", "noindex, nofollow")?;

    Ok(Response::from_bytes(body)?.with_headers(out_headers))
}

async fn handle_go(req: Request, ctx: RouteContext<Context>) -> Result<Response> {
    if ctx
        .param("id")
        .is_none_or(|id| id.trim_matches('/').is_empty())
    {
        return quiet_204();
    }
    let url = req.url()?;
    let path = url.path().to_string();
    if !track_request(&req, &ctx.env, &ctx.data, &path)? {
        return quiet_204();
    }

    if let Some((_, target)) = url.query_pairs().find(|(k, _)| k == "to")
        && let Ok(target_url) = Url::parse(&target)
        && matches!(target_url.scheme(), "http" | "https")
    {
        return Response::redirect(target_url);
    }

    quiet_204()
}

fn handle_card(_req: Request, _ctx: RouteContext<Context>) -> Result<Response> {
    let out_headers = Headers::new();
    out_headers.set("Content-Type", "text/html; charset=utf-8")?;
    out_headers.set(
        "Cache-Control",
        "no-store, no-cache, must-revalidate, max-age=0",
    )?;
    out_headers.set(
        "Accept-CH",
        "Sec-CH-UA-Platform, Sec-CH-UA-Platform-Version, Sec-CH-UA-Model, Sec-CH-UA-Arch",
    )?;
    out_headers.set(
        "Critical-CH",
        "Sec-CH-UA-Platform, Sec-CH-UA-Platform-Version, Sec-CH-UA-Model, Sec-CH-UA-Arch",
    )?;
    Ok(Response::from_html(consts::CARD_HTML)?.with_headers(out_headers))
}

#[event(fetch)]
pub async fn fetch(req: Request, env: Env, ctx: Context) -> Result<Response> {
    Router::with_data(ctx)
        // Admin panel & API (not tracked)
        .on_async("/admin", |req, ctx| admin::handle(req, ctx.env))
        .on_async("/admin/", |req, ctx| admin::handle(req, ctx.env))
        .on_async("/admin/*path", |req, ctx| admin::handle(req, ctx.env))
        // Tracked endpoints: only /img/* and /go/* (per-RCPT /imgs/* will be added later)
        .options("/img/*id", handle_img_preflight)
        .get_async("/img/*id", handle_img)
        .head_async("/img/*id", handle_img)
        .get_async("/go/*id", handle_go)
        .head_async("/go/*id", handle_go)
        // Non-tracked HTML card
        .get("/card/*label", handle_card)
        // Quiet 204 for all other routes (bots, favicon, root, etc.)
        .or_else_any_method("/", |_, _| quiet_204())
        .or_else_any_method("/*rest", |_, _| quiet_204())
        .run(req, env)
        .await
}
