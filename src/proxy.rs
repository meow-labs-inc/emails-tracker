//! Backend classification of email provider image proxies and mail clients.

use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ProviderTag {
    pub id: String,
    pub label: String,
}

impl ProviderTag {
    fn new(id: &str, label: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
        }
    }
}

// Official Yahoo Mail proxy server IPv4 ranges (https://senders.yahooinc.com/mail-proxy-servers/)
const YAHOO_V4_RANGES: &[(Ipv4Addr, u8)] = &[
    (Ipv4Addr::new(27, 123, 32, 0), 19),
    (Ipv4Addr::new(67, 195, 0, 0), 16),
    (Ipv4Addr::new(69, 147, 64, 0), 18),
    (Ipv4Addr::new(87, 248, 96, 0), 19),
    (Ipv4Addr::new(98, 138, 0, 0), 15),
    (Ipv4Addr::new(106, 10, 128, 0), 17),
    (Ipv4Addr::new(115, 178, 0, 0), 20),
    (Ipv4Addr::new(119, 161, 0, 0), 19),
    (Ipv4Addr::new(200, 152, 160, 0), 20),
    (Ipv4Addr::new(202, 43, 192, 0), 19),
    (Ipv4Addr::new(209, 73, 160, 0), 19),
    (Ipv4Addr::new(212, 82, 96, 0), 19),
    (Ipv4Addr::new(216, 115, 96, 0), 20),
];

// Official Yahoo Mail proxy server IPv6 ranges (https://senders.yahooinc.com/mail-proxy-servers/)
const YAHOO_V6_RANGES: &[(Ipv6Addr, u8)] = &[
    (Ipv6Addr::new(0x2001, 0x4998, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x2406, 0x2000, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x2406, 0x6e00, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x2804, 0x01bc, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x2a00, 0x1288, 0, 0, 0, 0, 0, 0), 32),
];

// High-signal Apple iCloud Private Relay / MPP egress prefixes (Cloudflare & Apple pools)
const APPLE_MPP_V4_RANGES: &[(Ipv4Addr, u8)] = &[
    (Ipv4Addr::new(104, 28, 0, 0), 16),
    (Ipv4Addr::new(172, 224, 0, 0), 14),
];

const APPLE_MPP_V6_RANGES: &[(Ipv6Addr, u8)] =
    &[(Ipv6Addr::new(0x2a09, 0xbac0, 0, 0, 0, 0, 0, 0), 29)];

// ASNs used by Apple iCloud Private Relay / MPP egress partners
const APPLE_MPP_ASNS: &[i64] = &[
    714,   // Apple Inc.
    13335, // Cloudflare
    16625, // Akamai
    20940, // Akamai International
    32787, // Akamai (Prolexic)
    54113, // Fastly
];

const PROTON_ASNS: &[i64] = &[51852, 62371, 209103];
const OUTLOOK_ASNS: &[i64] = &[8075];
const YANDEX_ASNS: &[i64] = &[13238, 200880];
const MAILRU_ASNS: &[i64] = &[47764];
const META_CRAWLER_ASNS: &[i64] = &[32934];

fn matches_v4(ip: Ipv4Addr, net: Ipv4Addr, prefix: u8) -> bool {
    let mask = if prefix == 0 {
        0
    } else {
        !0u32 << (32 - prefix)
    };
    (u32::from(ip) & mask) == (u32::from(net) & mask)
}

fn matches_v6(ip: Ipv6Addr, net: Ipv6Addr, prefix: u8) -> bool {
    let mask = if prefix == 0 {
        0
    } else {
        !0u128 << (128 - prefix)
    };
    (u128::from(ip) & mask) == (u128::from(net) & mask)
}

