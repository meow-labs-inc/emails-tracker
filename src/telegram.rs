use crate::LogEntry;
use wasm_bindgen::JsValue;
use worker::*;

pub(crate) struct TelegramClient {
    token: String,
    chat_id: String,
}

impl TelegramClient {
    pub(crate) fn from_env(env: &Env) -> Option<Self> {
        let token = env.secret("TG_TOKEN").ok()?.to_string();
        let chat_id = env
            .secret("TG_CHAT_ID")
            .or_else(|_| env.var("TG_CHAT_ID"))
            .ok()?
            .to_string();
        Some(Self { token, chat_id })
    }

    pub(crate) async fn send(&self, text: &str) {
        let tg_url = format!("https://api.telegram.org/bot{}/sendMessage", self.token);
        let payload = serde_json::json!({
            "chat_id": self.chat_id.to_string(),
            "text": text,
        })
        .to_string();

        let tg_headers = Headers::new();
        let _ = tg_headers.set("Content-Type", "application/json");

        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(tg_headers)
            .with_body(Some(JsValue::from_str(&payload)));

        if let Ok(tg_req) = Request::new_with_init(&tg_url, &init) {
            let _ = Fetch::Request(tg_req).send().await;
        }
    }
}

pub(crate) fn format_tg(log: &LogEntry) -> String {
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
