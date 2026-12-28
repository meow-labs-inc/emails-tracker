//! Recipient email-client behavior modeling.
//!
//! Each recipient is identified by their **exact email address** without
//! canonicalization (case, dots, and `+tags` are preserved verbatim).
//! Behavior is a hash map from email client/proxy ID to usage probability
//! and last-seen timestamp, recomputed idempotently from matched events.

use crate::proxy;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ClientBehavior {
    pub label: String,
    pub count: u64,
    pub probability: f64,
    pub last_ts: i64,
    pub last_utc: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct RecipientBehavior {
    pub email: String,
    pub total_events: u64,
    pub clients: BTreeMap<String, ClientBehavior>,
    pub updated_at: String,
}

/// One matched Mailsuite + pixel event sample used as input to behavior aggregation.
#[derive(Debug, Clone)]
pub(crate) struct MatchedSample {
    pub ms_recipient: Option<String>,
    pub ms_recipient_email: Option<String>,
    pub pixel_recipient: Option<String>,
    pub event_ts: i64,
    pub event_time_utc: String,
    pub ip: Option<String>,
    pub xrip: Option<String>,
    pub asn: Option<i64>,
    pub isp: Option<String>,
    pub ua: Option<String>,
    pub referer: Option<String>,
}

/// Checks whether a token looks like an email address without altering or canonicalizing it.
fn is_email_like(s: &str) -> bool {
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty() && !domain.is_empty() && !domain.contains('@') && domain.contains('.')
}

/// Extracts an exact email address from a single recipient entry like
/// `"Alice Rivera <Alice.Rivera+tag@Gmail.com>"` or `"alice@example.com"`,
/// preserving exact case, dots, and `+tags` (no canonicalization).
pub(crate) fn extract_exact_email(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(start) = trimmed.find('<')
        && let Some(rel_end) = trimmed[start + 1..].find('>')
    {
        let inner = trimmed[start + 1..start + 1 + rel_end].trim();
        if is_email_like(inner) {
            return Some(inner.to_string());
        }
    }
    for token in trimmed.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '"' | '\'' | '<' | '>')) {
        let candidate = token.trim();
        if is_email_like(candidate) {
            return Some(candidate.to_string());
        }
    }
    None
}

/// Parses a comma/semicolon-separated recipient list into `(display_name_opt, exact_email)` pairs.
fn parse_recipient_list(raw: &str) -> Vec<(Option<String>, String)> {
    let mut out = Vec::new();
    for part in raw.split([',', ';']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some(email) = extract_exact_email(part) else {
            continue;
        };
        let display = if let Some(lt) = part.find('<') {
            let name = part[..lt].trim().trim_matches('"').trim_matches('\'').trim();
            if name.is_empty() {
                None
            } else {
                Some(name.to_string())
            }
        } else {
            None
        };
        out.push((display, email));
    }
    out
}

/// Resolves the exact recipient email for a Mailsuite event without canonicalizing the email.
///
/// Priority:
/// 1. Explicit `stored_email` (exact, trimmed) if present and email-like.
/// 2. Direct email inside `ms_recipient` (e.g. `"Alice <alice@example.com>"` or `"alice@example.com"`).
/// 3. Matching `ms_recipient` display name against `context_recipients` (`sent_to` / `pixels.recipient`).
/// 4. If `context_recipients` contains exactly one email and `ms_recipient` is empty (or non-ambiguous).
pub(crate) fn resolve_recipient_email(
    stored_email: Option<&str>,
    ms_recipient: Option<&str>,
    context_recipients: Option<&str>,
) -> Option<String> {
    if let Some(em) = stored_email.and_then(extract_exact_email) {
        return Some(em);
    }

    let ms_raw = ms_recipient.map(str::trim).filter(|s| !s.is_empty());
    if let Some(r) = ms_raw
        && let Some(em) = extract_exact_email(r)
    {
        return Some(em);
    }

    let ctx_list = context_recipients
        .map(parse_recipient_list)
        .unwrap_or_default();
    if ctx_list.is_empty() {
        return None;
    }

    let Some(name_query) = ms_raw else {
        return if ctx_list.len() == 1 {
            Some(ctx_list[0].1.clone())
        } else {
            None
        };
    };

    let q_lower = name_query.to_ascii_lowercase();
    if q_lower == "one of the recipients" || q_lower == "unknown" {
        return if ctx_list.len() == 1 {
            Some(ctx_list[0].1.clone())
        } else {
            None
        };
    }

    // Exact display-name match (case-insensitive on display name, exact email preserved)
    let exact_matches: Vec<&String> = ctx_list
        .iter()
        .filter(|(disp, _)| {
            disp.as_deref()
                .is_some_and(|d| d.trim().eq_ignore_ascii_case(name_query))
        })
        .map(|(_, em)| em)
        .collect();
    if exact_matches.len() == 1 {
        return Some(exact_matches[0].clone());
    }

    // Unique prefix / local-part match (e.g., "Alice" -> "Alice Rivera <alice@example.com>")
    let partial_matches: Vec<&String> = ctx_list
        .iter()
        .filter(|(disp, em)| {
            disp.as_deref().is_some_and(|d| {
                let dl = d.to_ascii_lowercase();
                dl.starts_with(&q_lower) || dl.split_whitespace().any(|w| w == q_lower)
            }) || em
                .split_once('@')
                .is_some_and(|(local, _)| local.eq_ignore_ascii_case(name_query))
        })
        .map(|(_, em)| em)
        .collect();
    if partial_matches.len() == 1 {
        return Some(partial_matches[0].clone());
    }

    // Single-recipient email context fallback (e.g. display name differs from Sent-To alias)
    if ctx_list.len() == 1 {
        return Some(ctx_list[0].1.clone());
    }

    None
}

