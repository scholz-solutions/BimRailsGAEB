//! X83Z and X84Z to X86ZR framework agreement, and its check against both.
use super::{
    Derivation, Input, Node, Writer, calendar, member, parse, scalar,
    time::{lines, nonempty, project},
};
use crate::{
    Decimal, Diagnostic, Document, IssueData, TimeAward,
    award::framework::{self, Record, Terms},
    translator::{error, fields::required},
};
use std::{collections::HashMap, fmt::Write};

pub(super) fn content(node: Node<'_, '_>) -> String {
    if matches!(
        node.tag_name().name(),
        "UP" | "PredQty" | "PredIT" | "Markup" | "BidUpDownPct" | "MinContrVal" | "MinContrAwd"
    ) && let Some(number) = scalar(node).as_deref().and_then(Decimal::parse)
    {
        return number.value().normalized().to_plain_string();
    }
    if let Some(value) = scalar(node) {
        return value;
    }
    // Element arity and NUL separators distinguish rich text structures
    // even when their plain text matches. NUL is excluded by XML 1.0 §2.2.
    let mut value = String::new();
    for child in node.descendants() {
        if child.is_element() {
            let mut attrs: Vec<_> = child
                .attributes()
                .filter(|a| a.namespace().is_none())
                .map(|a| (a.name(), a.value()))
                .collect();
            attrs.sort_unstable();
            let _ = write!(
                value,
                "\0{}:{}:{attrs:?}\0",
                child.children().filter(Node::is_element).count(),
                child.tag_name().name()
            );
        } else if child.is_text()
            && let Some(s) = child.text().filter(|s| !s.trim().is_empty())
        {
            value.push_str(s);
        }
    }
    value
}

fn fields(out: &mut Terms, parent: Node<'_, '_>, names: &[&'static str]) {
    let ns = parent.tag_name().namespace();
    for &key in names {
        for (i, node) in parent
            .children()
            .filter(|n| {
                n.is_element() && n.tag_name().namespace() == ns && n.tag_name().name() == key
            })
            .enumerate()
        {
            out.insert((key, i), (node.range().start, content(node)));
        }
    }
}

fn contractor(award: Node<'_, '_>) -> Terms {
    let mut contractor = Terms::new();
    if let Some(address) = member(award, "CTR").and_then(|ctr| member(ctr, "Address")) {
        fields(
            &mut contractor,
            address,
            &[
                "Name1",
                "Name2",
                "Name3",
                "Name4",
                "Street",
                "PCode",
                "City",
                "Country",
                "Phone",
                "Fax",
                "Email",
                "Bank",
                "Contact",
                "ILN",
                "CtlgAssign",
                "VATID",
            ],
        );
    }
    contractor
}

fn record(doc: &Document) -> Result<Record, Diagnostic> {
    let ns = doc.identified()?.namespace;
    let xml = parse(doc)?;
    let award = required(xml.root_element(), "Award")?;
    let info = required(award, "AwardInfo")?;
    let boq = required(award, "BoQ")?;
    let mut header = Terms::new();
    fields(&mut header, info, &["Cat", "Cur", "BidDate"]);
    if let Some(master) = member(info, "MastAgrInfo") {
        fields(
            &mut header,
            master,
            &[
                "BidUpDown",
                "MastAgrLbl",
                "Descrip",
                "MastAgrBeg",
                "MastAgrEnd",
                "MastAgrNo",
                "MinContrVal",
                "MinContrAwd",
                "AwardAgencyAdr",
                "CostResponsible",
            ],
        );
    }
    fields(
        &mut header,
        required(boq, "BoQInfo")?,
        &["Name", "LblBoQ", "Ctlg", "CtlgAssign"],
    );
    if let Some(node) = member(award, "OWN").and_then(|own| member(own, "Address")) {
        header.insert(("OWN", 0), (node.range().start, content(node)));
    }
    fields(&mut header, award, &["CnstSite"]);
    for (i, node) in boq
        .descendants()
        .filter(|n| n.has_tag_name((ns, "Remark")))
        .enumerate()
    {
        header.insert(("Remark", i), (node.range().start, content(node)));
    }
    let entries = lines(boq, ns)
        .map(|(line, _)| {
            let mut terms = Terms::new();
            fields(
                &mut terms,
                line,
                &[
                    "UP",
                    "QU",
                    "PredQty",
                    "PredIT",
                    "Markup",
                    "BidUpDownPct",
                    "Description",
                    "LblTx",
                    "CtlgAssign",
                ],
            );
            (line.attribute("ID").unwrap_or_default().to_owned(), terms)
        })
        .collect();
    Ok(Record {
        bill: project(award, ns)?,
        header,
        contractor: contractor(award),
        entries,
    })
}

impl crate::Translated<'_, crate::Award> {
    /// Combine this X83Z with the selected X84Z to issue the framework agreement X86ZR.
    ///
    /// # Errors
    /// Rejects inconsistent offers and invalid dates or file metadata.
    pub fn award_time_bid(
        &self,
        data: &IssueData<'_>,
        bid: &Document,
        award: &TimeAward,
    ) -> Result<Derivation, crate::Error> {
        self.source.transfer(
            crate::transition::TIME_AWARD,
            data,
            Input::Framework(bid, award),
        )
    }

    /// Check an X86ZR against this X83Z and the successful X84Z offer.
    ///
    /// # Errors
    /// Requires readable bills of the corresponding phases and the same GAEB version.
    pub fn check_time_award(
        &self,
        bid: &Document,
        contract: &Document,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let target = contract.identified()?;
        if target.phase != crate::transition::TIME_AWARD.target
            || target.version != self.source.identified()?.version
        {
            return Err(
                Diagnostic::unlocated("gaeb.phase", "expected X86ZR of the same version").into(),
            );
        }
        let mut errors = self.check_time_bid(bid)?;
        errors.extend(
            framework::check(record(self.source)?, record(bid)?, &record(contract)?)
                .into_iter()
                .map(|i| contract.diagnostic(i)),
        );
        Ok(Document::with_header(errors, contract, &[self.source, bid]))
    }
}

