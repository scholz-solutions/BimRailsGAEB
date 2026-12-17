//! Rules on owner and bidder additions, outline text and style properties in descriptions.
//! `check` walks every description of a bill and every style attribute of the document;
//! `label` normalizes `MarkLbl` numbers so that "+01" and "1" name the same addition.
use super::{Findings, generated};
use crate::{
    At, Profile,
    generated::central::{self, Element},
    model::walk,
};
use std::collections::HashSet;

// tgInteger is unbounded. "+01" and "1" identify the same addition.
pub(crate) fn label(raw: &str) -> (bool, &str) {
    let token = raw.trim();
    let digits = token
        .strip_prefix(['+', '-'])
        .unwrap_or(token)
        .trim_start_matches('0');
    (token.starts_with('-') && !digits.is_empty(), digits)
}

// Properties of the style attribute (3.1 §5.5, 3.2/3.3 §11.3.2, 3.4 §12.3.2);
// tgAttStyle leaves its values to this table. 3.1 has no tab properties.
const PROPERTIES: &[&str] = &[
    "font-style",
    "font-size",
    "textwidth",
    "font-weight",
    "text-decoration",
    "color",
    "background",
    "vertical-align",
    "text-align",
    "font-family",
    "width",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "list-style",
    "border",
    "border-top",
    "border-left",
    "border-bottom",
    "border-right",
    "border-style",
    "border-color",
    "align",
    "line-height",
    "text-indent",
];
const TAB_PROPERTIES: &[&str] = &["tab-stops", "tab-interval", "mso-tab-count"];

// Whether one style value names a property outside the table, and whether a
// tab property. Names compare without case: the table itself writes `Color`
// and `color`.
fn style(value: &str) -> (bool, bool) {
    let (mut unknown, mut tabs) = (false, false);
    for declaration in value.split(';').filter(|d| !d.trim().is_empty()) {
        let name = declaration
            .split_once(':')
            .map_or("", |(name, _)| name.trim())
            .to_ascii_lowercase();
        if TAB_PROPERTIES.contains(&name.as_str()) {
            tabs = true;
        } else if !PROPERTIES.contains(&name.as_str()) {
            unknown = true;
        }
    }
    (unknown, tabs)
}

// The text of a description that can hold additions: the long text or the outline text.
struct Section<'a> {
    name: &'static str,
    body: Element<'a>,
    short: bool,
    // OutlTSA of an outline text that stands without a long text.
    standalone: bool,
}

fn section(
    part: &Section<'_>,
    full: Option<&central::CompleteText>,
    labels: &mut HashSet<(bool, String)>,
    out: &mut Findings,
) {
    let (mut owner, mut bidder) = (false, false);
    // The findings on single additions follow those on the text as a whole.
    let mut additions = out.fresh();
    walk(part.name, part.body, &mut |trail| {
        let Some((_, Element::TextComplement(entry))) = trail.last() else {
            return;
        };
        let at = At::of(entry.at);
        let kind = entry.kind.as_deref();
        owner |= kind == Some("Owner");
        bidder |= kind == Some("Bidder");
        if part.short && kind == Some("Bidder") {
            additions.report(at, &generated::TEXT_SHORT_BIDDER);
        }
        if let Some(id) = &entry.mark_lbl {
            let (negative, digits) = label(id.lexical());
            if !labels.insert((negative, digits.to_owned())) {
                additions.report(at, &generated::TEXT_LABEL);
            }
        }
    });
    let marked = |value: Option<&String>| value.map(String::as_str) == Some("Yes");
    let tsa = marked(full.and_then(|f| f.compl_tsa.as_ref()));
    let tsb = marked(full.and_then(|f| f.compl_tsb.as_ref()));
    let at = At::of(part.body.at());
    if part.short && (owner || bidder) {
        if full.is_some() {
            if !tsb {
                out.report(at, &generated::TEXT_OUTLINE_V31);
            }
            if !tsa {
                out.report(at, &generated::TEXT_OUTLINE_V32);
            }
        } else if !part.standalone {
            out.report(at, &generated::TEXT_SHORT_V31);
            out.report(at, &generated::TEXT_SHORT);
        }
    } else {
        if owner && !tsa {
            out.report(at, &generated::TEXT_OWNER_V31);
            out.report(at, &generated::TEXT_OWNER);
        }
        if bidder && !tsb {
            out.report(at, &generated::TEXT_BIDDER_V31);
            out.report(at, &generated::TEXT_BIDDER);
        }
    }
    out.append(additions);
}

fn description(desc: &central::Description, out: &mut Findings) {
    // BVBS AVA X81 repeats MarkLbl across items. Both texts share one Description.
    let mut labels = HashSet::new();
    let full = desc.complete_text.as_deref();
    if let Some(detail) = full.and_then(|n| n.detail_txt.as_deref()) {
        let part = Section {
            name: "DetailTxt",
            body: Element::BoQText(detail),
            short: false,
            standalone: false,
        };
        section(&part, full, &mut labels, out);
    }
    let outline = full.map_or(desc.outline_text.as_deref(), |f| f.outline_text.as_deref());
    if let Some(body) = outline.and_then(|n| n.outl_txt.as_deref()) {
        let part = Section {
            name: "OutlTxt",
            body: Element::OutlTxt(body),
            short: true,
            standalone: outline.and_then(|n| n.outl_tsa.as_deref()) == Some("Yes"),
        };
        section(&part, full, &mut labels, out);
    }
}

pub(super) fn check(root: &central::Root, profile: Profile, out: &mut Findings) {
    let family = profile.family.as_str();
    // GAEB 3.2 §10.2, 3.3/3.4 §§10.1–10.3.2: X50 and X51 also describe
    // cost elements (ECBody) outside the BoQ with the same texts.
    let costing = profile.family == crate::Family::ElementalCosting;
    // The findings on styles follow those on all descriptions.
    let mut styles = out.fresh();
    let (name, element) = root.element();
    walk(name, element, &mut |trail| {
        let Some(&(_, node)) = trail.last() else {
            return;
        };
        if let Element::Description(desc) = node
            && trail.get(1).is_some_and(|(n, _)| *n == family)
            && (costing || matches!(trail.get(2), Some((_, Element::BoQ(_)))))
        {
            description(desc, out);
        }
        node.attributes(&mut |key, value| {
            if key != "style" {
                return;
            }
            let (unknown, tabs) = style(value);
            if unknown || tabs {
                styles.report(At::of(node.at()), &generated::TEXT_STYLE_V31);
            }
            if unknown {
                styles.report(At::of(node.at()), &generated::TEXT_STYLE);
            }
        });
    });
    out.append(styles);
}
