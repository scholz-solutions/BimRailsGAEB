//! X83Z to X84Z time-contract percentage bids, and the time-contract bill reading X86ZR and X86ZE share.
use super::{Derivation, Input, calendar};
use crate::{
    At, Decimal, Diagnostic, Document, IssueData, TimeBid,
    award::{
        Issue,
        time::{self, Bill, Kind, Row},
    },
    translator::award::framework_item,
};

fn kind(name: &str) -> Option<Kind> {
    match name {
        "BoQCtgy" => Some(Kind::Category),
        "Item" => Some(Kind::Item),
        name => framework_item(name),
    }
}

/// The categories, positions and framework items of a bill in document
/// order, each with its trail from the bill.
pub(super) fn lines<'a>(bill: &'a c::BoQ, f: &mut dyn FnMut(&cm::Trail<'a>, Kind)) {
    cm::walk("BoQ", c::Element::BoQ(bill), &mut |trail| {
        if let Some(kind) = trail.last().and_then(|&(name, _)| kind(name)) {
            f(trail, kind);
        }
    });
}

fn row(doc: &Document, trail: &cm::Trail<'_>, kind: Kind) -> Result<Row, Diagnostic> {
    let Some(&(_, node)) = trail.last() else {
        return Err(Diagnostic::unlocated("gaeb.missing", "missing bill line"));
    };
    let origin = node.at();
    // GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1: the OZ parts of the enclosing categories.
    let enclosing = trail.split_last().map_or(&[][..], |(_, rest)| rest);
    let mut groups = Vec::new();
    for &(name, group) in enclosing {
        if name == "BoQCtgy" {
            let part = cm::attribute(group, "RNoPart")
                .map(crate::translator::fields::token)
                .filter(|p| !p.is_empty())
                .ok_or_else(|| {
                    doc.at(At::of(group.at()), "gaeb.missing", "missing RNoPart".into())
                })?;
            groups.push(part.to_owned());
        }
    }
    let requested = !matches!(kind, Kind::Category | Kind::Item | Kind::OwnerMarkup)
        || cm::text(node, "BidUpDownReq") == Some("Yes");
    let field = kind.field();
    let value = cm::text(node, field).map(|v| (At::child(origin, field), Decimal::parse(v)));
    Ok(Row {
        at: At::of(origin),
        id: cm::attribute(node, "ID").unwrap_or_default().to_owned(),
        kind,
        categories: groups,
        part: cm::attribute(node, "RNoPart")
            .unwrap_or_default()
            .to_owned(),
        index: cm::attribute(node, "RNoIndex").map(str::to_owned),
        requested,
        value,
    })
}

pub(super) fn project(doc: &Document, award: &c::Award) -> Result<Bill, Diagnostic> {
    project_services(doc, award, |_| true)
}

