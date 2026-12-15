use super::{Rule, V34};
use bigdecimal::{BigDecimal, Zero};
use std::sync::LazyLock;

#[derive(Debug)]
pub(crate) enum Observation {
    Catalog,
    Indicator,
    Stage,
    Value(String),
    Source(String),
}

const KEYS: &str = "GAEB 3.4 §11.3.1 p. 84";
pub(crate) const PHASES: &[&str] = &[
    "50.1", "50.2", "51.1", "51.2", "52", "80", "81", "82", "83", "84", "85", "86", "87", "86ZR",
    "89", "89B",
];

// §11.3.1 applies to Indicator/@Value. §11.3.2 types Stage/@Value as tgFloat only.
fn negative(value: &str) -> bool {
    value
        .trim()
        .strip_prefix('-')
        .is_some_and(|abs| abs == "INF" || abs.parse::<BigDecimal>().is_ok_and(|v| !v.is_zero()))
}

fn valid_authority(text: &str) -> bool {
    let host = match text.split_once('@') {
        Some((user, host)) if !user.contains(['[', ']']) && !host.contains('@') => host,
        Some(_) => return false,
        None => text,
    };
    let Some((name, port)) = host.rsplit_once(':').filter(|_| !host.ends_with(']')) else {
        return valid_host(host);
    };
    valid_host(name) && port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok()
}

fn valid_host(host: &str) -> bool {
    if let Some(ip) = host.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        return ip.parse::<std::net::Ipv6Addr>().is_ok();
    }
    !host.is_empty() && !host.contains(['[', ']', ':'])
}

// RFC 3986 §§2–3. Check syntax locally without resolving a source.
fn valid_url(url: &str) -> bool {
    #[expect(
        clippy::expect_used,
        reason = "the URI pattern is a fixed RFC 3986 grammar"
    )]
    static URL: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"\A[A-Za-z][A-Za-z0-9+.-]*:(?:[A-Za-z0-9._~!$&'()*+,;=:@/?\[\]-]|%[0-9A-Fa-f]{2})+(?:#(?:[A-Za-z0-9._~!$&'()*+,;=:@/?-]|%[0-9A-Fa-f]{2})*)?\z").expect("invalid URI pattern")
    });
    let Some((scheme, body)) = url.split_once(':') else {
        return false;
    };
    if !URL.is_match(url) {
        return false;
    }
    let Some(network) = body.strip_prefix("//") else {
        return !matches!(
            scheme.to_ascii_lowercase().as_str(),
            "http" | "https" | "ftp"
        ) && !body.contains(['[', ']']);
    };
    let end = network.find(['/', '?', '#']).unwrap_or(network.len());
    let Some((authority, path)) = network.split_at_checked(end) else {
        return false;
    };
    !path.contains(['[', ']'])
        && (valid_authority(authority)
            || authority.is_empty() && scheme.eq_ignore_ascii_case("file") && path.starts_with('/'))
}

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        code: "sustainability.catalog",
        source: KEYS,
        message: "duplicate sustainability catalogue key within the bill",
        versions: &[V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Catalog),
    },
    Rule {
        code: "sustainability.indicator",
        source: KEYS,
        message: "duplicate indicator key within one position",
        versions: &[V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Indicator),
    },
    Rule {
        code: "sustainability.stage",
        source: KEYS,
        message: "duplicate life cycle stage within one indicator",
        versions: &[V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Stage),
    },
    Rule {
        code: "sustainability.value",
        source: "GAEB 3.4 §11.3.1 pp. 81–82",
        message: "indicator value must not be negative",
        versions: &[V34],
        phases: PHASES,
        violated: |o| matches!(o,Observation::Value(v) if negative(v)),
    },
    // The general Lib annotation expressly permits program names and local paths.
    Rule {
        code: "sustainability.source",
        source: "GAEB 3.4 §11.3.1 and X84 tgSustainabilityIndicator/Source",
        message: "the source of an X84 indicator must be a URL",
        versions: &[V34],
        phases: &["84"],
        violated: |o| matches!(o,Observation::Source(s) if !valid_url(s)),
    },
];
