use crate::db;
use serde::{Deserialize, Serialize};
use worker::*;

#[derive(Deserialize)]
struct UpdateSettingsReq {
    tg_enabled: bool,
}

#[derive(Deserialize)]
struct UpdatePixelReq {
    #[serde(default, deserialize_with = "deserialize_double_option")]
    label: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    recipient: Option<Option<String>>,
    notify_tg: Option<bool>,
}

fn deserialize_double_option<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

fn default_window_secs() -> i64 {
    120
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct MatchMailsuiteReq {
    pixel_id: String,
    #[serde(default = "default_window_secs")]
    window_secs: i64,
    #[serde(default)]
    commit: bool,
    #[serde(default = "default_true")]
    save_unmatched: bool,
    #[serde(default)]
    update_pixel_meta: bool,
    subject: Option<String>,
    sent_to: Option<String>,
    events: Vec<db::IncomingMailsuiteEvent>,
}

struct AdminState {
    auth_configured: bool,
}

fn json_ok<T: Serialize>(data: &T, status: u16) -> Result<Response> {
    let mut resp = Response::from_json(data)?.with_status(status);
    resp.headers_mut().set("Cache-Control", "no-store")?;
    resp.headers_mut()
        .set("X-Robots-Tag", "noindex, nofollow")?;
    Ok(resp)
}

fn json_err(message: &str, status: u16) -> Result<Response> {
    json_ok(&serde_json::json!({ "error": message }), status)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn decode_base64(input: &str) -> Option<String> {
    let bytes: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let val = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.as_chunks::<4>().0 {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    String::from_utf8(out).ok()
}

fn get_admin_token(env: &Env) -> Option<String> {
    let token = env
        .secret("ADMIN_TOKEN")
        .or_else(|_| env.var("ADMIN_TOKEN"))
        .ok()?
        .to_string();
    let trimmed = token.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn check_auth(req: &Request, expected_token: &str) -> bool {
    let Ok(Some(header)) = req.headers().get("Authorization") else {
        return false;
    };
    if let Some(bearer) = header.strip_prefix("Bearer ") {
        return constant_time_eq(bearer.trim().as_bytes(), expected_token.as_bytes());
    }
    if let Some(b64) = header.strip_prefix("Basic ")
        && let Some(decoded) = decode_base64(b64.trim())
    {
        if let Some((_user, pass)) = decoded.split_once(':') {
            return constant_time_eq(pass.as_bytes(), expected_token.as_bytes());
        }
        return constant_time_eq(decoded.as_bytes(), expected_token.as_bytes());
    }
    false
}

fn query_param(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

fn require_db(env: &Env) -> std::result::Result<D1Database, Response> {
    env.d1("DB").map_err(|_| {
        json_err("D1 binding 'DB' is not configured", 500)
            .unwrap_or_else(|_| Response::error("D1 error", 500).unwrap())
    })
}

async fn get_settings(_req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let tg_enabled = db::get_tg_enabled(&d1).await?;
    json_ok(
        &serde_json::json!({
            "tg_enabled": tg_enabled,
            "auth_configured": ctx.data.auth_configured,
        }),
        200,
    )
}

async fn put_settings(mut req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let body: UpdateSettingsReq = match req.json().await {
        Ok(b) => b,
        Err(_) => return json_err("Invalid JSON body", 400),
    };
    db::set_tg_enabled(&d1, body.tg_enabled).await?;
    json_ok(&serde_json::json!({ "tg_enabled": body.tg_enabled }), 200)
}

async fn list_pixels(_req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let pixels = db::list_pixels(&d1).await?;
    json_ok(&serde_json::json!({ "pixels": pixels }), 200)
}

async fn patch_pixel(mut req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let url = req.url()?;
    let Some(raw_id) = query_param(&url, "id") else {
        return json_err("Missing 'id' query parameter", 400);
    };
    let pixel_id = db::normalize_pixel_id(&raw_id);
    if pixel_id.is_empty() {
        return json_err("Pixel ID cannot be empty", 400);
    }
    let body: UpdatePixelReq = match req.json().await {
        Ok(b) => b,
        Err(_) => return json_err("Invalid JSON body", 400),
    };
    match db::update_pixel(&d1, &pixel_id, body.label, body.recipient, body.notify_tg).await? {
        Some(updated) => json_ok(&serde_json::json!({ "pixel": updated }), 200),
        None => json_err("Pixel not found", 404),
    }
}

async fn list_events(req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let url = req.url()?;
    let Some(raw_id) = query_param(&url, "pixel_id") else {
        return json_err("Missing 'pixel_id' query parameter", 400);
    };
    let pixel_id = db::normalize_pixel_id(&raw_id);
    let limit = query_param(&url, "limit")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(200)
        .clamp(1, 1000);
    let offset = query_param(&url, "offset")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);

    let pixel = db::get_pixel(&d1, &pixel_id).await?;
    let (events, total) = db::list_events_for_pixel(&d1, &pixel_id, limit, offset).await?;
    json_ok(
        &serde_json::json!({
            "pixel_id": pixel_id,
            "pixel": pixel,
            "events": events,
            "total": total,
            "limit": limit,
            "offset": offset,
        }),
        200,
    )
}

async fn match_mailsuite(mut req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let body: MatchMailsuiteReq = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_err(&format!("Invalid JSON body: {e}"), 400),
    };
    let pixel_id = db::normalize_pixel_id(&body.pixel_id);
    if pixel_id.is_empty() {
        return json_err("Pixel ID is required", 400);
    }
    if body.events.is_empty() {
        return json_err("No Mailsuite events provided", 400);
    }
    if body.events.len() > 2000 {
        return json_err("Too many events in a single batch (max 2000)", 400);
    }

    let res = db::match_mailsuite_events(
        &d1,
        &pixel_id,
        &body.events,
        body.window_secs,
        body.commit,
        body.save_unmatched,
        body.update_pixel_meta,
        body.subject.as_deref(),
        body.sent_to.as_deref(),
    )
    .await?;
    json_ok(&res, 200)
}

async fn list_mailsuite(req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let url = req.url()?;
    let pixel_id = query_param(&url, "pixel_id")
        .map(|v| db::normalize_pixel_id(&v))
        .filter(|v| !v.is_empty());
    let limit = query_param(&url, "limit")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(200)
        .clamp(1, 1000);
    let events = db::list_mailsuite_events(&d1, pixel_id.as_deref(), limit).await?;
    json_ok(&serde_json::json!({ "events": events }), 200)
}

async fn delete_mailsuite(req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let url = req.url()?;
    if let Some(id_str) = query_param(&url, "id") {
        let Ok(id) = id_str.parse::<i64>() else {
            return json_err("Invalid 'id' parameter", 400);
        };
        db::delete_mailsuite_event(&d1, id).await?;
        return json_ok(&serde_json::json!({ "deleted_id": id }), 200);
    }
    if let Some(raw_pid) = query_param(&url, "pixel_id") {
        let pixel_id = db::normalize_pixel_id(&raw_pid);
        if pixel_id.is_empty() {
            return json_err("Pixel ID cannot be empty", 400);
        }
        db::clear_mailsuite_for_pixel(&d1, &pixel_id).await?;
        return json_ok(&serde_json::json!({ "cleared_pixel_id": pixel_id }), 200);
    }
    json_err("Specify 'id' or 'pixel_id' query parameter", 400)
}

async fn get_behaviors(req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let url = req.url()?;
    let all = db::list_behaviors(&d1).await?;
    if let Some(email) = query_param(&url, "email")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        let behavior = all.get(&email);
        return json_ok(
            &serde_json::json!({
                "email": email,
                "behavior": behavior,
            }),
            200,
        );
    }
    json_ok(&serde_json::json!({ "behaviors": all }), 200)
}

async fn rebuild_behaviors(_req: Request, ctx: RouteContext<AdminState>) -> Result<Response> {
    let d1 = match require_db(&ctx.env) {
        Ok(db) => db,
        Err(resp) => return Ok(resp),
    };
    let behaviors = db::rebuild_behaviors(&d1).await?;
    json_ok(
        &serde_json::json!({
            "rebuilt_count": behaviors.len(),
            "behaviors": behaviors,
        }),
        200,
    )
}

pub(crate) async fn handle(req: Request, env: Env) -> Result<Response> {
    let admin_token = get_admin_token(&env);
    if let Some(ref token) = admin_token
        && !check_auth(&req, token)
    {
        let headers = Headers::new();
        headers.set("WWW-Authenticate", r#"Basic realm="Emails Tracker Admin""#)?;
        headers.set("Cache-Control", "no-store")?;
        headers.set("X-Robots-Tag", "noindex, nofollow")?;
        return Ok(Response::error("Unauthorized", 401)?.with_headers(headers));
    }

    let path = req.url()?.path().to_string();

    // Serve PureScript admin SPA & static assets from Cloudflare Workers Static Assets
    if !path.starts_with("/admin/api/") {
        if !matches!(req.method(), Method::Get | Method::Head) {
            return json_err("Method not allowed", 405);
        }
        let Ok(assets) = env.assets("ASSETS") else {
            return json_err("Static assets binding 'ASSETS' is not configured", 500);
        };
        return assets.fetch_request(req).await;
    }

    let state = AdminState {
        auth_configured: admin_token.is_some(),
    };

    Router::with_data(state)
        .get_async("/admin/api/settings", get_settings)
        .put_async("/admin/api/settings", put_settings)
        .get_async("/admin/api/pixels", list_pixels)
        .patch_async("/admin/api/pixel", patch_pixel)
        .get_async("/admin/api/events", list_events)
        .post_async("/admin/api/mailsuite/match", match_mailsuite)
        .get_async("/admin/api/mailsuite", list_mailsuite)
        .delete_async("/admin/api/mailsuite", delete_mailsuite)
        .get_async("/admin/api/behaviors", get_behaviors)
        .post_async("/admin/api/behaviors/rebuild", rebuild_behaviors)
        .or_else_any_method("/admin/api/*rest", |_, _| json_err("Not found", 404))
        .run(req, env)
        .await
}