pub(super) fn project_services(
    doc: &Document,
    award: &c::Award,
    include: impl Fn(&cm::Trail<'_>) -> bool,
) -> Result<Bill, Diagnostic> {
    let missing =
        |at: Origin, name: &str| doc.at(At::of(at), "gaeb.missing", format!("missing {name}"));
    let owner = award
        .own
        .as_deref()
        .ok_or_else(|| missing(award.at, "OWN"))?;
    let bill = award
        .boq
        .as_deref()
        .ok_or_else(|| missing(award.at, "BoQ"))?;
    let info = bill
        .boq_info
        .as_deref()
        .ok_or_else(|| missing(bill.at, "BoQInfo"))?;
    let breakdown = info
        .boq_bkdn
        .iter()
        .map(|level| {
            let mut fields = std::collections::BTreeMap::new();
            c::Element::BoQBkdn(level).values(&mut |name, value| {
                fields.insert(
                    name.to_owned(),
                    (At::child(level.at, name), value.to_owned()),
                );
            });
            fields
        })
        .collect();
    let mut rows = Vec::new();
    let mut failure = None;
    lines(bill, &mut |trail, kind| {
        if failure.is_none() && include(trail) {
            match row(doc, trail, kind) {
                Ok(row) => rows.push(row),
                Err(e) => failure = Some(e),
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    Ok(Bill {
        at: At::of(bill.at),
        id: bill.id.clone().unwrap_or_default(),
        award: owner.award_no.as_ref().map_or_else(
            || (At::of(owner.at), String::new()),
            |number| (At::child(owner.at, "AwardNo"), number.clone()),
        ),
        breakdown,
        rows,
    })
}

// The award of a document, for the checks that compare two bills.
pub(super) fn award_of(doc: &Document) -> Result<&c::Award, Diagnostic> {
    doc.central()
        .and_then(c::Root::gaeb)
        .and_then(|g| g.award.as_deref())
        .ok_or_else(|| doc.at(At::from(0), "gaeb.missing", "missing Award".into()))
}

impl crate::Translated<'_, crate::central::Award> {
    /// Prepare a time-contract percentage bid X84Z for this X83Z.
    ///
    /// # Errors
    /// Rejects unrequested IDs, conflicting pricing levels and invalid bid values.
    pub fn prepare_time_bid(
        &self,
        data: &IssueData<'_>,
        bid: &TimeBid,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .transfer(crate::transition::TIME_BID, data, Input::TimeBid(bid))
    }

    /// Check X84Z identifiers, OZ sequence and requested bid values against this X83Z.
    ///
    /// # Errors
    /// Requires identifiable X83Z/X84Z phases of the same version and a readable bill.
    pub fn check_time_bid(&self, bid: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = bid.identified()?;
        if !crate::transition::TIME_BID.accepts(source.phase.as_str())
            || target.phase != crate::transition::TIME_BID.target
            || source.version != target.version
        {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "expected X83Z and X84Z of the same version",
            )
            .into());
        }
        let read = |doc: &Document| project(doc, award_of(doc)?);
        let issues = bid.report(time::check(&read(self.source)?, &read(bid)?));
        Ok(Document::with_header(issues, bid, &[self.source]))
    }
}

// X84Z tgGAEBInfo/Time derives from xs:time (XSD 1.0 §3.2.8).
fn clock(value: &str) -> bool {
    static TIME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        super::super::lexical::pattern(
            r"(?:(?:[01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9](?:\.[0-9]+)?|24:00:00(?:\.0+)?)(?:Z|[+-](?:(?:0[0-9]|1[0-3]):[0-5][0-9]|14:00))?",
        )
    });
    TIME.is_match(value)
}

pub(super) fn nonempty(s: Option<&str>) -> Option<&str> {
    s.filter(|text| !text.trim().is_empty())
}

// --- On the central model ----------------------------------------------------

use super::derive::{Derive, Edit, Edits, plan};
use crate::generated::central as c;
use crate::model::{self as cm, Origin};

// GAEB Beispiel 01 X84Z 2014-03, LB 60: the owner's markup has no
// answer. Its empty wrapper is omitted, while Itemlist remains.
fn omitted(element: c::Element<'_>) -> bool {
    match element {
        c::Element::Item(_) => cm::text(element, "BidUpDownReq") == Some("No"),
        c::Element::MastAgrItems(_) => {
            let mut answered = false;
            element.children(&mut |name, _| {
                let kind = if name == "Item" {
                    Some(Kind::Item)
                } else {
                    framework_item(name)
                };
                answered |= kind.is_some_and(|k| k != Kind::OwnerMarkup);
            });
            !answered
        }
        _ => false,
    }
}

impl Derive<'_> {
    /// `GAEBInfo/Time` and `ProgName` of a time contract, checked (`xs:time`,
    /// `tgNormalizedString60`) and stated by the header.
    pub(super) fn time_stamp(
        &mut self,
        time: Option<&str>,
        name: Option<&str>,
    ) -> Result<(Option<String>, Option<String>), Diagnostic> {
        let source = self.source;
        let root = source
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        if self.data.boq_id.is_some() {
            return Err(source.at(
                crate::At::of(root.element().1.at()),
                "phase.key",
                "time contracts require OWN/AwardNo".into(),
            ));
        }
        let info = root
            .gaeb()
            .and_then(|g| g.gaeb_info.as_deref())
            .map(|i| i.at)
            .ok_or_else(|| {
                source.at(
                    crate::At::of(root.element().1.at()),
                    "gaeb.missing",
                    "missing GAEBInfo".into(),
                )
            })?;
        for (key, code, valid) in [
            ("Time", "phase.time", nonempty(time).map(clock)),
            (
                "ProgName",
                "phase.program-name",
                nonempty(name).map(|s| s.chars().count() <= 60),
            ),
            (
                "ProgSystem",
                "phase.program",
                (!self.data.program.trim().is_empty()).then_some(true),
            ),
        ] {
            match valid {
                Some(true) => {}
                Some(false) => {
                    return Err(source.at(
                        crate::At::of(info),
                        code,
                        format!("invalid GAEBInfo/{key}"),
                    ));
                }
                None => {
                    let missing =
                        source.at(crate::At::of(info), code, format!("missing GAEBInfo/{key}"));
                    self.open.push(missing);
                }
            }
        }
        Ok((
            nonempty(time).map(str::to_owned),
            nonempty(name).map(str::to_owned),
        ))
    }
}

