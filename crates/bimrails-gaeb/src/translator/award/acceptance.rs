//! Reads invitation, bid and contract bills into records for the X86 award check.
//! The comparison itself lives in `crate::award::acceptance`.

use crate::Phase;
use crate::award::read::{passage, sub_number};
use crate::bill::{
    entry::{self, position_number},
    section::{self, adjustment, category_parts},
};
use crate::{
    At, Diagnostic, Document,
    award::Term,
    award::acceptance::{self, Addition, Entry, Fields, Record},
    generated::central::{self, Element},
    locations::Source,
    model::walk,
};

fn bidder(element: Element<'_>) -> bool {
    matches!(element, Element::TextComplement(c) if c.kind.as_deref() == Some("Bidder"))
}

// The text of an element, without the bidder's additions in it.
fn body(name: &'static str, element: Element<'_>) -> String {
    let mut out = String::new();
    walk(name, element, &mut |trail| {
        if trail.iter().any(|(_, e)| bidder(*e)) {
            return;
        }
        if let Some(&(_, e)) = trail.last() {
            e.values(&mut |_, text| {
                if !text.trim().is_empty() {
                    out.push_str(text);
                }
            });
        }
    });
    out
}

fn value(name: &str, text: &str) -> Term {
    if name == "SubDNo"
        && let Ok(n) = text.trim().parse::<u8>()
    {
        return Term::Text(n.to_string());
    }
    super::term(name, text.to_owned())
}

fn fields(element: Element<'_>) -> Fields {
    let at = element.at();
    let mut result = Fields {
        offset: at.start(),
        ..Fields::default()
    };
    element.values(&mut |name, text| {
        if !name.is_empty() {
            result
                .terms
                .insert(name.to_owned(), (At::child(at, name), value(name, text)));
        }
    });
    element.children(&mut |name, child| {
        if !matches!(name, "BoQBody" | "Totals" | "SubDescr") {
            result.terms.insert(
                name.to_owned(),
                (At::of(child.at()), Term::Text(body(name, child))),
            );
        }
    });
    result
}

fn party(award: &central::Award, address: Option<&central::Address>) -> Fields {
    address.map_or_else(
        || Fields {
            offset: award.at.start(),
            ..Fields::default()
        },
        |a| fields(Element::Address(a)),
    )
}

fn header(root: &central::GAEB, award: &central::Award, info: &central::BoQInfo) -> Fields {
    let mut result = Fields {
        offset: info.at.start(),
        ..Fields::default()
    };
    let parents = [
        (
            root.prj_info.as_deref().map(Element::PrjInfo),
            "NamePrj PrjID LblPrj",
        ),
        (award.award_info.as_deref().map(Element::AwardInfo), "Cur"),
        (Some(Element::BoQInfo(info)), "Name LblBoQ"),
    ];
    for (parent, keys) in parents {
        let Some(parent) = parent else {
            continue;
        };
        let at = parent.at();
        parent.values(&mut |name, text| {
            if keys.split_ascii_whitespace().any(|k| k == name) {
                result
                    .terms
                    .insert(name.to_owned(), (At::child(at, name), value(name, text)));
            }
        });
    }
    for (i, level) in info.boq_bkdn.iter().enumerate() {
        for (key, value) in fields(Element::BoQBkdn(level)).terms {
            result.terms.insert(format!("BoQBkdn/{i}/{key}"), value);
        }
    }
    result
}

fn ml(part: Option<&central::MLText>) -> Option<Element<'_>> {
    part.map(Element::MLText)
}

