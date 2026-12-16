//! Reads takeoff entries from X31 or a bill and checks an X31 against its source bill by OZ.

use super::{
    Decimal, Diagnostic, Document, Edition, Node, Profile, Sequence, child, edition, entry, level,
    parse, required,
};
use crate::{
    measurement::{QtyDeterm, pair},
    transition,
    translator::{
        items,
        numbering::{breakdown, declarations},
        scalar,
    },
};
use std::collections::BTreeMap;

pub(super) fn assignment(row: &str, field: Node<'_, '_>, ns: &str) -> String {
    let mut key = row.to_owned();
    for part in field.descendants().filter(Node::is_element) {
        key.push('\0');
        key.push_str(part.tag_name().name());
        key.push('\0');
        let text = scalar(part).unwrap_or_default();
        // GAEB 3.3/2021 §7.4.3, 3.3/2023 and 3.4 §7.5.3, tgCtlgAssignQuantity.
        // The same decimal can denote a percentage or an absolute quantity.
        if part.has_tag_name((ns, "Quantity")) {
            if let Some(kind) = part.attribute("Type") {
                key.push_str(kind);
                key.push('\0');
            }
            if let Some(number) = Decimal::parse(&text) {
                key.push_str(&number.value().normalized().to_string());
                continue;
            }
        }
        key.push_str(&text);
    }
    key
}

fn field(node: Node<'_, '_>, name: &str) -> Option<String> {
    let value = scalar(child(node, name)?)?;
    if name == "Length"
        && let Ok(n) = value.trim().parse::<u8>()
    {
        return Some(n.to_string());
    }
    Some(value)
}

// Preserve field-level diagnostics even when a declaration cannot be projected.
fn unparsed_changes(
    root: Node<'_, '_>,
    source: Profile,
    reply: &Document,
) -> Result<Vec<[bool; 4]>, Diagnostic> {
    let bill = required(required(root, source.family.as_str())?, "BoQ")?;
    let header = required(bill, "BoQInfo")?;
    let xml = parse(reply)?;
    let target = required(required(xml.root_element(), "QtyDeterm")?, "BoQ")?;
    Ok(declarations(header)
        .zip(declarations(target))
        .map(|(a, b)| pair::LEVEL_FIELDS.map(|name| field(a, name) != field(b, name)))
        .collect())
}

fn offsets(node: Node<'_, '_>) -> [usize; 4] {
    pair::LEVEL_FIELDS.map(|name| {
        child(node, name)
            .filter(|field| !field.children().any(|n| n.is_element()))
            .unwrap_or(node)
            .range()
            .start
    })
}

pub(super) fn read(
    root: Node<'_, '_>,
    profile: Profile,
    embedded_only: bool,
) -> Result<QtyDeterm, Diagnostic> {
    let ns = profile.namespace;
    let group = required(root, profile.family.as_str())?;
    let bill = required(group, "BoQ")?;
    let standalone = profile.phase == "31";
    let header = if standalone {
        bill
    } else {
        required(bill, "BoQInfo")?
    };
    let project = child(if standalone { group } else { root }, "PrjInfo");
    let reference = if standalone {
        Some(bill)
    } else {
        child(group, "AwardInfo")
    };
    let mut references = BTreeMap::new();
    for (node, key, name) in [
        (project, "NamePrj", "RefPrjName"),
        (project, "PrjID", "RefPrjID"),
        (Some(header), "Name", "RefBoQName"),
        (reference, "BoQID", "RefBoQID"),
        (child(group, "OWN"), "AwardNo", "AwardNo"),
    ] {
        if let Some(value) = node.and_then(|n| child(n, if standalone { name } else { key })) {
            references.insert(
                name,
                (value.range().start, scalar(value).unwrap_or_default()),
            );
        }
    }
    // GAEB 3.2–3.4 §§7.1, 7.2.1, 7.5.2. Embedded methods belong to BoQInfo.
    let scope = if standalone { group } else { header };
    let info = child(scope, "QtyDetermInfo").unwrap_or(scope);
    let method = child(info, "MethodDescription");
    let edition = method.and_then(edition);
    let levels = breakdown(header, profile);
    let fallback: Vec<_>;
    let sequence = if edition == Some(Edition::Reb1979) {
        let order = if let Some(levels) = &levels {
            levels
        } else {
            fallback = declarations(header).filter_map(level).collect();
            &fallback
        };
        Sequence::new(order)
    } else {
        None
    };
    let entries = items(bill, ns)
        .filter(|n| !embedded_only || child(*n, "QtyDeterm").is_some())
        .map(|n| entry(n, ns, sequence.as_ref()))
        .collect::<Result<_, _>>()?;
    Ok(QtyDeterm {
        at: bill.range().start,
        references,
        info_at: info.range().start,
        method_at: method.map(|m| m.range().start),
        edition,
        levels,
        level_offsets: declarations(header).map(offsets).collect(),
        entries,
    })
}

impl<T: crate::TakeoffSource> crate::Translated<'_, T> {
    /// Check X31 against the source LV and any embedded takeoff data by complete OZ.
    ///
    /// # Errors
    /// Requires readable bills of the same version and an X31 response.
    pub fn check_measurements(&self, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = reply.identified()?;
        if source.version != target.version
            || target.phase != "31"
            || transition::find(source.phase.as_str(), target.phase.as_str()).is_none()
        {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "expected an LV and X31 of the same version",
            )
            .into());
        }
        let xml = parse(self.source)?;
        let bill = super::project(xml.root_element(), source)?;
        let response = crate::Translated::<crate::QtyDeterm>::try_from(reply)?.data;
        let unparsed = if bill.levels.is_some() && response.levels.is_some() {
            vec![]
        } else {
            unparsed_changes(xml.root_element(), source, reply)?
        };
        let issues = reply.report(pair::check(&bill, response, unparsed));
        Ok(Document::with_header(issues, reply, &[self.source]))
    }
}
