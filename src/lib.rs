mod admin;
mod consts;
mod db;
mod telegram;

use serde::Serialize;
use worker::*;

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

#[event(fetch)]
pub async fn fetch(req: Request, env: Env, ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let path = url.path().to_string();

    // Admin panel & API under /admin prefix (does not create pixels or fire TG notifications)
    if path == "/admin" || path.starts_with("/admin/") {
        return admin::handle(req, env).await;
    }

    let headers = req.headers();
    let ip = headers.get("CF-Connecting-IP")?;

    // Ignore root path, favicon, robots and Cloudflare ping
    if matches!(path.as_str(), "/" | "/favicon.ico" | "/robots.txt")
        || ip.as_deref() == Some("2a06:98c0:3600::103")
    {
        return Ok(Response::empty()?.with_status(204));
    }

    let cf = req.cf();
    let now_ms = js_sys::Date::now();
    let ts = (now_ms / 1000.0) as i64;
    let time_utc =
        String::from(js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(now_ms)).to_iso_string());
    let pixel_id = db::normalize_pixel_id(&path);

    let log = LogEntry {
        time_utc,
        path: path.clone(),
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

    // 1. Встроенные Workers Logs
    console_log!("{log_json}");

    // 2. Опциональная запись в KV (если подключен binding LOGS)
    if let Ok(kv) = env.kv("LOGS") {
        let suffix = (js_sys::Math::random() * 1e9) as u32;
        let key = format!("{}_{:08x}", log.time_utc, suffix);
        let value = log_json.clone();
        ctx.wait_until(async move {
            if let Ok(put) = kv.put(&key, value) {
                let _ = put.execute().await;
            }
        });
    }

    // 3. Persist pixel (auto-create) & event in D1, then conditionally push to Telegram
    let db_opt = env.d1("DB").ok();
    let tg_opt = telegram::TelegramClient::from_env(&env);
    let tg_text = tg_opt.as_ref().map(|_| telegram::format_tg(&log));

    if db_opt.is_some() || tg_opt.is_some() {
        ctx.wait_until(async move {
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

    // Режим редиректа: /go/<метка>?to=https://...
    if path.starts_with("/go/")
        && let Some((_, target)) = url.query_pairs().find(|(k, _)| k == "to")
        && let Ok(target_url) = Url::parse(&target)
        && matches!(target_url.scheme(), "http" | "https")
    {
        return Response::redirect(target_url);
    }

    // Режим HTML-открытки: /card/<метка>
    if path.starts_with("/card/") {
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
        return Ok(Response::from_html(consts::CARD_HTML)?.with_headers(out_headers));
    }

    // Режим пикселя (по умолчанию)
    let out_headers = Headers::new();
    out_headers.set("Expires", "Thu, 01 Jan 1970 00:00:00 GMT")?;
    out_headers.set("Content-Type", "image/png")?;
    out_headers.set(
        "Cache-Control",
        "private, no-store, no-cache, must-revalidate, proxy-revalidate, max-age=0",
    )?;
    out_headers.set("Cross-Origin-Resource-Policy", "cross-origin")?;
    out_headers.set("Pragma", "no-cache")?;
    out_headers.set("X-Content-Type-Options", "nosniff")?;
    out_headers.set("X-Frame-Options", "deny")?;
    out_headers.set("X-Robots-Tag", "noindex, nofollow")?;

    Ok(Response::from_bytes(consts::PIXEL.to_vec())?.with_headers(out_headers))
}