fn addition(gap: &central::TextComplement) -> Addition {
    let text =
        |name: &'static str, part: Option<Element<'_>>| part.map_or_default(|e| body(name, e));
    Addition {
        surrounding: [
            text("ComplCaption", ml(gap.compl_caption.as_deref())),
            text("ComplTail", ml(gap.compl_tail.as_deref())),
        ],
        // GAEB 2008-001, PerfNo 1003: Empty in X84 and X86 has different placeholder text.
        answer: gap.empty.is_none().then(|| {
            [
                text("ComplBody", ml(gap.compl_body.as_deref())),
                text(
                    "ComplBodyDec",
                    gap.compl_body_dec.as_deref().map(Element::ComplBodyDec),
                ),
                text(
                    "ComplBodyInt",
                    gap.compl_body_int.as_deref().map(Element::ComplBodyInt),
                ),
            ]
        }),
    }
}

// The bidder's additions in an element, by their positions.
fn gaps<'a>(
    name: &'static str,
    element: Element<'a>,
    f: &mut dyn FnMut(&'a central::TextComplement),
) {
    walk(name, element, &mut |trail| {
        if let Some((_, Element::TextComplement(c))) = trail.last()
            && c.kind.as_deref() == Some("Bidder")
        {
            f(c);
        }
    });
}

fn detail(element: Element<'_>, description: Option<&central::Description>) -> Fields {
    let mut result = fields(element);
    let Some(desc) = description else {
        return result;
    };
    gaps("Description", Element::Description(desc), &mut |gap| {
        let Some(raw) = &gap.mark_lbl else {
            return;
        };
        let (negative, digits) = crate::rules::text::label(raw.lexical());
        let sign = if negative { "-" } else { "" };
        result
            .gaps
            .insert(format!("{sign}{digits}"), (gap.at.start(), addition(gap)));
    });
    result
}

fn item(entry: entry::Entry<'_>, omitted: bool, src: Source<'_>) -> Result<Fields, Diagnostic> {
    let (element, name) = match entry {
        entry::Entry::Item(x) => (Element::Item(x), "Item"),
        entry::Entry::Markup(x) => (Element::MarkupItem(x), "MarkupItem"),
    };
    let mut result = detail(element, entry.description());
    result.omitted = omitted;
    if let Some(item) = entry.item() {
        for part in &item.sub_descr {
            result.parts.push(Entry {
                key: sub_number(part, src)?,
                fields: detail(Element::SubDescr(part), part.description.as_deref()),
            });
        }
        for (i, part) in item.qty_split.iter().enumerate() {
            if let Some(q) = &part.qty {
                result.terms.insert(
                    format!("QtySplit/{i}"),
                    (At::child(part.at, "Qty"), value("Qty", q.lexical())),
                );
            }
        }
    }
    result.terms.insert(
        "kind".into(),
        (At::of(entry.at()), Term::Text(name.to_owned())),
    );
    Ok(result)
}

fn record(
    root: &central::GAEB,
    profile: crate::Profile,
    src: Source<'_>,
) -> Result<Record, Diagnostic> {
    let award = root
        .award
        .as_deref()
        .ok_or_else(|| src.error(At::of(root.at), "gaeb.missing", "missing Award"))?;
    let bill = award
        .boq
        .as_deref()
        .ok_or_else(|| src.error(At::of(award.at), "gaeb.missing", "missing BoQ"))?;
    let info = bill
        .boq_info
        .as_deref()
        .ok_or_else(|| src.error(At::of(bill.at), "gaeb.missing", "missing BoQInfo"))?;
    let mut record = Record {
        header: header(root, award, info),
        contractor: party(award, award.ctr.as_ref().and_then(|c| c.address.as_deref())),
        owner: party(award, award.own.as_ref().and_then(|o| o.address.as_deref())),
        items: vec![],
        passages: vec![],
        additions: std::collections::HashMap::new(),
        groups: vec![],
        adjustments: vec![],
    };
    let mut failure = None;
    walk("BoQ", Element::BoQ(bill), &mut |trail| {
        if failure.is_none()
            && let Err(e) = visit(&mut record, trail, profile, src)
        {
            failure = Some(e);
        }
    });
    match failure {
        Some(e) => Err(e),
        None => Ok(record),
    }
}