impl<'a> Writer<'a> {
    // GAEB 3.2–3.4 §5.2, X86ZR tgAwardInfo and tgMastAgrInfo.
    pub(super) fn framework(
        &mut self,
        root: Node<'a, 'a>,
        missing: &str,
        selection: Option<(&Document, &TimeAward, Node<'a, 'a>)>,
    ) -> Result<(), Diagnostic> {
        let empty = TimeAward::default();
        let data = selection.map_or(&empty, |(_, data, _)| data);
        self.time_header(root, data.time.as_deref(), data.program_name.as_deref())?;
        let source = required(root, "Award")?;
        let info = required(source, "AwardInfo")?;
        let master = required(info, "MastAgrInfo")?;
        let signed = nonempty(data.agreement_date.as_deref());
        if let Some(value) = signed {
            if !calendar(value) {
                return Err(error(master, "phase.agreement-date", "invalid MastAgrDate"));
            }
        } else {
            self.open
                .push(error(master, "phase.agreement-date", "missing MastAgrDate"));
        }
        self.replace(master, "MastAgrDate", signed);
        let Some((bid, _, xml)) = selection else {
            self.open.push(error(source, "phase.bid", missing));
            return Ok(());
        };
        if let Some(error) = crate::Translated::<crate::Award>::try_from(self.source)?
            .check_time_bid(bid)?
            .into_iter()
            .next()
        {
            return Err(error);
        }
        let reply = required(xml, "Award")?;
        self.copy_fields(source, reply);
        self.copy_fields(info, required(reply, "AwardInfo")?);
        let ns = bid.identified()?.namespace;
        let prices: HashMap<_, _> = lines(required(reply, "BoQ")?, ns)
            .filter_map(|(n, _)| Some((n.attribute("ID")?, n)))
            .collect();
        for (line, kind) in lines(
            required(source, "BoQ")?,
            self.source.identified()?.namespace,
        ) {
            if let Some(answer) = line.attribute("ID").and_then(|id| prices.get(id)) {
                self.copy(line, *answer, kind.field());
            }
        }
        Ok(())
    }
}