impl Document {
    // GAEB 3.2–3.4 §5.2: the X84Z percentage bid on an X83Z.
    pub(super) fn time_bid(
        &self,
        route: &'static super::Transition,
        data: &IssueData<'_>,
        bid: &TimeBid,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        // The stamp reports its own gaps.
        derive.cover(&["Time", "ProgName", "ProgSystem"]);
        let award = award_of(self)?;
        let root = self
            .central()
            .map_or_else(Default::default, |r| r.element().1.at());
        let bill = award
            .boq
            .as_deref()
            .ok_or_else(|| self.at(At::of(award.at), "gaeb.missing", "missing BoQ".into()))?;
        let source = project(self, award)?;
        let diagnostic = |i: Issue| self.diagnostic(i);
        derive.open.extend(
            bid.prepare(&source)
                .map_err(diagnostic)?
                .into_iter()
                .map(diagnostic),
        );
        let (time, program) =
            derive.time_stamp(bid.time.as_deref(), bid.program_name.as_deref())?;
        let info = self
            .central()
            .and_then(c::Root::gaeb)
            .and_then(|g| g.gaeb_info.as_deref())
            .map_or(root, |i| i.at);
        let bid_date =
            award.award_info.as_deref().map(|i| i.at).ok_or_else(|| {
                self.at(At::of(award.at), "gaeb.missing", "missing AwardInfo".into())
            })?;
        let fail = |at: Origin, code: &'static str, message: &str| {
            self.at(At::of(at), code, message.into())
        };
        let offered = nonempty(bid.bid_date.as_deref());
        if let Some(value) = offered {
            if !calendar(value) {
                return Err(fail(bid_date, "phase.bid-date", "invalid X84Z BidDate"));
            }
        } else {
            derive
                .open
                .push(fail(bid_date, "phase.bid-date", "missing X84Z BidDate"));
        }
        if bid.bidder.as_ref().is_some_and(|b| {
            b.postal_code.chars().count() > 20
                || [&b.name, &b.city, &b.street]
                    .iter()
                    .any(|s| s.chars().count() > 40)
        }) {
            return Err(fail(
                info,
                "phase.bidder",
                "address exceeds X84Z tgAddress field length",
            ));
        }
        let mut edits = Edits::new();
        plan(
            &mut edits,
            bid_date,
            Edit::Set("BidDate", offered.map(str::to_owned)),
        );
        self.percentages(bid, bill, &source, &mut edits)?;
        derive.transfer();
        let (name, element) = derive.model.element_mut();
        cm::walk_mut(name, element, &mut |_, element| {
            element
                .reborrow()
                .retain(&mut |_, child| child.is_none_or(|e| !omitted(e)));
        });
        derive.contractor(bid.bidder.as_ref());
        derive.edit(edits);
        derive.header(time.as_deref(), program.as_deref())?;
        derive.award_phase()?;
        derive.finish()
    }
}

impl Document {
    // GAEB 3.2–3.4 §5.2: the X84Z amounts of the requested lines, each of
    // which the X83Z prices.
    fn percentages<'m>(
        &self,
        bid: &TimeBid,
        bill: &'m c::BoQ,
        source: &Bill,
        edits: &mut Edits<'m>,
    ) -> Result<(), Diagnostic> {
        let mut nodes = Vec::new();
        lines(bill, &mut |trail, kind| {
            if let Some(&(_, node)) = trail.last() {
                nodes.push((node, kind));
            }
        });
        for ((node, kind), line) in nodes.into_iter().zip(&source.rows) {
            if kind == Kind::Item && cm::text(node, "UP").is_none() {
                return Err(self.at(
                    At::of(node.at()),
                    "phase.price",
                    "missing X83Z unit price (GAEB 3.2–3.4 §5.2)".into(),
                ));
            }
            if line.requested {
                let value = bid.amount(line).map(|v| v.lexical().to_owned());
                plan(edits, node.at(), Edit::Set(kind.field(), value));
            }
        }
        Ok(())
    }
}