fn ip_in_ranges(ip: IpAddr, v4: &[(Ipv4Addr, u8)], v6: &[(Ipv6Addr, u8)]) -> bool {
    match ip {
        IpAddr::V4(addr) => v4.iter().any(|&(net, pfx)| matches_v4(addr, net, pfx)),
        IpAddr::V6(addr) => v6.iter().any(|&(net, pfx)| matches_v6(addr, net, pfx)),
    }
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

fn is_yahoo_proxy(ip: Option<IpAddr>, ua: &str) -> bool {
    if contains_ci(ua, "YahooMailProxy") {
        return true;
    }
    ip.is_some_and(|addr| ip_in_ranges(addr, YAHOO_V4_RANGES, YAHOO_V6_RANGES))
}

fn is_apple_mpp(ip: Option<IpAddr>, asn: Option<i64>, isp: &str, ua: &str) -> bool {
    if ua.trim() != "Mozilla/5.0" {
        return false;
    }
    if asn.is_some_and(|a| APPLE_MPP_ASNS.contains(&a)) {
        return true;
    }
    if ip.is_some_and(|addr| ip_in_ranges(addr, APPLE_MPP_V4_RANGES, APPLE_MPP_V6_RANGES)) {
        return true;
    }
    contains_ci(isp, "cloudflare")
        || contains_ci(isp, "akamai")
        || contains_ci(isp, "fastly")
        || contains_ci(isp, "apple")
}

fn detect_bot_label(asn: Option<i64>, ua: &str) -> Option<&'static str> {
    const NAMED_BOTS: &[(&str, &str)] = &[
        // AI crawlers
        ("gptbot", "GPTBot"),
        ("oai-searchbot", "OAI-SearchBot"),
        ("chatgpt-user", "ChatGPT"),
        ("claudebot", "ClaudeBot"),
        ("claude-web", "ClaudeBot"),
        ("anthropic-ai", "Anthropic"),
        ("amazonbot", "Amazonbot"),
        ("perplexitybot", "PerplexityBot"),
        ("bytespider", "ByteSpider"),
        ("ccbot", "CCBot"),
        ("meta-externalagent", "Meta"),
        ("meta-externalfetcher", "Meta"),
        ("google-extended", "Google AI"),
        ("applebot", "Applebot"),
        // Search & SEO crawlers
        ("ahrefsbot", "AhrefsBot"),
        ("semrushbot", "SemrushBot"),
        ("googlebot", "Googlebot"),
        ("bingbot", "Bingbot"),
        ("duckduckbot", "DuckDuckBot"),
        ("yandexbot", "YandexBot"),
        ("baiduspider", "Baiduspider"),
        ("mj12bot", "MJ12bot"),
        ("dotbot", "DotBot"),
        ("petalbot", "PetalBot"),
        ("rogerbot", "Rogerbot"),
        // Link preview bots
        ("facebookexternalhit", "Meta"),
        ("slackbot", "Slackbot"),
        ("telegrambot", "TelegramBot"),
        ("discordbot", "Discordbot"),
        ("whatsapp", "WhatsApp"),
        ("twitterbot", "Twitterbot"),
        ("linkedinbot", "LinkedInBot"),
        // Email security scanners
        ("barracuda", "Barracuda"),
        ("mimecast", "Mimecast"),
        ("proofpoint", "Proofpoint"),
        ("sophos", "Sophos"),
        ("trendmicro", "TrendMicro"),
        ("fortimail", "FortiMail"),
        // CLI / HTTP clients
        ("curl/", "curl"),
        ("wget/", "wget"),
        ("python-requests", "Python"),
        ("httpx/", "httpx"),
        ("go-http-client", "Go HTTP"),
    ];
    let lower = ua.to_ascii_lowercase();
    for &(needle, label) in NAMED_BOTS {
        if lower.contains(needle) {
            return Some(label);
        }
    }
    if asn.is_some_and(|a| META_CRAWLER_ASNS.contains(&a)) {
        return Some("Meta");
    }
    None
}

/// Returns `ip` unless it is empty or loopback (e.g. local `wrangler dev`), in which case
/// falls back to `xrip`. Production requests always have a public `CF-Connecting-IP`.
pub(crate) fn effective_ip<'a>(ip: Option<&'a str>, xrip: Option<&'a str>) -> Option<&'a str> {
    match ip.map(str::trim).filter(|s| !s.is_empty()) {
        Some(addr) if !addr.parse::<IpAddr>().is_ok_and(|p| p.is_loopback()) => Some(addr),
        _ => xrip.map(str::trim).filter(|s| !s.is_empty()).or(ip),
    }
}