/// Picks the primary email client/proxy `(id, label)` for an event.
pub(crate) fn primary_client(sample: &MatchedSample) -> (String, String) {
    let eff_ip = proxy::effective_ip(sample.ip.as_deref(), sample.xrip.as_deref());
    let tags = proxy::classify(
        eff_ip,
        sample.asn,
        sample.isp.as_deref(),
        sample.ua.as_deref(),
        sample.referer.as_deref(),
    );
    if let Some(first) = tags.into_iter().next() {
        (first.id, first.label)
    } else {
        ("direct".to_string(), "Direct / Other".to_string())
    }
}

/// Idempotently aggregates matched event samples into per-recipient behavior profiles.
pub(crate) fn build_behaviors(
    samples: &[MatchedSample],
    updated_at: &str,
) -> BTreeMap<String, RecipientBehavior> {
    struct ClientAcc {
        label: String,
        count: u64,
        last_ts: i64,
        last_utc: String,
    }

    let mut per_email: BTreeMap<String, (u64, BTreeMap<String, ClientAcc>)> = BTreeMap::new();

    for sample in samples {
        let Some(email) = resolve_recipient_email(
            sample.ms_recipient_email.as_deref(),
            sample.ms_recipient.as_deref(),
            sample.pixel_recipient.as_deref(),
        ) else {
            continue;
        };
        let (client_id, client_label) = primary_client(sample);
        let entry = per_email.entry(email).or_insert_with(|| (0, BTreeMap::new()));
        entry.0 += 1;
        let acc = entry.1.entry(client_id).or_insert_with(|| ClientAcc {
            label: client_label,
            count: 0,
            last_ts: sample.event_ts,
            last_utc: sample.event_time_utc.clone(),
        });
        acc.count += 1;
        if sample.event_ts >= acc.last_ts {
            acc.last_ts = sample.event_ts;
            acc.last_utc = sample.event_time_utc.clone();
        }
    }

    let mut out = BTreeMap::new();
    for (email, (total, clients_acc)) in per_email {
        let mut clients = BTreeMap::new();
        for (cid, acc) in clients_acc {
            let probability = if total > 0 {
                acc.count as f64 / total as f64
            } else {
                0.0
            };
            clients.insert(
                cid,
                ClientBehavior {
                    label: acc.label,
                    count: acc.count,
                    probability,
                    last_ts: acc.last_ts,
                    last_utc: acc.last_utc,
                },
            );
        }
        out.insert(
            email.clone(),
            RecipientBehavior {
                email,
                total_events: total,
                clients,
                updated_at: updated_at.to_string(),
            },
        );
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_exact_email_without_canonicalization() {
        assert_eq!(
            extract_exact_email("Alice <Alice.Smith+work@Gmail.com>").as_deref(),
            Some("Alice.Smith+work@Gmail.com")
        );
        assert_eq!(
            extract_exact_email("  Bob.Jones+tag@Example.ORG  ").as_deref(),
            Some("Bob.Jones+tag@Example.ORG")
        );
        assert_eq!(extract_exact_email("Alice Rivera"), None);
    }

    #[test]
    fn resolves_display_name_against_context_list_preserving_exact_email() {
        let ctx = "Bella Cat <Bella.Cat+vip@Example.com>, Jack Cat <Jack@Proton.me>";
        assert_eq!(
            resolve_recipient_email(None, Some("Bella Cat"), Some(ctx)).as_deref(),
            Some("Bella.Cat+vip@Example.com")
        );
        assert_eq!(
            resolve_recipient_email(None, Some("Jack"), Some(ctx)).as_deref(),
            Some("Jack@Proton.me")
        );
        // Ambiguous "one of the recipients" with multiple recipients must not guess
        assert_eq!(
            resolve_recipient_email(None, Some("one of the recipients"), Some(ctx)),
            None
        );

        // Non-ASCII / Unicode display name resolves to exact email
        let unicode_ctx = "Bella <bella@meow.example>, 猫 1 <cat1@meow.example>, <cat2@meow.example>";
        assert_eq!(
            resolve_recipient_email(None, Some("猫 1"), Some(unicode_ctx)).as_deref(),
            Some("cat1@meow.example")
        );
        assert_eq!(
            resolve_recipient_email(None, Some("cat2@meow.example"), Some(unicode_ctx)).as_deref(),
            Some("cat2@meow.example")
        );
    }

    #[test]
    fn builds_idempotent_probability_map_keyed_by_exact_email() {
        let samples = vec![
            MatchedSample {
                ms_recipient: Some("Alice.Smith@gmail.com".to_string()),
                ms_recipient_email: None,
                pixel_recipient: None,
                event_ts: 1000,
                event_time_utc: "2026-12-27T10:00:00Z".to_string(),
                ip: Some("66.249.81.1".to_string()),
                xrip: None,
                asn: Some(15169),
                isp: Some("Google LLC".to_string()),
                ua: Some("Mozilla/5.0 (via ggpht.com GoogleImageProxy)".to_string()),
                referer: None,
            },
            MatchedSample {
                ms_recipient: Some("Alice.Smith@gmail.com".to_string()),
                ms_recipient_email: None,
                pixel_recipient: None,
                event_ts: 2000,
                event_time_utc: "2026-12-27T10:16:40Z".to_string(),
                ip: Some("66.249.81.2".to_string()),
                xrip: None,
                asn: Some(15169),
                isp: Some("Google LLC".to_string()),
                ua: Some("Mozilla/5.0 (via ggpht.com GoogleImageProxy)".to_string()),
                referer: None,
            },
            MatchedSample {
                ms_recipient: Some("Alice.Smith@gmail.com".to_string()),
                ms_recipient_email: None,
                pixel_recipient: None,
                event_ts: 3000,
                event_time_utc: "2026-12-27T10:33:20Z".to_string(),
                ip: Some("68.235.46.172".to_string()),
                xrip: None,
                asn: Some(11878),
                isp: Some("tzulo, inc.".to_string()),
                ua: Some("Mozilla/5.0".to_string()),
                referer: None,
            },
            // Different casing / non-canonical variant must stay distinct!
            MatchedSample {
                ms_recipient: Some("alice.smith@gmail.com".to_string()),
                ms_recipient_email: None,
                pixel_recipient: None,
                event_ts: 4000,
                event_time_utc: "2026-12-27T10:50:00Z".to_string(),
                ip: Some("194.126.177.6".to_string()),
                xrip: None,
                asn: Some(209103),
                isp: Some("Proton AG".to_string()),
                ua: Some("Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X)".to_string()),
                referer: None,
            },
        ];

        let run1 = build_behaviors(&samples, "2026-12-27T11:00:00Z");
        let run2 = build_behaviors(&samples, "2026-12-27T11:00:00Z");
        assert_eq!(run1, run2);
        assert_eq!(run1.len(), 2);

        let upper = &run1["Alice.Smith@gmail.com"];
        assert_eq!(upper.total_events, 3);
        assert_eq!(upper.clients["google"].count, 2);
        assert!((upper.clients["google"].probability - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(upper.clients["google"].last_ts, 2000);
        assert_eq!(upper.clients["apple_mail"].count, 1);
        assert!((upper.clients["apple_mail"].probability - 1.0 / 3.0).abs() < 1e-9);
        assert_eq!(upper.clients["apple_mail"].last_ts, 3000);

        let lower = &run1["alice.smith@gmail.com"];
        assert_eq!(lower.total_events, 1);
        assert_eq!(lower.clients["proton"].count, 1);
        assert!((lower.clients["proton"].probability - 1.0).abs() < 1e-9);
    }
}