// One element of the bill: a passage, a group with its totals, or a position.
fn visit(
    record: &mut Record,
    trail: &crate::model::Trail<'_>,
    profile: crate::Profile,
    src: Source<'_>,
) -> Result<(), Diagnostic> {
    let Some(&(name, element)) = trail.last() else {
        return Ok(());
    };
    let parent = trail.len().checked_sub(2).and_then(|i| trail.get(i));
    match element {
        Element::Remark(_) | Element::PerfDescr(_)
            if parent.is_some_and(|(p, _)| matches!(*p, "BoQBody" | "Itemlist")) =>
        {
            if profile.phase == Phase::X86
                && let Some(part) = passage(
                    trail,
                    profile,
                    record.items.len(),
                    record.groups.len().saturating_sub(1),
                    src,
                )?
            {
                record.passages.push(part);
            }
            gaps(name, element, &mut |gap| {
                record.additions.insert(gap.at.start(), addition(gap));
            });
        }
        Element::BoQInfo(_) | Element::BoQCtgy(_) => group(record, trail, element, src)?,
        _ => {
            if let Some(entry) = entry::Entry::of(trail) {
                record.items.push(Entry {
                    key: position_number(trail, entry, src)?,
                    fields: item(entry, section::unselected(trail), src)?,
                });
            }
        }
    }
    Ok(())
}

fn group(
    record: &mut Record,
    trail: &crate::model::Trail<'_>,
    element: Element<'_>,
    src: Source<'_>,
) -> Result<(), Diagnostic> {
    let mut values = fields(element);
    let totals = match element {
        Element::BoQInfo(i) => i.totals.as_deref(),
        Element::BoQCtgy(c) => c.totals.as_deref(),
        _ => None,
    };
    if let Some(t) = totals {
        values.terms.extend(fields(Element::Totals(t)).terms);
    }
    record.groups.push(Entry {
        key: category_parts(trail, src)?,
        fields: values,
    });
    let change = totals.map(adjustment).transpose().map_err(|()| {
        src.error(
            At::of(totals.map_or(element.at(), |t| t.at)),
            "gaeb.adjustment",
            "tgTotals permits only one adjustment",
        )
    })?;
    record.adjustments.push(change.flatten());
    Ok(())
}

fn ordered(doc: &Document) -> Result<Record, Diagnostic> {
    let profile = doc.identified()?;
    let root = doc
        .central()
        .and_then(central::Root::gaeb)
        .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
    record(root, profile, doc.source())
}

impl crate::Translated<'_, crate::central::Award> {
    /// Compare an X86 with this X83 and the selected X84 or full X85.
    /// Bid violations refer to the bid. Award violations refer to the X86.
    ///
    /// # Errors
    /// Requires identifiable phases of the same version and unambiguous OZs.
    pub fn check_award(
        &self,
        bid: &Document,
        contract: &Document,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let quote = bid.identified()?;
        let target = contract.identified()?;
        if source.phase != Phase::X83
            || !matches!(quote.phase, Phase::X84 | Phase::X85)
            || target.phase != Phase::X86
        {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "expected invitation, offer and contract",
            )
            .into());
        }
        if source.version != quote.version || source.version != target.version {
            return Err(Diagnostic::unlocated(
                "award.version",
                "invitation, offer and contract must have the same version",
            )
            .into());
        }
        let errors = self.source.check_selected(bid)?;
        if !errors.is_empty() {
            return Ok(errors);
        }
        let basis = self.source.contract_terms(bid)?;
        let findings = acceptance::check(
            &basis.as_ref().award_model()?,
            &bid.bid_model(quote.phase)?,
            &ordered(&basis)?,
            &ordered(bid)?,
            &ordered(contract)?,
        );
        Ok(Document::with_header(
            contract.report(findings),
            contract,
            &[self.source, bid],
        ))
    }
}
