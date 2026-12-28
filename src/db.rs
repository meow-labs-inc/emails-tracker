use crate::LogEntry;
use crate::behavior::{self, ClientBehavior, MatchedSample, RecipientBehavior};
use crate::proxy::{self, ProviderTag};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use wasm_bindgen::JsValue;
use worker::{D1Database, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PixelSummary {
    pub id: String,
    pub label: Option<String>,
    pub recipient: Option<String>,
    pub notify_tg: i64,
    pub created_at: String,
    pub event_count: i64,
    pub matched_count: i64,
    pub last_event_ts: Option<i64>,
    pub last_event_utc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PixelRow {
    pub id: String,
    pub label: Option<String>,
    pub recipient: Option<String>,
    pub notify_tg: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct EventRow {
    pub id: i64,
    pub pixel_id: String,
    pub ts: i64,
    pub time_utc: String,
    pub path: Option<String>,
    pub ip: Option<String>,
    pub xff: Option<String>,
    pub xrip: Option<String>,
    pub via: Option<String>,
    pub forwarded: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    pub postal: Option<String>,
    pub isp: Option<String>,
    pub asn: Option<i64>,
    pub lang: Option<String>,
    pub ua: Option<String>,
    pub referer: Option<String>,
    #[serde(default)]
    pub tags: Vec<ProviderTag>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct EventWithMatch {
    pub id: i64,
    pub pixel_id: String,
    pub ts: i64,
    pub time_utc: String,
    pub path: Option<String>,
    pub ip: Option<String>,
    pub xff: Option<String>,
    pub xrip: Option<String>,
    pub via: Option<String>,
    pub forwarded: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    pub postal: Option<String>,
    pub isp: Option<String>,
    pub asn: Option<i64>,
    pub lang: Option<String>,
    pub ua: Option<String>,
    pub referer: Option<String>,
    #[serde(default)]
    pub tags: Vec<ProviderTag>,
    pub ms_id: Option<i64>,
    pub ms_ts: Option<i64>,
    pub ms_time_utc: Option<String>,
    pub ms_recipient: Option<String>,
    pub ms_recipient_email: Option<String>,
    pub ms_subject: Option<String>,
    pub ms_event_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct MailsuiteEventRow {
    pub id: i64,
    pub ts: i64,
    pub time_utc: String,
    pub recipient: Option<String>,
    pub recipient_email: Option<String>,
    pub subject: Option<String>,
    pub event_type: Option<String>,
    pub matched_event_id: Option<i64>,
    pub pixel_id: Option<String>,
    pub event_time_utc: Option<String>,
    pub event_ip: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct IncomingMailsuiteEvent {
    pub ts: i64,
    pub time_utc: String,
    pub recipient: Option<String>,
    pub subject: Option<String>,
    pub event_type: Option<String>,
    #[serde(default)]
    pub has_seconds: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct MatchedItem {
    pub incoming: IncomingMailsuiteEvent,
    pub status: String, // "matched" | "already_matched" | "unmatched" | "duplicate_unmatched"
    pub matched_event: Option<EventRow>,
    pub delta_secs: Option<i64>,
    pub saved_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct MatchResponse {
    pub pixel_id: String,
    pub pixel_exists: bool,
    pub window_secs: i64,
    pub committed: bool,
    pub total_incoming: usize,
    pub total_pixel_events: usize,
    pub matched_count: usize,
    pub already_matched_count: usize,
    pub unmatched_count: usize,
    pub inserted_count: usize,
    pub items: Vec<MatchedItem>,
}

#[derive(Deserialize)]
struct ValueRow {
    value: String,
}

#[derive(Deserialize)]
struct NotifyRow {
    notify_tg: i64,
}

#[derive(Deserialize)]
struct CountRow {
    cnt: i64,
}

#[derive(Deserialize)]
struct ExistingMsRow {
    id: i64,
    ts: i64,
    recipient: Option<String>,
    event_type: Option<String>,
    matched_event_id: Option<i64>,
}

#[derive(Deserialize)]
struct BehaviorDbRow {
    email: String,
    total_events: i64,
    clients_json: String,
    updated_at: String,
}

#[derive(Deserialize)]
struct BehaviorSampleRow {
    ms_id: i64,
    ms_recipient: Option<String>,
    ms_recipient_email: Option<String>,
    pixel_recipient: Option<String>,
    event_ts: i64,
    event_time_utc: String,
    ip: Option<String>,
    xrip: Option<String>,
    asn: Option<i64>,
    isp: Option<String>,
    ua: Option<String>,
    referer: Option<String>,
}

#[derive(Deserialize)]
struct MsRecipientLookupRow {
    ms_recipient: Option<String>,
    ms_recipient_email: Option<String>,
    pixel_recipient: Option<String>,
}

fn opt_str(v: Option<&str>) -> JsValue {
    v.map(JsValue::from_str).unwrap_or(JsValue::NULL)
}

fn opt_i64(v: Option<i64>) -> JsValue {
    v.map(|n| JsValue::from_f64(n as f64))
        .unwrap_or(JsValue::NULL)
}

pub(crate) fn normalize_pixel_id(raw: &str) -> String {
    raw.trim().trim_start_matches('/').to_string()
}

pub(crate) async fn record_hit_and_should_notify(
    db: &D1Database,
    pixel_id: &str,
    ts: i64,
    log: &LogEntry,
) -> Result<bool> {
    // 1. Auto-create pixel on first hit (no manual creation required)
    db.prepare("INSERT OR IGNORE INTO pixels (id, notify_tg, created_at) VALUES (?1, 1, ?2)")
        .bind(&[
            JsValue::from_str(pixel_id),
            JsValue::from_str(&log.time_utc),
        ])?
        .run()
        .await?;

    // 2. Insert event
    db.prepare(
        "INSERT INTO events (\
           pixel_id, ts, time_utc, path, ip, xff, xrip, via, forwarded, \
           country, region, city, postal, isp, asn, lang, ua, referer\
         ) VALUES (\
           ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, \
           ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18\
         )",
    )
    .bind(&[
        JsValue::from_str(pixel_id),
        JsValue::from_f64(ts as f64),
        JsValue::from_str(&log.time_utc),
        JsValue::from_str(&log.path),
        opt_str(log.ip.as_deref()),
        opt_str(log.xff.as_deref()),
        opt_str(log.xrip.as_deref()),
        opt_str(log.via.as_deref()),
        opt_str(log.forwarded.as_deref()),
        opt_str(log.country.as_deref()),
        opt_str(log.region.as_deref()),
        opt_str(log.city.as_deref()),
        opt_str(log.postal.as_deref()),
        opt_str(log.isp.as_deref()),
        opt_i64(log.asn.map(i64::from)),
        opt_str(log.lang.as_deref()),
        opt_str(log.ua.as_deref()),
        opt_str(log.referer.as_deref()),
    ])?
    .run()
    .await?;

    // 3. Check global + per-pixel Telegram notification toggles
    let global_enabled = get_tg_enabled(db).await.unwrap_or(true);
    if !global_enabled {
        return Ok(false);
    }

    let pixel_notify = db
        .prepare("SELECT notify_tg FROM pixels WHERE id = ?1")
        .bind(&[JsValue::from_str(pixel_id)])?
        .first::<NotifyRow>(None)
        .await?
        .map(|r| r.notify_tg != 0)
        .unwrap_or(true);

    Ok(pixel_notify)
}

pub(crate) async fn get_tg_enabled(db: &D1Database) -> Result<bool> {
    let row = db
        .prepare("SELECT value FROM settings WHERE key = 'tg_enabled'")
        .first::<ValueRow>(None)
        .await?;
    Ok(row
        .map(|r| r.value == "1" || r.value.eq_ignore_ascii_case("true"))
        .unwrap_or(true))
}

pub(crate) async fn set_tg_enabled(db: &D1Database, enabled: bool) -> Result<()> {
    let val = if enabled { "1" } else { "0" };
    db.prepare(
        "INSERT INTO settings (key, value) VALUES ('tg_enabled', ?1) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(&[JsValue::from_str(val)])?
    .run()
    .await?;
    Ok(())
}

pub(crate) async fn list_pixels(db: &D1Database) -> Result<Vec<PixelSummary>> {
    let stmt = db.prepare(
        "SELECT \
           p.id, \
           p.label, \
           p.recipient, \
           p.notify_tg, \
           p.created_at, \
           COUNT(DISTINCT e.id) AS event_count, \
           COUNT(DISTINCT m.id) AS matched_count, \
           MAX(e.ts) AS last_event_ts, \
           MAX(e.time_utc) AS last_event_utc \
         FROM pixels p \
         LEFT JOIN events e ON e.pixel_id = p.id \
         LEFT JOIN mailsuite_events m ON m.matched_event_id = e.id \
         GROUP BY p.id \
         ORDER BY COALESCE(MAX(e.ts), 0) DESC, p.created_at DESC",
    );
    stmt.all().await?.results::<PixelSummary>()
}

pub(crate) async fn get_pixel(db: &D1Database, pixel_id: &str) -> Result<Option<PixelRow>> {
    db.prepare("SELECT id, label, recipient, notify_tg, created_at FROM pixels WHERE id = ?1")
        .bind(&[JsValue::from_str(pixel_id)])?
        .first::<PixelRow>(None)
        .await
}

pub(crate) async fn update_pixel(
    db: &D1Database,
    pixel_id: &str,
    label: Option<Option<String>>,
    recipient: Option<Option<String>>,
    notify_tg: Option<bool>,
) -> Result<Option<PixelRow>> {
    let Some(mut existing) = get_pixel(db, pixel_id).await? else {
        return Ok(None);
    };

    if let Some(new_label) = label {
        existing.label = new_label.and_then(|s| {
            let trimmed = s.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        });
    }
    if let Some(new_recipient) = recipient {
        existing.recipient = new_recipient.and_then(|s| {
            let trimmed = s.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        });
    }
    if let Some(flag) = notify_tg {
        existing.notify_tg = if flag { 1 } else { 0 };
    }

    db.prepare("UPDATE pixels SET label = ?1, recipient = ?2, notify_tg = ?3 WHERE id = ?4")
        .bind(&[
            opt_str(existing.label.as_deref()),
            opt_str(existing.recipient.as_deref()),
            JsValue::from_f64(existing.notify_tg as f64),
            JsValue::from_str(pixel_id),
        ])?
        .run()
        .await?;

    Ok(Some(existing))
}

pub(crate) async fn list_events_for_pixel(
    db: &D1Database,
    pixel_id: &str,
    limit: u32,
    offset: u32,
) -> Result<(Vec<EventWithMatch>, i64)> {
    let total = db
        .prepare("SELECT COUNT(*) AS cnt FROM events WHERE pixel_id = ?1")
        .bind(&[JsValue::from_str(pixel_id)])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    let mut events = db
        .prepare(
            "SELECT \
               e.id, e.pixel_id, e.ts, e.time_utc, e.path, e.ip, e.xff, e.xrip, e.via, e.forwarded, \
               e.country, e.region, e.city, e.postal, e.isp, e.asn, e.lang, e.ua, e.referer, \
               m.id AS ms_id, \
               m.ts AS ms_ts, \
               m.time_utc AS ms_time_utc, \
               m.recipient AS ms_recipient, \
               m.recipient_email AS ms_recipient_email, \
               m.subject AS ms_subject, \
               m.event_type AS ms_event_type \
             FROM events e \
             LEFT JOIN mailsuite_events m ON m.id = ( \
               SELECT m2.id FROM mailsuite_events m2 \
               WHERE m2.matched_event_id = e.id \
               ORDER BY m2.id DESC LIMIT 1 \
             ) \
             WHERE e.pixel_id = ?1 \
             ORDER BY e.ts DESC, e.id DESC \
             LIMIT ?2 OFFSET ?3",
        )
        .bind(&[
            JsValue::from_str(pixel_id),
            JsValue::from_f64(limit as f64),
            JsValue::from_f64(offset as f64),
        ])?
        .all()
        .await?
        .results::<EventWithMatch>()?;

    for ev in &mut events {
        ev.tags = proxy::classify(
            proxy::effective_ip(ev.ip.as_deref(), ev.xrip.as_deref()),
            ev.asn,
            ev.isp.as_deref(),
            ev.ua.as_deref(),
            ev.referer.as_deref(),
        );
    }

    Ok((events, total))
}

pub(crate) async fn list_mailsuite_events(
    db: &D1Database,
    pixel_id: Option<&str>,
    limit: u32,
) -> Result<Vec<MailsuiteEventRow>> {
    if let Some(pid) = pixel_id {
        db.prepare(
            "SELECT \
               m.id, m.ts, m.time_utc, m.recipient, m.recipient_email, m.subject, m.event_type, m.matched_event_id, \
               e.pixel_id, e.time_utc AS event_time_utc, e.ip AS event_ip \
             FROM mailsuite_events m \
             INNER JOIN events e ON e.id = m.matched_event_id \
             WHERE e.pixel_id = ?1 \
             ORDER BY m.ts DESC, m.id DESC \
             LIMIT ?2",
        )
        .bind(&[JsValue::from_str(pid), JsValue::from_f64(limit as f64)])?
        .all()
        .await?
        .results::<MailsuiteEventRow>()
    } else {
        db.prepare(
            "SELECT \
               m.id, m.ts, m.time_utc, m.recipient, m.recipient_email, m.subject, m.event_type, m.matched_event_id, \
               e.pixel_id, e.time_utc AS event_time_utc, e.ip AS event_ip \
             FROM mailsuite_events m \
             LEFT JOIN events e ON e.id = m.matched_event_id \
             ORDER BY m.ts DESC, m.id DESC \
             LIMIT ?1",
        )
        .bind(&[JsValue::from_f64(limit as f64)])?
        .all()
        .await?
        .results::<MailsuiteEventRow>()
    }
}

pub(crate) async fn delete_mailsuite_event(db: &D1Database, id: i64) -> Result<()> {
    let row = db
        .prepare(
            "SELECT \
               m.recipient AS ms_recipient, \
               m.recipient_email AS ms_recipient_email, \
               p.recipient AS pixel_recipient \
             FROM mailsuite_events m \
             LEFT JOIN events e ON e.id = m.matched_event_id \
             LEFT JOIN pixels p ON p.id = e.pixel_id \
             WHERE m.id = ?1",
        )
        .bind(&[JsValue::from_f64(id as f64)])?
        .first::<MsRecipientLookupRow>(None)
        .await?;

    db.prepare("DELETE FROM mailsuite_events WHERE id = ?1")
        .bind(&[JsValue::from_f64(id as f64)])?
        .run()
        .await?;

    if let Some(r) = row
        && let Some(email) = behavior::resolve_recipient_email(
            r.ms_recipient_email.as_deref(),
            r.ms_recipient.as_deref(),
            r.pixel_recipient.as_deref(),
        )
    {
        let mut affected = HashSet::new();
        affected.insert(email);
        rebuild_behaviors_for_emails(db, &affected).await?;
    }
    Ok(())
}

pub(crate) async fn clear_mailsuite_for_pixel(db: &D1Database, pixel_id: &str) -> Result<()> {
    let rows = db
        .prepare(
            "SELECT \
               m.recipient AS ms_recipient, \
               m.recipient_email AS ms_recipient_email, \
               p.recipient AS pixel_recipient \
             FROM mailsuite_events m \
             INNER JOIN events e ON e.id = m.matched_event_id \
             LEFT JOIN pixels p ON p.id = e.pixel_id \
             WHERE e.pixel_id = ?1",
        )
        .bind(&[JsValue::from_str(pixel_id)])?
        .all()
        .await?
        .results::<MsRecipientLookupRow>()?;

    let mut affected: HashSet<String> = HashSet::new();
    for r in rows {
        if let Some(email) = behavior::resolve_recipient_email(
            r.ms_recipient_email.as_deref(),
            r.ms_recipient.as_deref(),
            r.pixel_recipient.as_deref(),
        ) {
            affected.insert(email);
        }
    }

    db.prepare(
        "DELETE FROM mailsuite_events \
         WHERE matched_event_id IN (SELECT id FROM events WHERE pixel_id = ?1)",
    )
    .bind(&[JsValue::from_str(pixel_id)])?
    .run()
    .await?;

    rebuild_behaviors_for_emails(db, &affected).await?;
    Ok(())
}

pub(crate) async fn list_behaviors(
    db: &D1Database,
) -> Result<BTreeMap<String, RecipientBehavior>> {
    let rows = db
        .prepare(
            "SELECT email, total_events, clients_json, updated_at \
             FROM recipient_behaviors \
             ORDER BY email ASC",
        )
        .all()
        .await?
        .results::<BehaviorDbRow>()?;

    let mut out = BTreeMap::new();
    for row in rows {
        let clients: BTreeMap<String, ClientBehavior> =
            serde_json::from_str(&row.clients_json).unwrap_or_default();
        out.insert(
            row.email.clone(),
            RecipientBehavior {
                email: row.email,
                total_events: row.total_events.max(0) as u64,
                clients,
                updated_at: row.updated_at,
            },
        );
    }
    Ok(out)
}

/// Idempotently recomputes `recipient_behaviors` ONLY for the specified exact email addresses
/// using the `idx_ms_recipient_email` index (avoids full-table scans as the DB grows).
pub(crate) async fn rebuild_behaviors_for_emails(
    db: &D1Database,
    emails: &HashSet<String>,
) -> Result<()> {
    if emails.is_empty() {
        return Ok(());
    }

    let now_utc = String::from(js_sys::Date::new_0().to_iso_string());
    let email_vec: Vec<&String> = emails.iter().collect();

    // Process in chunks to stay well under SQLite bind parameter limits
    for chunk in email_vec.chunks(50) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{i}")).collect();
        let sql = format!(
            "SELECT \
               m.id AS ms_id, \
               m.recipient AS ms_recipient, \
               m.recipient_email AS ms_recipient_email, \
               p.recipient AS pixel_recipient, \
               e.ts AS event_ts, \
               e.time_utc AS event_time_utc, \
               e.ip, e.xrip, e.asn, e.isp, e.ua, e.referer \
             FROM mailsuite_events m \
             INNER JOIN events e ON e.id = m.matched_event_id \
             LEFT JOIN pixels p ON p.id = e.pixel_id \
             WHERE m.recipient_email IN ({}) \
             ORDER BY e.ts ASC, e.id ASC",
            placeholders.join(", ")
        );
        let binds: Vec<JsValue> = chunk.iter().map(|e| JsValue::from_str(e)).collect();
        let rows = db
            .prepare(&sql)
            .bind(&binds)?
            .all()
            .await?
            .results::<BehaviorSampleRow>()?;

        let samples: Vec<MatchedSample> = rows
            .into_iter()
            .map(|r| MatchedSample {
                ms_recipient: r.ms_recipient,
                ms_recipient_email: r.ms_recipient_email,
                pixel_recipient: r.pixel_recipient,
                event_ts: r.event_ts,
                event_time_utc: r.event_time_utc,
                ip: r.ip,
                xrip: r.xrip,
                asn: r.asn,
                isp: r.isp,
                ua: r.ua,
                referer: r.referer,
            })
            .collect();

        let recomputed = behavior::build_behaviors(&samples, &now_utc);

        let mut stmts = Vec::with_capacity(chunk.len());
        for email in chunk {
            if let Some(b) = recomputed.get(*email) {
                let clients_json =
                    serde_json::to_string(&b.clients).unwrap_or_else(|_| "{}".to_string());
                stmts.push(
                    db.prepare(
                        "INSERT INTO recipient_behaviors (email, total_events, clients_json, updated_at) \
                         VALUES (?1, ?2, ?3, ?4) \
                         ON CONFLICT(email) DO UPDATE SET \
                           total_events = excluded.total_events, \
                           clients_json = excluded.clients_json, \
                           updated_at = excluded.updated_at",
                    )
                    .bind(&[
                        JsValue::from_str(&b.email),
                        JsValue::from_f64(b.total_events as f64),
                        JsValue::from_str(&clients_json),
                        JsValue::from_str(&b.updated_at),
                    ])?,
                );
            } else {
                stmts.push(
                    db.prepare("DELETE FROM recipient_behaviors WHERE email = ?1")
                        .bind(&[JsValue::from_str(email)])?,
                );
            }
        }
        db.batch(stmts).await?;
    }

    Ok(())
}

/// Idempotently rebuilds `recipient_behaviors` from all matched Mailsuite + pixel events
/// and backfills `mailsuite_events.recipient_email` for legacy rows where it was NULL.
pub(crate) async fn rebuild_behaviors(
    db: &D1Database,
) -> Result<BTreeMap<String, RecipientBehavior>> {
    let rows = db
        .prepare(
            "SELECT \
               m.id AS ms_id, \
               m.recipient AS ms_recipient, \
               m.recipient_email AS ms_recipient_email, \
               p.recipient AS pixel_recipient, \
               e.ts AS event_ts, \
               e.time_utc AS event_time_utc, \
               e.ip, e.xrip, e.asn, e.isp, e.ua, e.referer \
             FROM mailsuite_events m \
             INNER JOIN events e ON e.id = m.matched_event_id \
             LEFT JOIN pixels p ON p.id = e.pixel_id \
             ORDER BY e.ts ASC, e.id ASC",
        )
        .all()
        .await?
        .results::<BehaviorSampleRow>()?;

    let mut backfills: Vec<(i64, String)> = Vec::new();
    let samples: Vec<MatchedSample> = rows
        .into_iter()
        .map(|r| {
            if r.ms_recipient_email.is_none()
                && let Some(resolved) = behavior::resolve_recipient_email(
                    None,
                    r.ms_recipient.as_deref(),
                    r.pixel_recipient.as_deref(),
                )
            {
                backfills.push((r.ms_id, resolved));
            }
            MatchedSample {
                ms_recipient: r.ms_recipient,
                ms_recipient_email: r.ms_recipient_email,
                pixel_recipient: r.pixel_recipient,
                event_ts: r.event_ts,
                event_time_utc: r.event_time_utc,
                ip: r.ip,
                xrip: r.xrip,
                asn: r.asn,
                isp: r.isp,
                ua: r.ua,
                referer: r.referer,
            }
        })
        .collect();

    let now_utc = String::from(js_sys::Date::new_0().to_iso_string());
    let behaviors = behavior::build_behaviors(&samples, &now_utc);

    let mut stmts = Vec::with_capacity(backfills.len() + behaviors.len() + 1);
    for (ms_id, email) in &backfills {
        stmts.push(
            db.prepare("UPDATE mailsuite_events SET recipient_email = ?1 WHERE id = ?2")
                .bind(&[JsValue::from_str(email), JsValue::from_f64(*ms_id as f64)])?,
        );
    }
    stmts.push(db.prepare("DELETE FROM recipient_behaviors"));
    for b in behaviors.values() {
        let clients_json = serde_json::to_string(&b.clients).unwrap_or_else(|_| "{}".to_string());
        stmts.push(
            db.prepare(
                "INSERT INTO recipient_behaviors (email, total_events, clients_json, updated_at) \
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(&[
                JsValue::from_str(&b.email),
                JsValue::from_f64(b.total_events as f64),
                JsValue::from_str(&clients_json),
                JsValue::from_str(&b.updated_at),
            ])?,
        );
    }
    db.batch(stmts).await?;

    Ok(behaviors)
}

fn norm_key(ts: i64, recipient: Option<&str>, event_type: Option<&str>) -> (i64, String, String) {
    (
        ts,
        recipient.unwrap_or("").trim().to_lowercase(),
        event_type.unwrap_or("open").trim().to_lowercase(),
    )
}

/// Compute distance between a pixel event timestamp and a Mailsuite timestamp.
/// Mailsuite PDF certificates only include minute precision (HH:MM), covering [ms_ts, ms_ts + 59].
fn timestamp_distance(event_ts: i64, ms_ts: i64, has_seconds: bool) -> (i64, i64) {
    if has_seconds {
        let d = (event_ts - ms_ts).abs();
        (d, d)
    } else {
        let interval_dist = if event_ts < ms_ts {
            ms_ts - event_ts
        } else if event_ts > ms_ts + 59 {
            event_ts - (ms_ts + 59)
        } else {
            0
        };
        let center_dist = (event_ts - (ms_ts + 30)).abs();
        (interval_dist, center_dist)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn match_mailsuite_events(
    db: &D1Database,
    raw_pixel_id: &str,
    incoming: &[IncomingMailsuiteEvent],
    window_secs: i64,
    commit: bool,
    save_unmatched: bool,
    update_pixel_meta: bool,
    subject: Option<&str>,
    sent_to: Option<&str>,
) -> Result<MatchResponse> {
    let pixel_id = normalize_pixel_id(raw_pixel_id);
    let window_secs = window_secs.clamp(0, 86_400);

    let pixel_row = get_pixel(db, &pixel_id).await?;
    let pixel_exists = pixel_row.is_some();
    let pixel_recipient_ctx = pixel_row.as_ref().and_then(|p| p.recipient.as_deref());

    let mut pixel_events = if pixel_exists {
        db.prepare(
            "SELECT \
               id, pixel_id, ts, time_utc, path, ip, xff, xrip, via, forwarded, \
               country, region, city, postal, isp, asn, lang, ua, referer \
             FROM events \
             WHERE pixel_id = ?1 \
             ORDER BY ts ASC, id ASC",
        )
        .bind(&[JsValue::from_str(&pixel_id)])?
        .all()
        .await?
        .results::<EventRow>()?
    } else {
        Vec::new()
    };

    for ev in &mut pixel_events {
        ev.tags = proxy::classify(
            proxy::effective_ip(ev.ip.as_deref(), ev.xrip.as_deref()),
            ev.asn,
            ev.isp.as_deref(),
            ev.ua.as_deref(),
            ev.referer.as_deref(),
        );
    }

    let event_by_id: HashMap<i64, EventRow> =
        pixel_events.iter().cloned().map(|e| (e.id, e)).collect();

    // Load existing mailsuite_events matched to this pixel, plus existing unmatched rows in the same ts span
    let existing_matched = if pixel_exists {
        db.prepare(
            "SELECT m.id, m.ts, m.recipient, m.event_type, m.matched_event_id \
             FROM mailsuite_events m \
             INNER JOIN events e ON e.id = m.matched_event_id \
             WHERE e.pixel_id = ?1 \
             ORDER BY m.id ASC",
        )
        .bind(&[JsValue::from_str(&pixel_id)])?
        .all()
        .await?
        .results::<ExistingMsRow>()?
    } else {
        Vec::new()
    };

    let mut already_matched_event_ids: HashSet<i64> = HashSet::new();
    let mut existing_matched_by_key: HashMap<(i64, String, String), Vec<(i64, i64)>> =
        HashMap::new();
    for row in &existing_matched {
        if let Some(eid) = row.matched_event_id {
            already_matched_event_ids.insert(eid);
            let k = norm_key(row.ts, row.recipient.as_deref(), row.event_type.as_deref());
            existing_matched_by_key
                .entry(k)
                .or_default()
                .push((row.id, eid));
        }
    }

    let mut existing_unmatched_counts: HashMap<(i64, String, String), usize> = HashMap::new();
    if !incoming.is_empty() {
        let min_ts = incoming.iter().map(|e| e.ts).min().unwrap_or(0);
        let max_ts = incoming.iter().map(|e| e.ts).max().unwrap_or(0);
        let unmatched_rows = db
            .prepare(
                "SELECT id, ts, recipient, event_type, matched_event_id \
                 FROM mailsuite_events \
                 WHERE matched_event_id IS NULL AND ts >= ?1 AND ts <= ?2",
            )
            .bind(&[
                JsValue::from_f64(min_ts as f64),
                JsValue::from_f64(max_ts as f64),
            ])?
            .all()
            .await?
            .results::<ExistingMsRow>()?;
        for row in unmatched_rows {
            let k = norm_key(row.ts, row.recipient.as_deref(), row.event_type.as_deref());
            *existing_unmatched_counts.entry(k).or_insert(0) += 1;
        }
    }

    struct Assignment {
        status: String,
        matched_event: Option<EventRow>,
        saved_id: Option<i64>,
    }

    let mut assignments: Vec<Option<Assignment>> = (0..incoming.len()).map(|_| None).collect();

    // Pass 1: identify incoming items already matched in DB (supports duplicate timestamps via Vec pop)
    let mut pending_indices: Vec<usize> = Vec::new();
    for (idx, inc) in incoming.iter().enumerate() {
        let key = norm_key(inc.ts, inc.recipient.as_deref(), inc.event_type.as_deref());
        if let Some(list) = existing_matched_by_key.get_mut(&key)
            && let Some((ms_id, event_id)) = list.pop()
        {
            let ev = event_by_id.get(&event_id).cloned();
            assignments[idx] = Some(Assignment {
                status: "already_matched".to_string(),
                matched_event: ev,
                saved_id: Some(ms_id),
            });
            continue;
        }
        pending_indices.push(idx);
    }

    // Pass 2: 1-to-1 greedy matching by smallest distance to minute interval
    let available_events: Vec<&EventRow> = pixel_events
        .iter()
        .filter(|e| !already_matched_event_ids.contains(&e.id))
        .collect();

    let mut candidates: Vec<(i64, i64, i64, usize, usize)> = Vec::new();
    for &inc_idx in &pending_indices {
        let inc = &incoming[inc_idx];
        for (ev_idx, ev) in available_events.iter().enumerate() {
            let (interval_dist, center_dist) = timestamp_distance(ev.ts, inc.ts, inc.has_seconds);
            if interval_dist <= window_secs {
                candidates.push((interval_dist, center_dist, ev.ts, inc_idx, ev_idx));
            }
        }
    }
    candidates.sort_unstable();

    let mut used_inc: HashSet<usize> = HashSet::new();
    let mut used_ev: HashSet<usize> = HashSet::new();
    for (_interval_dist, _center_dist, _ev_ts, inc_idx, ev_idx) in candidates {
        if used_inc.contains(&inc_idx) || used_ev.contains(&ev_idx) {
            continue;
        }
        used_inc.insert(inc_idx);
        used_ev.insert(ev_idx);
        let ev = available_events[ev_idx].clone();
        assignments[inc_idx] = Some(Assignment {
            status: "matched".to_string(),
            matched_event: Some(ev),
            saved_id: None,
        });
    }

    // Pass 3: mark remaining as unmatched (or duplicate_unmatched)
    for &inc_idx in &pending_indices {
        if assignments[inc_idx].is_some() {
            continue;
        }
        let inc = &incoming[inc_idx];
        let key = norm_key(inc.ts, inc.recipient.as_deref(), inc.event_type.as_deref());
        let is_dup_unmatched = if let Some(cnt) = existing_unmatched_counts.get_mut(&key) {
            if *cnt > 0 {
                *cnt -= 1;
                true
            } else {
                false
            }
        } else {
            false
        };
        let status = if is_dup_unmatched {
            "duplicate_unmatched"
        } else {
            "unmatched"
        };
        assignments[inc_idx] = Some(Assignment {
            status: status.to_string(),
            matched_event: None,
            saved_id: None,
        });
    }

    // Optional commit to D1
    let mut inserted_count = 0usize;
    if commit {
        let recipient_ctx = sent_to
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or(pixel_recipient_ctx);
        let mut affected_emails: HashSet<String> = HashSet::new();

        for (idx, inc) in incoming.iter().enumerate() {
            let Some(a) = assignments[idx].as_ref() else {
                continue;
            };
            let should_insert = match a.status.as_str() {
                "matched" => true,
                "unmatched" => save_unmatched,
                _ => false,
            };
            if !should_insert {
                continue;
            }
            let event_type = inc.event_type.as_deref().unwrap_or("open");
            let subj = inc.subject.as_deref().or(subject);
            let matched_id = a.matched_event.as_ref().map(|e| e.id);
            let resolved_email = behavior::resolve_recipient_email(
                None,
                inc.recipient.as_deref(),
                recipient_ctx,
            );
            db.prepare(
                "INSERT INTO mailsuite_events (ts, time_utc, recipient, recipient_email, subject, event_type, matched_event_id) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )
            .bind(&[
                JsValue::from_f64(inc.ts as f64),
                JsValue::from_str(&inc.time_utc),
                opt_str(inc.recipient.as_deref()),
                opt_str(resolved_email.as_deref()),
                opt_str(subj),
                JsValue::from_str(event_type),
                opt_i64(matched_id),
            ])?
            .run()
            .await?;
            if matched_id.is_some()
                && let Some(em) = resolved_email
            {
                affected_emails.insert(em);
            }
            inserted_count += 1;
        }

        if update_pixel_meta && pixel_exists {
            let clean_subject = subject.map(str::trim).filter(|s| !s.is_empty());
            let clean_sent_to = sent_to.map(str::trim).filter(|s| !s.is_empty());
            if clean_subject.is_some() || clean_sent_to.is_some() {
                db.prepare(
                    "UPDATE pixels \
                     SET label = COALESCE(?1, label), \
                         recipient = COALESCE(?2, recipient) \
                     WHERE id = ?3",
                )
                .bind(&[
                    opt_str(clean_subject),
                    opt_str(clean_sent_to),
                    JsValue::from_str(&pixel_id),
                ])?
                .run()
                .await?;
            }
        }

        // Scoped per-email behavior update (indexed by recipient_email, idempotent)
        rebuild_behaviors_for_emails(db, &affected_emails).await?;
    }

    let mut matched_count = 0usize;
    let mut already_matched_count = 0usize;
    let mut unmatched_count = 0usize;
    let mut items = Vec::with_capacity(incoming.len());

    for (idx, inc) in incoming.iter().enumerate() {
        let a = assignments[idx].take().unwrap_or(Assignment {
            status: "unmatched".to_string(),
            matched_event: None,
            saved_id: None,
        });
        match a.status.as_str() {
            "matched" => matched_count += 1,
            "already_matched" => already_matched_count += 1,
            _ => unmatched_count += 1,
        }
        let delta_secs = a.matched_event.as_ref().map(|ev| ev.ts - inc.ts);
        items.push(MatchedItem {
            incoming: inc.clone(),
            status: a.status,
            matched_event: a.matched_event,
            delta_secs,
            saved_id: a.saved_id,
        });
    }

    Ok(MatchResponse {
        pixel_id,
        pixel_exists,
        window_secs,
        committed: commit,
        total_incoming: incoming.len(),
        total_pixel_events: pixel_events.len(),
        matched_count,
        already_matched_count,
        unmatched_count,
        inserted_count,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_pixel_id() {
        assert_eq!(
            normalize_pixel_id("/2026-12-alice.png"),
            "2026-12-alice.png"
        );
        assert_eq!(normalize_pixel_id("  //go/link1  "), "go/link1");
        assert_eq!(normalize_pixel_id("card/xmas"), "card/xmas");
    }

    #[test]
    fn test_timestamp_distance_minute_precision() {
        let ms = 1_787_261_880; // HH:38:00
        assert_eq!(timestamp_distance(ms, ms, false).0, 0);
        assert_eq!(timestamp_distance(ms + 30, ms, false), (0, 0));
        assert_eq!(timestamp_distance(ms + 59, ms, false).0, 0);
        assert_eq!(timestamp_distance(ms - 10, ms, false).0, 10);
        assert_eq!(timestamp_distance(ms + 70, ms, false).0, 11);
    }

    #[test]
    fn test_timestamp_distance_second_precision() {
        let ms = 1_787_261_880;
        assert_eq!(timestamp_distance(ms + 12, ms, true), (12, 12));
        assert_eq!(timestamp_distance(ms - 5, ms, true), (5, 5));
    }
}
