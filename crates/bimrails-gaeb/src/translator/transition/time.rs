//! X83Z to X84Z time-contract percentage bids, and the time-contract bill reading X86ZR and X86ZE share.
use super::{Derivation, Input, Node, Writer, calendar, member, parse, scalar};
use crate::{
    Decimal, Diagnostic, Document, IssueData, TimeBid,
    award::{
        Issue,
        time::{self, Bill, Kind, Row},
    },
    translator::{
        award::framework_item,
        error,
        fields::{categories, required, text},
    },
};

fn kind(node: Node<'_, '_>) -> Option<Kind> {
    match node.tag_name().name() {
        "BoQCtgy" => Some(Kind::Category),
        "Item" => Some(Kind::Item),
        name => framework_item(name),
    }
}

pub(super) fn lines<'a>(
    bill: Node<'a, 'a>,
    ns: &'a str,
) -> impl Iterator<Item = (Node<'a, 'a>, Kind)> {
    bill.descendants()
        .filter(move |n| n.tag_name().namespace() == Some(ns))
        .filter_map(|n| Some((n, kind(n)?)))
}

fn row(node: Node<'_, '_>, kind: Kind, ns: &str) -> Result<Row, Diagnostic> {
    let mut groups = categories(node, ns)?;
    if kind == Kind::Category {
        groups.pop();
    }
    let requested = !matches!(kind, Kind::Category | Kind::Item | Kind::OwnerMarkup)
        || text(node, "BidUpDownReq").as_deref() == Some("Yes");
    let value = member(node, kind.field()).map(|n| {
        (
            n.range().start,
            scalar(n).as_deref().and_then(Decimal::parse),
        )
    });
    Ok(Row {
        at: node.range().start,
        id: node.attribute("ID").unwrap_or_default().to_owned(),
        kind,
        categories: groups,
        part: node.attribute("RNoPart").unwrap_or_default().to_owned(),
        index: node.attribute("RNoIndex").map(str::to_owned),
        requested,
        value,
    })
}

pub(super) fn project(award: Node<'_, '_>, ns: &str) -> Result<Bill, Diagnostic> {
    project_services(award, ns, |_| true)
}

pub(super) fn project_services(
    award: Node<'_, '_>,
    ns: &str,
    include: impl Fn(Node<'_, '_>) -> bool,
) -> Result<Bill, Diagnostic> {
    let owner = required(award, "OWN")?;
    let reference = member(owner, "AwardNo");
    let bill = required(award, "BoQ")?;
    let info = required(bill, "BoQInfo")?;
    let breakdown = info
        .children()
        .filter(|n| n.has_tag_name((ns, "BoQBkdn")))
        .map(|level| {
            level
                .children()
                .filter(|n| n.is_element() && n.tag_name().namespace() == Some(ns))
                .map(|n| {
                    (
                        n.tag_name().name().to_owned(),
                        (n.range().start, scalar(n).unwrap_or_default()),
                    )
                })
                .collect()
        })
        .collect();
    Ok(Bill {
        at: bill.range().start,
        id: bill.attribute("ID").unwrap_or_default().to_owned(),
        award: (
            reference.unwrap_or(owner).range().start,
            reference.and_then(scalar).unwrap_or_default(),
        ),
        breakdown,
        rows: lines(bill, ns)
            .filter(|(node, _)| include(*node))
            .map(|(n, k)| row(n, k, ns))
            .collect::<Result<_, _>>()?,
    })
}

impl crate::Translated<'_, crate::Award> {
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
        let read = |doc: &Document, ns: &str| {
            let xml = parse(doc)?;
            project(required(xml.root_element(), "Award")?, ns)
        };
        let issues = bid.report(time::check(
            &read(self.source, source.namespace)?,
            &read(bid, target.namespace)?,
        ));
        Ok(Document::with_header(issues, bid, &[self.source]))
    }
}

// GAEB Beispiel 01 X84Z 2014-03, LB 60: the owner's markup has no
// answer. Its empty wrapper is omitted, while Itemlist remains.
pub(super) fn omits(node: Node<'_, '_>) -> bool {
    match node.tag_name().name() {
        "Item" => text(node, "BidUpDownReq").as_deref() == Some("No"),
        "MastAgrItems" => !node
            .children()
            .any(|n| kind(n).is_some_and(|k| k != Kind::OwnerMarkup)),
        _ => false,
    }
}