/// Classifies an open/click event into known email provider proxies or client signatures.
pub(crate) fn classify(
    ip: Option<&str>,
    asn: Option<i64>,
    isp: Option<&str>,
    ua: Option<&str>,
    referer: Option<&str>,
) -> Vec<ProviderTag> {
    let parsed_ip = ip.and_then(|s| s.trim().parse::<IpAddr>().ok());
    let ua_str = ua.unwrap_or("");
    let isp_str = isp.unwrap_or("");
    let ref_str = referer.unwrap_or("");

    let mut tags = Vec::new();
    let bot_label = detect_bot_label(asn, ua_str);

    if contains_ci(ua_str, "GoogleImageProxy") || contains_ci(ua_str, "ggpht.com") {
        tags.push(ProviderTag::new("google", "Google"));
    } else if is_yahoo_proxy(parsed_ip, ua_str) {
        tags.push(ProviderTag::new("yahoo", "Yahoo"));
    } else if let Some(label) = bot_label {
        // Check crawlers/bots before generic cloud-ASN fallbacks (e.g. GPTBot hosted on Azure AS8075)
        tags.push(ProviderTag::new("bot", label));
    } else if is_apple_mpp(parsed_ip, asn, isp_str, ua_str) {
        tags.push(ProviderTag::new("apple_mpp", "Apple MPP"));
    } else if ua_str.trim() == "Mozilla/5.0" && ref_str.trim().is_empty() {
        tags.push(ProviderTag::new("apple_mail", "Apple Mail"));
    } else if asn.is_some_and(|a| PROTON_ASNS.contains(&a))
        || contains_ci(isp_str, "proton ag")
        || contains_ci(isp_str, "protonmail")
    {
        tags.push(ProviderTag::new("proton", "Proton"));
    } else if contains_ci(ua_str, "FastmailUA") || contains_ci(isp_str, "fastmail") {
        tags.push(ProviderTag::new("fastmail", "Fastmail"));
    } else if contains_ci(ua_str, "DuckDuckGo") || contains_ci(isp_str, "duckduckgo") {
        tags.push(ProviderTag::new("ddg", "DuckDuckGo"));
    } else if contains_ci(ua_str, "Microsoft Office")
        || contains_ci(ua_str, "MSOffice")
        || contains_ci(ua_str, "Outlook")
        || (asn.is_some_and(|a| OUTLOOK_ASNS.contains(&a)) && !contains_ci(ref_str, "mail.google.com"))
    {
        tags.push(ProviderTag::new("outlook", "Outlook"));
    } else if asn.is_some_and(|a| YANDEX_ASNS.contains(&a))
        || contains_ci(isp_str, "yandex")
        || contains_ci(ua_str, "Yandex")
    {
        tags.push(ProviderTag::new("yandex", "Yandex"));
    } else if asn.is_some_and(|a| MAILRU_ASNS.contains(&a))
        || contains_ci(isp_str, "mail.ru")
        || contains_ci(ua_str, "Mail.Ru")
    {
        tags.push(ProviderTag::new("mailru", "Mail.ru"));
    } else if contains_ci(ref_str, "mail.google.com") {
        tags.push(ProviderTag::new("gmail_ui", "Gmail UI"));
    }

    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(tags: Vec<ProviderTag>) -> Vec<String> {
        tags.into_iter().map(|t| t.id).collect()
    }

    #[test]
    fn detects_google_image_proxy() {
        let t = classify(
            Some("66.249.81.99"),
            Some(15169),
            Some("Google LLC"),
            Some("Mozilla/5.0 (Windows NT 5.1; rv:11.0) Gecko Firefox/11.0 (via ggpht.com GoogleImageProxy)"),
            None,
        );
        assert_eq!(ids(t), vec!["google"]);
    }

    #[test]
    fn detects_yahoo_by_ua_and_by_ip_ranges() {
        let by_ua = classify(
            Some("1.2.3.4"),
            Some(9999),
            Some("Some ISP"),
            Some("YahooMailProxy; https://senders.yahooinc.com/mail-proxy-servers"),
            None,
        );
        assert_eq!(ids(by_ua), vec!["yahoo"]);

        let by_v4 = classify(
            Some("67.195.50.12"),
            Some(36647),
            Some("Yahoo"),
            Some("Mozilla/5.0"),
            None,
        );
        assert_eq!(ids(by_v4), vec!["yahoo"]);

        let by_v6 = classify(
            Some("2001:4998:44:204::a7"),
            Some(36647),
            Some("Yahoo"),
            Some("Mozilla/5.0"),
            None,
        );
        assert_eq!(ids(by_v6), vec!["yahoo"]);
    }

    #[test]
    fn detects_apple_mpp_and_plain_apple_mail() {
        let mpp = classify(
            Some("2a09:bac2:1c40:1ed2::312:60"),
            Some(13335),
            Some("Cloudflare London, LLC"),
            Some("Mozilla/5.0"),
            None,
        );
        assert_eq!(ids(mpp), vec!["apple_mpp"]);

        let plain = classify(
            Some("68.235.46.172"),
            Some(11878),
            Some("tzulo, inc."),
            Some("Mozilla/5.0"),
            None,
        );
        assert_eq!(ids(plain), vec!["apple_mail"]);
    }

    #[test]
    fn detects_proton_outlook_fastmail_yandex_mailru_ddg_gmail_ui_and_bots() {
        assert_eq!(
            ids(classify(
                Some("194.126.177.6"),
                Some(209103),
                Some("Proton AG"),
                Some("Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X)"),
                None,
            )),
            vec!["proton"]
        );

        assert_eq!(
            ids(classify(
                Some("40.94.12.3"),
                Some(8075),
                Some("Microsoft Corporation"),
                Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"),
                None,
            )),
            vec!["outlook"]
        );

        assert_eq!(
            ids(classify(
                Some("103.168.172.1"),
                Some(13335),
                Some("Cloudflare"),
                Some("Mozilla/5.0 FastmailUA/1.0"),
                None,
            )),
            vec!["fastmail"]
        );

        assert_eq!(
            ids(classify(
                Some("77.88.5.1"),
                Some(13238),
                Some("Yandex LLC"),
                Some("Mozilla/5.0 (X11; Linux x86_64)"),
                None,
            )),
            vec!["yandex"]
        );

        assert_eq!(
            ids(classify(
                Some("94.100.180.1"),
                Some(47764),
                Some("Mail.Ru"),
                Some("Mozilla/5.0 (X11; Linux x86_64)"),
                None,
            )),
            vec!["mailru"]
        );

        assert_eq!(
            ids(classify(
                Some("52.142.124.215"),
                Some(8075),
                Some("DuckDuckGo"),
                Some("DuckDuckGo/1.0"),
                None,
            )),
            vec!["ddg"]
        );

        assert_eq!(
            ids(classify(
                Some("23.234.122.46"),
                Some(11878),
                Some("tzulo, inc."),
                Some("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/159.0.0.0"),
                Some("https://mail.google.com/"),
            )),
            vec!["gmail_ui"]
        );

        assert_eq!(
            ids(classify(
                Some("23.234.120.196"),
                Some(11878),
                Some("tzulo, inc."),
                Some("curl/8.14.1"),
                None,
            )),
            vec!["bot"]
        );

        // AI & SEO crawlers must be tagged with readable bot names (not Outlook on Azure AS8075)
        let gpt = classify(
            Some("74.7.243.236"),
            Some(8075),
            Some("Microsoft Limited"),
            Some("Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; GPTBot/1.4; +https://openai.com/gptbot)"),
            Some("https://example.com"),
        );
        assert_eq!(gpt, vec![ProviderTag::new("bot", "GPTBot")]);

        let claude = classify(
            Some("216.73.219.143"),
            Some(16509),
            Some("Anthropic, PBC"),
            Some("Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; ClaudeBot/1.0; +claudebot@anthropic.com)"),
            None,
        );
        assert_eq!(claude, vec![ProviderTag::new("bot", "ClaudeBot")]);

        let amazon = classify(
            Some("100.29.34.97"),
            Some(14618),
            Some("Amazon Data Services Northern Virginia"),
            Some("Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; Amazonbot/0.1)"),
            None,
        );
        assert_eq!(amazon, vec![ProviderTag::new("bot", "Amazonbot")]);

        let ahrefs = classify(
            Some("54.39.6.2"),
            Some(16276),
            Some("Ahrefs Pte Ltd"),
            Some("Mozilla/5.0 (compatible; AhrefsBot/7.0; +http://ahrefs.com/robot/)"),
            None,
        );
        assert_eq!(ahrefs, vec![ProviderTag::new("bot", "AhrefsBot")]);

        let meta = classify(
            Some("2a03:2880:f800:4b::"),
            Some(32934),
            Some("Meta Platforms Ireland Limited"),
            Some("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36"),
            Some("https://example.com/"),
        );
        assert_eq!(meta, vec![ProviderTag::new("bot", "Meta")]);

        // Regular direct browser open without referer -> no false positives
        assert!(
            classify(
                Some("198.51.100.10"),
                Some(64512),
                Some("Example Residential ISP"),
                Some("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/140.0"),
                None,
            )
            .is_empty()
        );
    }
}
