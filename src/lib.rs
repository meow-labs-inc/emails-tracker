use serde::Serialize;
use wasm_bindgen::JsValue;
use worker::*;

// 1x1 transparent PNG
const PIXEL: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x04, 0x00, 0x00, 0x00, 0xB5, 0x1C, 0x0C,
    0x02, 0x00, 0x00, 0x00, 0x0B, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x64, 0x60, 0x00, 0x00,
    0x00, 0x06, 0x00, 0x02, 0x30, 0x81, 0xD0, 0x2F, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44,
    0xAE, 0x42, 0x60, 0x82,
];

const CARD_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <title>Merry Christmas!</title>
  <style>
    body { margin:0; min-height:100vh; display:grid; place-items:center;
           background:linear-gradient(135deg,#132a13,#1b4332,#2d6a4f);
           color:#fff; font-family:system-ui,sans-serif; text-align:center; }
    .card { padding:48px 36px; border-radius:20px; background:rgba(255,255,255,0.1);
            box-shadow:0 12px 40px rgba(0,0,0,0.35); max-width:420px; margin:16px; }
    h1 { font-size:2.2rem; margin:0 0 12px; }
    p { font-size:1.1rem; opacity:0.9; margin:0; }
  </style>
</head>
<body>
  <div class="card">
    <div style="font-size:3rem;margin-bottom:12px;">🎄✨</div>
    <h1>Merry Christmas!</h1>
    <p>Wishing you warmth, joy, and a happy holiday season.</p>
  </div>
</body>
</html>"#;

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

fn format_telegram(log: &LogEntry) -> String {
    let mut lines = vec![
        format!("📩 {}", log.path),
        format!("🕒 {}", log.time_utc),
        format!("🌐 IP: {}", log.ip.as_deref().unwrap_or("?")),
    ];

    if let Some(xrip) = &log.xrip {
        lines.push(format!("🔗 X-Real-Ip: {xrip}"));
    }
    if let Some(xff) = &log.xff {
        lines.push(format!("🔗 XFF: {xff}"));
    }
    if let Some(via) = &log.via {
        lines.push(format!("🔀 Via: {via}"));
    }
    if let Some(fwd) = &log.forwarded {
        lines.push(format!("↪️ Forwarded: {fwd}"));
    }

    lines.push(format!(
        "📍 {}, {}, {} ({})",
        log.country.as_deref().unwrap_or("?"),
        log.region.as_deref().unwrap_or("?"),
        log.city.as_deref().unwrap_or("?"),
        log.postal.as_deref().unwrap_or(""),
    ));

    if let Some(lang) = &log.lang {
        lines.push(format!("🗣️ Lang: {lang}"));
    }

    let asn = log
        .asn
        .map(|a| a.to_string())
        .unwrap_or_else(|| "?".to_string());
    lines.push(format!(
        "🏢 ISP: {} (AS{asn})",
        log.isp.as_deref().unwrap_or("?"),
    ));
    lines.push(format!("💻 UA: {}", log.ua.as_deref().unwrap_or("?")));

    if let Some(referer) = &log.referer {
        lines.push(format!("↪️ Referer: {referer}"));
    }

    lines.join("\n")
}

#[event(fetch)]
pub async fn fetch(req: Request, env: Env, ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let path = url.path().to_string();
    let headers = req.headers();
    let ip = headers.get("CF-Connecting-IP")?;

    // Ignore root path, favicon, robots and Cloudflare ping
    if matches!(path.as_str(), "/" | "/favicon.ico" | "/robots.txt")
        || ip.as_deref() == Some("2a06:98c0:3600::103")
    {
        return Ok(Response::empty()?.with_status(204));
    }

    let cf = req.cf();
    let time_utc = String::from(js_sys::Date::new_0().to_iso_string());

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

    // 3. Push to Telegram
    if let (Ok(token), Ok(chat_id)) = (env.secret("TG_TOKEN"), env.secret("TG_CHAT_ID")) {
        let tg_url = format!(
            "https://api.telegram.org/bot{}/sendMessage",
            token.to_string()
        );
        let payload = serde_json::json!({
            "chat_id": chat_id.to_string(),
            "text": format_telegram(&log),
        })
        .to_string();

        ctx.wait_until(async move {
            let tg_headers = Headers::new();
            let _ = tg_headers.set("Content-Type", "application/json");

            let mut init = RequestInit::new();
            init.with_method(Method::Post)
                .with_headers(tg_headers)
                .with_body(Some(JsValue::from_str(&payload)));

            if let Ok(tg_req) = Request::new_with_init(&tg_url, &init) {
                let _ = Fetch::Request(tg_req).send().await;
            }
        });
    }

    // Режим редиректа: /go/<метка>?to=https://...
    if path.starts_with("/go/") {
        if let Some((_, target)) = url.query_pairs().find(|(k, _)| k == "to") {
            if let Ok(target_url) = Url::parse(&target) {
                if matches!(target_url.scheme(), "http" | "https") {
                    return Response::redirect(target_url);
                }
            }
        }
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
        return Ok(Response::from_html(CARD_HTML)?.with_headers(out_headers));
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

    Ok(Response::from_bytes(PIXEL.to_vec())?.with_headers(out_headers))
}

/*

// 1x1 прозрачный PNG
const PIXEL = Uint8Array.from(
  atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII="),
  (c) => c.charCodeAt(0)
);

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    const cf = request.cf || {};
    const ip = request.headers.get("CF-Connecting-IP");

    // Игнорируем favicon, robots, пустой корень и внутренние проверки Cloudflare
    if (
      url.pathname === "/" ||
      url.pathname === "/favicon.ico" ||
      url.pathname === "/robots.txt" ||
      ip === "2a06:98c0:3600::103"
    ) {
      return new Response(null, { status: 204 });
    }

    const log = {
      time_utc: new Date().toISOString(),
      path: url.pathname,
      ip,
      xff: request.headers.get("X-Forwarded-For"),
      via: request.headers.get("Via"),
      forwarded: request.headers.get("Forwarded"),
      country: cf.country,
      region: cf.region,
      city: cf.city,
      postal: cf.postalCode,
      isp: cf.asOrganization,
      asn: cf.asn,
      ua: request.headers.get("User-Agent"),
      lang: request.headers.get("Accept-Language"),
      referer: request.headers.get("Referer"),
    };

    // 1. Попадает во встроенные Workers Logs (хранятся 7 дней)
    console.log(JSON.stringify(log));

    // 2. Опционально: запись навсегда в KV (если подключишь KV binding с именем LOGS)
    if (env.LOGS) {
      const key = `${log.time_utc}_${crypto.randomUUID().slice(0, 8)}`;
      ctx.waitUntil(env.LOGS.put(key, JSON.stringify(log)));
    }

    // 3. Опционально: пуш в Telegram (если добавишь Secrets: TG_TOKEN и TG_CHAT_ID)
    if (env.TG_TOKEN && env.TG_CHAT_ID) {
      const text =
        `📩 ${log.path}\n` +
        `🕒 ${log.time_utc}\n` +
        `🌐 IP: ${log.ip}\n` +
        (log.xff ? `🔗 XFF: ${log.xff}\n` : "") +
        (log.via ? `🔀 Via: ${log.via}\n` : "") +
        (log.forwarded ? `↪️ Fwd: ${log.forwarded}\n` : "") +
        (log.referer ? `🔗 Referer: ${log.referer}\n` : "") +
        `📍 ${log.city || "?"}, ${log.region || "?"}, ${log.country || "?"} (${log.postal || ""})\n` +
        (log.lang ? `🗣️ Lang: ${log.lang}\n` : "") +
        `🏢 ISP: ${log.isp || "?"} (AS${log.asn || "?"})\n` +
        `💻 UA: ${log.ua || "?"}`;

      ctx.waitUntil(
        fetch(`https://api.telegram.org/bot${env.TG_TOKEN}/sendMessage`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ chat_id: env.TG_CHAT_ID, text }),
        })
      );
    }

    // Режим редиректа: /go/tag?to=https://...
    if (url.pathname.startsWith("/go/")) {
      const target = url.searchParams.get("to");
      if (target && /^https?:\/\//i.test(target)) {
        return Response.redirect(target, 302);
      }
    }

    // Режим пикселя (по умолчанию)
    return new Response(PIXEL, {
      headers: {
        "Content-Type": "image/png",
        "Cache-Control": "no-store, no-cache, must-revalidate, max-age=0",
        "Pragma": "no-cache",
      },
    });
  },
};

*/
