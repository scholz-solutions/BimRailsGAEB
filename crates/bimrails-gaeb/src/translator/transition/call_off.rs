use super::{
    Derivation, Inputs, Node, Writer, calendar, escape, field, member, parse, scalar,
    time::{lines, nonempty, project, project_services},
};
use crate::{
    CallOff, Decimal, Diagnostic, Document, IssueData, Profile,
    award::{
        Issue,
        call_off::{self, Entry, Selection},
        time::{Bill, Kind},
    },
    translator::{
        award::{alternative, required, text, unselected},
        error,
    },
};
use std::fmt::Write;

// GAEB 3.2–3.4 §§5.1, 5.3 and X86 tgAwardInfo. MastAgrInfo is specific
// to framework agreements. An ordinary X86 does not authorize call-offs.
fn framework(award: Node<'_, '_>, profile: Profile) -> Result<Bill, Diagnostic> {
    if profile.phase == crate::transition::TIME_AWARD.target {
        return project(award, profile.namespace);
    }
    if member(award, "AwardInfo")
        .and_then(|n| member(n, "MastAgrInfo"))
        .is_none()
    {
        return Err(error(
            award,
            "phase.transition",
            "X86 call-offs require a framework agreement (MastAgrInfo, GAEB §5.1)",
        ));
    }
    // GAEB §§4.5.1–4.5.2, X86 tgItem/NotAppl and tgBoQCtgy/NotApplBoQ.
    project_services(award, profile.namespace, |node| {
        !unselected(node)
            && !alternative(node, "ALNSerNo")
            && text(node, "NotAppl").as_deref() != Some("Yes")
            && text(node, "ProvisAccpt").as_deref() != Some("No")
    })
}

impl Document {
    /// Issue X86ZE for selected services under this X86 or X86ZR framework.
    ///
    /// # Errors
    /// Rejects inconsistent service IDs, references, values and dates.
    pub fn prepare_call_off(
        &self,
        data: &IssueData<'_>,
        order: &CallOff,
    ) -> Result<Derivation, Diagnostic> {
        self.transfer(
            crate::transition::CALL_OFF,
            data,
            Inputs {
                call_off: Some(order),
                ..Inputs::default()
            },
        )
    }

    /// Check X86ZE services, quantities and surcharge references against this framework.
    ///
    /// # Errors
    /// Requires an X86 or X86ZR framework and X86ZE of the same version.
    pub fn check_call_off(&self, order: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let source = self.identified()?;
        let target = order.identified()?;
        if target.phase != crate::transition::CALL_OFF.target
            || source.version != target.version
            || !crate::transition::CALL_OFF.accepts(source.phase)
        {
            return Err(order.at(
                0,
                "gaeb.phase",
                "expected X86 or X86ZR and X86ZE of the same version".into(),
            ));
        }
        let source_xml = parse(self)?;
        let target_xml = parse(order)?;
        let award = required(target_xml.root_element(), "Award")?;
        let entries: Vec<_> = lines(required(award, "BoQ")?, target.namespace)
            .filter(|(_, kind)| *kind != Kind::Category)
            .map(|(line, _)| entry(line, target.namespace))
            .collect();
        let issues = call_off::check(
            &framework(required(source_xml.root_element(), "Award")?, source)?,
            &project(award, target.namespace)?,
            &entries,
        );
        Ok(issues
            .into_iter()
            .map(|i| order.at(i.offset, i.code, i.message))
            .collect())
    }
}

fn entry(node: Node<'_, '_>, ns: &str) -> Entry {
    let wic = member(node, "Description").and_then(|d| member(d, "WICNo"));
    let value = member(
        node,
        if node.tag_name().name() == "MaterialItem" {
            "PredIT"
        } else {
            "Qty"
        },
    );
    Entry {
        original: (
            wic.unwrap_or(node).range().start,
            wic.and_then(scalar).unwrap_or_default(),
        ),
        value: value.map(|v| {
            (
                v.range().start,
                scalar(v).as_deref().and_then(Decimal::parse),
            )
        }),
        references: node
            .children()
            .filter(|n| n.has_tag_name((ns, "RefItem")))
            .map(|r| {
                (
                    r.range().start,
                    r.attribute("IDRef").unwrap_or_default().to_owned(),
                )
            })
            .collect(),
    }
}

