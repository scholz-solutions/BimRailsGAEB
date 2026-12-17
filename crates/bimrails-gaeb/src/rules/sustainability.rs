//! Rules on GAEB 3.4 sustainability catalogues, indicators, stages, values and sources.
//! A source is checked against RFC 3986 syntax without resolving it.
use super::{Findings, generated};
use crate::{
    At, Profile,
    generated::central::{self, Element},
};
use bigdecimal::{BigDecimal, Zero};
use std::{collections::HashSet, sync::LazyLock};

use super::generated::SUSTAINABILITY_PHASES as PHASES;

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

// xs:normalizedString replaces whitespace without collapsing it (XSD 1.0 §3.3.1).
fn repeated(key: Option<&str>, keys: &mut HashSet<String>) -> bool {
    key.is_some_and(|key| !keys.insert(key.replace(['\n', '\r', '\t'], " ")))
}

fn indicator(indicator: &central::SustainabilityIndicator, out: &mut Findings) {
    if indicator.value_attr.as_deref().is_some_and(negative) {
        out.report(At::of(indicator.at), &generated::SUSTAINABILITY_VALUE);
    }
    // The general Lib annotation expressly permits program names and local paths.
    if indicator.source.as_deref().is_some_and(|s| !valid_url(s)) {
        out.report(
            At::child(indicator.at, "Source"),
            &generated::SUSTAINABILITY_SOURCE,
        );
    }
    let mut stages = HashSet::new();
    for stage in &indicator.stage {
        if repeated(stage.key.as_deref(), &mut stages) {
            out.report(At::of(stage.at), &generated::SUSTAINABILITY_STAGE);
        }
    }
}

// GAEB 3.4 §4.3: the catalog in BoQInfo and the indicators of each item.
pub(super) fn check(root: &central::Root, profile: Profile, out: &mut Findings) {
    if !PHASES.contains(&profile.phase) {
        return;
    }
    let (name, element) = root.element();
    crate::model::walk(name, element, &mut |trail| match trail.last() {
        Some((_, Element::BoQInfo(info))) => {
            let mut catalog = HashSet::new();
            for entry in &info.ctlg_sustainability {
                if repeated(entry.key.as_deref(), &mut catalog) {
                    out.report(At::of(entry.at), &generated::SUSTAINABILITY_CATALOG);
                }
            }
        }
        Some((_, Element::Item(item))) => {
            let mut keys = HashSet::new();
            for entry in item.sustainability.iter().flat_map(|s| &s.indicator) {
                if repeated(entry.key.as_deref(), &mut keys) {
                    out.report(At::of(entry.at), &generated::SUSTAINABILITY_INDICATOR);
                }
                indicator(entry, out);
            }
        }
        _ => {}
    });
}
