//! X83Z and X84Z to X86ZR framework agreement, and its check against both.
use super::{
    Derivation, Input, calendar,
    time::{award_of, lines, nonempty, project},
};
use crate::{
    At, Decimal, Diagnostic, Document, IssueData, TimeAward,
    award::framework::{self, Record, Terms},
};
use std::{collections::HashMap, fmt::Write};

// The value of a field as the checks compare it: numbers by value, text as
// written.
fn value(name: &str, text: &str) -> String {
    if matches!(
        name,
        "UP" | "PredQty" | "PredIT" | "Markup" | "BidUpDownPct" | "MinContrVal" | "MinContrAwd"
    ) && let Some(number) = Decimal::parse(text)
    {
        return number.value().normalized().to_plain_string();
    }
    text.to_owned()
}

// The content of an element with element content. Element arity and NUL
// separators distinguish rich text structures even when their plain text
// matches. NUL is excluded by XML 1.0 §2.2.
fn content(name: &'static str, element: c::Element<'_>) -> String {
    let mut out = String::new();
    cm::walk(name, element, &mut |trail| {
        let Some(&(name, element)) = trail.last() else {
            return;
        };
        let mut attrs = Vec::new();
        element.attributes(&mut |n, v| attrs.push((n, v)));
        attrs.sort_unstable();
        let mut count = 0_usize;
        element.children(&mut |_, _| count = count.saturating_add(1));
        let _ = write!(out, "\0{count}:{name}:{attrs:?}\0");
        element.values(&mut |n, v| {
            if v.trim().is_empty() {
                return;
            }
            if n.is_empty() {
                out.push_str(v);
            } else {
                let _ = write!(out, "\0{n}={v}");
            }
        });
    });
    out
}

// The fields `names` of an element, by name and occurrence.
fn fields(out: &mut Terms, parent: c::Element<'_>, names: &[&'static str]) {
    let origin = parent.at();
    let mut seen: HashMap<&'static str, usize> = HashMap::new();
    let mut next = |name: &'static str| {
        let index = seen.entry(name).or_default();
        let current = *index;
        *index = index.saturating_add(1);
        current
    };
    parent.values(&mut |name, text| {
        if names.contains(&name) {
            let i = next(name);
            out.insert((name, i), (At::child(origin, name), value(name, text)));
        }
    });
    parent.children(&mut |name, child| {
        if names.contains(&name) {
            let i = next(name);
            out.insert((name, i), (At::of(child.at()), content(name, child)));
        }
    });
}