// X84Z tgGAEBInfo/Time derives from xs:time (XSD 1.0 §3.2.8).
fn clock(value: &str) -> bool {
    static TIME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        super::super::shapes::pattern(
            r"(?:(?:[01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9](?:\.[0-9]+)?|24:00:00(?:\.0+)?)(?:Z|[+-](?:(?:0[0-9]|1[0-3]):[0-5][0-9]|14:00))?",
        )
    });
    TIME.is_match(value)
}

pub(super) fn nonempty(s: Option<&str>) -> Option<&str> {
    s.filter(|text| !text.trim().is_empty())
}

#[derive(Default)]
pub(super) struct Stamp {
    pub time: Option<String>,
    pub program: Option<String>,
}

impl<'a> Writer<'a> {
    pub(super) fn time_header(
        &mut self,
        root: Node<'a, 'a>,
        time: Option<&str>,
        name: Option<&str>,
    ) -> Result<(), Diagnostic> {
        if self.data.boq_id.is_some() {
            return Err(error(
                root,
                "phase.key",
                "time contracts require OWN/AwardNo",
            ));
        }
        let info = required(root, "GAEBInfo")?;
        self.stamp = Stamp {
            time: nonempty(time).map(str::to_owned),
            program: nonempty(name).map(str::to_owned),
        };
        for (n, key, code, valid) in [
            (info, "Time", "phase.time", nonempty(time).map(clock)),
            (
                info,
                "ProgName",
                "phase.program-name",
                nonempty(name).map(|s| s.chars().count() <= 60),
            ),
            (
                info,
                "ProgSystem",
                "phase.program",
                (!self.data.program.trim().is_empty()).then_some(true),
            ),
        ] {
            match valid {
                Some(true) => {}
                Some(false) => return Err(error(n, code, &format!("invalid GAEBInfo/{key}"))),
                None => self
                    .open
                    .push(error(n, code, &format!("missing GAEBInfo/{key}"))),
            }
        }
        Ok(())
    }

    fn bid_header(&mut self, root: Node<'a, 'a>, bid: &TimeBid) -> Result<(), Diagnostic> {
        self.time_header(root, bid.time.as_deref(), bid.program_name.as_deref())?;
        let info = required(root, "GAEBInfo")?;
        let date = required(required(root, "Award")?, "AwardInfo")?;
        let offered = nonempty(bid.bid_date.as_deref());
        if let Some(value) = offered {
            if !calendar(value) {
                return Err(error(date, "phase.bid-date", "invalid X84Z BidDate"));
            }
        } else {
            self.open
                .push(error(date, "phase.bid-date", "missing X84Z BidDate"));
        }
        if bid.bidder.as_ref().is_some_and(|b| {
            b.postal_code.chars().count() > 20
                || [&b.name, &b.city, &b.street]
                    .iter()
                    .any(|s| s.chars().count() > 40)
        }) {
            return Err(error(
                info,
                "phase.bidder",
                "address exceeds X84Z tgAddress field length",
            ));
        }
        self.replace(date, "BidDate", offered);
        Ok(())
    }

    pub(super) fn time_offer(
        &mut self,
        root: Node<'a, 'a>,
        bid: &'a TimeBid,
    ) -> Result<(), Diagnostic> {
        let ns = self.source.identified()?.namespace;
        let award = required(root, "Award")?;
        let bill = required(award, "BoQ")?;
        let source = project(award, ns)?;
        let diagnostic = |i: Issue| self.source.diagnostic(i);
        self.open.extend(
            bid.prepare(&source)
                .map_err(diagnostic)?
                .into_iter()
                .map(diagnostic),
        );
        self.bid_header(root, bid)?;
        for ((n, kind), line) in lines(bill, ns).zip(&source.rows) {
            if kind == Kind::Item && member(n, "UP").is_none() {
                return Err(error(
                    n,
                    "phase.price",
                    "missing X83Z unit price (GAEB 3.2–3.4 §5.2)",
                ));
            }
            if line.requested {
                self.replace(n, kind.field(), bid.amount(line).map(Decimal::lexical));
            }
        }
        self.time_bid = Some(bid);
        Ok(())
    }
}