// XML 1.0 §2.3 NameStartChar and NameChar, excluding ':' for xs:ID.
fn name(id: &str) -> bool {
    static ID: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| {
        const FIRST: &str = concat!(
            r"a-zA-Z_\x{C0}-\x{D6}\x{D8}-\x{F6}\x{F8}-\x{2FF}\x{370}-\x{37D}\x{37F}-\x{1FFF}",
            r"\x{200C}-\x{200D}\x{2070}-\x{218F}\x{2C00}-\x{2FEF}\x{3001}-\x{D7FF}",
            r"\x{F900}-\x{FDCF}\x{FDF0}-\x{FFFD}\x{10000}-\x{EFFFF}"
        );
        const EXTRA: &str = r"0-9.\-\x{B7}\x{300}-\x{36F}\x{203F}-\x{2040}";
        regex::Regex::new(&format!("^[{FIRST}][{FIRST}{EXTRA}]*$")).ok()
    });
    ID.as_ref().is_some_and(|p| p.is_match(id))
}

// X86ZE restricts tgItem to Qty and Description/WICNo. The text and price
// of §5.3 remain in the framework identified by the original OZ.
fn service(xml: &mut String, item: &Selection<'_>, number: usize, width: usize) {
    let tag = match item.kind {
        Kind::Item => "Item",
        Kind::Material => "MaterialItem",
        Kind::Hour => "HourItem",
        Kind::Markup => "MarkupItemCTR",
        Kind::OwnerMarkup => "MarkupItemOWN",
        Kind::Category => return,
    };
    let _ = write!(
        xml,
        r#"<{tag} ID="{}" RNoPart="{number:0width$}">"#,
        escape(item.id)
    );
    if let Some(q) = &item.line.quantity {
        field(xml, "Qty", q.lexical());
    }
    if let Some(q) = &item.line.material {
        field(xml, "PredIT", q.lexical());
    }
    for id in &item.line.references {
        let _ = write!(xml, r#"<RefItem IDRef="{}"/>"#, escape(id));
    }
    xml.push_str("<Description>");
    field(xml, "WICNo", &item.original);
    let _ = write!(xml, "</Description></{tag}>");
}

fn body(items: &[Selection<'_>], width: usize) -> String {
    let mut xml = String::from("<BoQBody><Itemlist>");
    let mut group = false;
    for (index, item) in items.iter().enumerate() {
        let special = item.kind != Kind::Item;
        if special != group {
            xml.push_str(if special {
                "<MastAgrItems>"
            } else {
                "</MastAgrItems>"
            });
            group = special;
        }
        service(&mut xml, item, (index + 1) * 10, width);
    }
    if group {
        xml.push_str("</MastAgrItems>");
    }
    xml.push_str("</Itemlist></BoQBody>");
    xml
}

impl<'a> Writer<'a> {
    // GAEB 3.2–3.4 §5.3, X86ZE tgAwardInfo, tgBoQInfo, tgCnstSite.
    fn order_dates(&mut self, award: Node<'a, 'a>, data: &CallOff) -> Result<(), Diagnostic> {
        let mut xml = String::from("<AwardInfo>");
        for (key, value) in [
            ("CnstStart", &data.start),
            ("CnstEnd", &data.end),
            ("ContrNo", &data.contract_number),
            ("ContrDate", &data.contract_date),
            ("Date", &data.bill_date),
        ] {
            let code = if key == "Date" {
                "phase.bill-date"
            } else {
                "phase.contract"
            };
            let Some(text) = nonempty(value.as_deref()) else {
                if !key.starts_with("Cnst") {
                    self.open
                        .push(error(award, code, &format!("missing X86ZE {key}")));
                }
                continue;
            };
            let valid = if key == "ContrNo" {
                text.chars().count() <= 20
            } else {
                calendar(text)
            };
            if !valid {
                return Err(error(award, code, &format!("invalid X86ZE {key}")));
            }
            if key != "Date" {
                field(&mut xml, key, text);
            }
        }
        xml.push_str("</AwardInfo>");
        self.generated(award, "AwardInfo", xml);
        self.generated(award, "IndivAgrInfo", "<IndivAgrInfo/>".into());
        Ok(())
    }

    // X86 tgOWN/AwardNo is optional, X86ZE tgOWN requires it.
    fn reference(
        &mut self,
        award: Node<'a, 'a>,
        data: &CallOff,
        number: &str,
    ) -> Result<(), Diagnostic> {
        let owner = required(award, "OWN")?;
        if let Some(value) = nonempty(data.award_number.as_deref()) {
            if value.chars().count() > 60 || (!number.trim().is_empty() && value != number) {
                return Err(error(
                    owner,
                    "phase.award",
                    "invalid or changed OWN/AwardNo",
                ));
            }
            self.replace(owner, "AwardNo", Some(value));
        } else if number.trim().is_empty() {
            self.replace(owner, "AwardNo", None);
        }
        Ok(())
    }

    fn sites(&mut self, award: Node<'a, 'a>, data: &CallOff) -> Result<(), Diagnostic> {
        let mut xml = String::new();
        if data.sites.is_empty() {
            self.open
                .push(error(award, "phase.site", "missing X86ZE CnstSite"));
        }
        for site in &data.sites {
            xml.push_str("<CnstSite><Address>");
            for (key, value, limit) in [
                ("Name1", &site.name, 40),
                ("Street", &site.street, 40),
                ("PCode", &site.postal_code, 20),
                ("City", &site.city, 40),
            ] {
                if value.chars().count() > limit {
                    return Err(error(
                        award,
                        "phase.site",
                        &format!("invalid CnstSite {key}"),
                    ));
                }
                if value.trim().is_empty() {
                    self.open.push(error(
                        award,
                        "phase.site",
                        &format!("missing CnstSite {key}"),
                    ));
                } else {
                    field(&mut xml, key, value);
                }
            }
            xml.push_str("</Address></CnstSite>");
        }
        self.generated(award, "CnstSite", xml);
        Ok(())
    }

    // GAEB 3.2–3.4 §5.3 and example 01 (2014-03): a new, flat OZ in
    // steps of ten. The original framework OZ is retained in WICNo.
    pub(super) fn call_off(
        &mut self,
        root: Node<'a, 'a>,
        data: &CallOff,
    ) -> Result<(), Diagnostic> {
        self.time_header(root, data.time.as_deref(), data.program_name.as_deref())?;
        let award = required(root, "Award")?;
        let source = framework(award, self.source.identified()?)?;
        self.reference(award, data, &source.award.1)?;
        self.order_dates(award, data)?;
        self.sites(award, data)?;
        let bill = required(award, "BoQ")?;
        let info = required(bill, "BoQInfo")?;
        let mut open = vec![];
        let diagnostic = |i: Issue| self.source.at(i.offset, i.code, i.message);
        let selected = data.select(&source, &mut open).map_err(diagnostic)?;
        self.open.extend(open.into_iter().map(diagnostic));
        if selected.iter().any(|s| !name(s.id)) {
            return Err(error(bill, "phase.id", "invalid X86ZE ID"));
        }
        let width = (selected.len().saturating_mul(10)).to_string().len().max(4);
        if width > 14 {
            return Err(error(bill, "phase.position", "X86ZE OZ exceeds 14 digits"));
        }
        let mut xml = String::from("<BoQInfo>");
        for &key in self.route.transfer.copies("BoQInfo") {
            if let Some(value) = text(info, key) {
                field(&mut xml, key, &value);
            }
        }
        if let Some(value) = nonempty(data.bill_date.as_deref()) {
            field(&mut xml, "Date", value);
        }
        xml.push_str("<BoQBkdn><Type>Item</Type>");
        if let Some((_, label)) = source
            .breakdown
            .iter()
            .find(|r| r.get("Type").is_some_and(|p| p.1 == "Item"))
            .and_then(|level| level.get("LblBoQBkdn"))
        {
            field(&mut xml, "LblBoQBkdn", label);
        }
        let _ = write!(
            xml,
            "<Length>{width}</Length><Num>Yes</Num></BoQBkdn></BoQInfo>"
        );
        self.generated(bill, "BoQInfo", xml);
        self.generated(bill, "BoQBody", body(&selected, width));
        Ok(())
    }
}