fn contractor(award: &c::Award) -> Terms {
    let mut contractor = Terms::new();
    if let Some(address) = award.ctr.as_deref().and_then(|ctr| ctr.address.as_deref()) {
        fields(
            &mut contractor,
            c::Element::Address(address),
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
    let award = award_of(doc)?;
    let missing =
        |at: Origin, name: &str| doc.at(At::of(at), "gaeb.missing", format!("missing {name}"));
    let info = award
        .award_info
        .as_deref()
        .ok_or_else(|| missing(award.at, "AwardInfo"))?;
    let boq = award
        .boq
        .as_deref()
        .ok_or_else(|| missing(award.at, "BoQ"))?;
    let mut header = Terms::new();
    fields(
        &mut header,
        c::Element::AwardInfo(info),
        &["Cat", "Cur", "BidDate"],
    );
    if let Some(master) = info.mast_agr_info.as_deref() {
        fields(
            &mut header,
            c::Element::MastAgrInfo(master),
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
    let bill_info = boq
        .boq_info
        .as_deref()
        .ok_or_else(|| missing(boq.at, "BoQInfo"))?;
    fields(
        &mut header,
        c::Element::BoQInfo(bill_info),
        &["Name", "LblBoQ", "Ctlg", "CtlgAssign"],
    );
    if let Some(address) = award.own.as_deref().and_then(|own| own.address.as_deref()) {
        header.insert(
            ("OWN", 0),
            (
                At::of(address.at),
                content("Address", c::Element::Address(address)),
            ),
        );
    }
    fields(&mut header, c::Element::Award(award), &["CnstSite"]);
    remarks(&mut header, boq);
    Ok(Record {
        bill: project(doc, award)?,
        header,
        contractor: contractor(award),
        entries: line_terms(boq),
    })
}

// The remarks of the bill, in order, as terms of the agreement.
fn remarks(header: &mut Terms, boq: &c::BoQ) {
    let mut remarks = 0_usize;
    cm::walk("BoQ", c::Element::BoQ(boq), &mut |trail| {
        if let Some(&(name @ "Remark", element)) = trail.last() {
            header.insert(
                ("Remark", remarks),
                (At::of(element.at()), content(name, element)),
            );
            remarks = remarks.saturating_add(1);
        }
    });
}

// The agreed terms of each line, by its ID.
fn line_terms(boq: &c::BoQ) -> HashMap<String, Terms> {
    let mut entries = HashMap::new();
    lines(boq, &mut |trail, _| {
        let Some(&(_, line)) = trail.last() else {
            return;
        };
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
        entries.insert(
            cm::attribute(line, "ID").unwrap_or_default().to_owned(),
            terms,
        );
    });
    entries
}

impl crate::Translated<'_, crate::central::Award> {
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

// --- On the central model ----------------------------------------------------

use super::derive::{Derive, Edit, Edits, plan};
use crate::award::time::Kind;
use crate::generated::central as c;
use crate::model::{self as cm, Origin};
use crate::translator::award::framework_item;

// The priced lines of a bill by their ID.
fn priced_lines(root: &c::Root) -> Vec<(Option<&str>, Kind, c::Element<'_>)> {
    let mut out = Vec::new();
    let (name, element) = root.element();
    let mut in_bill = false;
    cm::walk(name, element, &mut |trail| {
        let Some(&(tag, element)) = trail.last() else {
            return;
        };
        in_bill = trail.iter().any(|&(t, _)| t == "BoQ");
        if !in_bill {
            return;
        }
        let kind = match tag {
            "BoQCtgy" => Some(Kind::Category),
            "Item" => Some(Kind::Item),
            other => framework_item(other),
        };
        if let Some(kind) = kind {
            out.push((cm::attribute(element, "ID"), kind, element));
        }
    });
    out
}

impl Document {
    // GAEB 3.2–3.4 §5.2, X86ZR tgAwardInfo and tgMastAgrInfo: the framework
    // agreement of an X83Z and the selected X84Z.
    pub(super) fn time_award(
        &self,
        route: &'static super::Transition,
        data: &IssueData<'_>,
        missing: &str,
        selection: Option<(&Document, &TimeAward)>,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        derive.cover(&["Time", "ProgName", "ProgSystem"]);
        let empty = TimeAward::default();
        let terms = selection.map_or(&empty, |(_, terms)| terms);
        let (time, program) =
            derive.time_stamp(terms.time.as_deref(), terms.program_name.as_deref())?;
        let error = |at: Origin, code: &'static str, message: &str| {
            self.at(At::of(at), code, message.into())
        };
        let award = award_of(self)?;
        let source = award.at;
        let info = award
            .award_info
            .as_deref()
            .ok_or_else(|| error(source, "gaeb.missing", "missing AwardInfo"))?;
        let master = info
            .mast_agr_info
            .as_deref()
            .ok_or_else(|| error(info.at, "gaeb.missing", "missing MastAgrInfo"))?
            .at;
        let info = info.at;
        let signed = nonempty(terms.agreement_date.as_deref());
        if let Some(value) = signed {
            if !calendar(value) {
                return Err(error(master, "phase.agreement-date", "invalid MastAgrDate"));
            }
        } else {
            derive
                .open
                .push(error(master, "phase.agreement-date", "missing MastAgrDate"));
        }
        let mut edits = Edits::new();
        plan(
            &mut edits,
            master,
            Edit::Set("MastAgrDate", signed.map(str::to_owned)),
        );
        if let Some((bid, _)) = selection {
            self.selected_bid(route, bid, source, info, &mut edits)?;
        } else {
            derive.open.push(error(source, "phase.bid", missing));
        }
        derive.transfer();
        derive.edit(edits);
        derive.header(time.as_deref(), program.as_deref())?;
        derive.award_phase()?;
        derive.finish()
    }
}

impl Document {
    // The terms and prices of the selected X84Z.
    fn selected_bid<'m>(
        &'m self,
        route: &super::Transition,
        bid: &'m Document,
        source: Origin,
        info: Origin,
        edits: &mut Edits<'m>,
    ) -> Result<(), Diagnostic> {
        if let Some(error) = crate::Translated::<crate::central::Award>::try_from(self)?
            .check_time_bid(bid)?
            .into_iter()
            .next()
        {
            return Err(error);
        }
        let reply = bid
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        let missing = |name: &str| {
            bid.at(
                crate::At::from(0),
                "gaeb.missing",
                format!("missing {name}"),
            )
        };
        let answer = reply
            .gaeb()
            .and_then(|g| g.award.as_deref())
            .ok_or_else(|| missing("Award"))?;
        let answer_info = answer
            .award_info
            .as_deref()
            .ok_or_else(|| missing("AwardInfo"))?;
        for &key in route.transfer.copies("Award") {
            plan(edits, source, Edit::Copy(c::Element::Award(answer), key));
        }
        for &key in route.transfer.copies("AwardInfo") {
            plan(
                edits,
                info,
                Edit::Copy(c::Element::AwardInfo(answer_info), key),
            );
        }
        let prices: HashMap<&str, c::Element<'_>> = priced_lines(reply)
            .into_iter()
            .filter_map(|(id, _, element)| Some((id?, element)))
            .collect();
        let request = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        for (id, kind, element) in priced_lines(request) {
            if let Some(&answer) = id.and_then(|id| prices.get(id)) {
                plan(edits, element.at(), Edit::Copy(answer, kind.field()));
            }
        }
        Ok(())
    }
}
