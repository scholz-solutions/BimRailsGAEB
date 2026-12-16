//! Rules on GAEB 3.4 sustainability catalogues, indicators, stages, values and sources.
//! A source is checked against RFC 3986 syntax without resolving it.
use super::{Rule, generated};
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

pub(crate) use super::generated::SUSTAINABILITY_PHASES as PHASES;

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
        meta: &generated::SUSTAINABILITY_CATALOG,
        violated: |o| matches!(o, Observation::Catalog),
    },
    Rule {
        meta: &generated::SUSTAINABILITY_INDICATOR,
        violated: |o| matches!(o, Observation::Indicator),
    },
    Rule {
        meta: &generated::SUSTAINABILITY_STAGE,
        violated: |o| matches!(o, Observation::Stage),
    },
    Rule {
        meta: &generated::SUSTAINABILITY_VALUE,
        violated: |o| matches!(o,Observation::Value(v) if negative(v)),
    },
    // The general Lib annotation expressly permits program names and local paths.
    Rule {
        meta: &generated::SUSTAINABILITY_SOURCE,
        violated: |o| matches!(o,Observation::Source(s) if !valid_url(s)),
    },
];
