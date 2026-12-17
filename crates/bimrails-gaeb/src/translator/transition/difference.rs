//! Award of a GAEB 3.1/3.2 difference X85 together with its named main X84 into X86.
use super::{Derivation, Document, IssueData, time::award_of};
use crate::{At, AwardData, Diagnostic, rules::numbering::Sequence};
use std::collections::{BTreeMap, HashMap};

impl crate::Translated<'_, crate::central::Award> {
    /// Award a 3.1/3.2 difference X85 against the named main X84 for this X83.
    ///
    /// # Errors
    /// Requires the declared base name, matching bids and unambiguous terms.
    pub fn award_difference(
        &self,
        issue: &IssueData<'_>,
        bid: &Document,
        reference: (&str, &Document),
        award: &AwardData,
    ) -> Result<Derivation, crate::Error> {
        self.award_bid(issue, &self.source.combined(bid, reference)?, award)
    }

    /// Check an X86 issued against the named X84 and difference X85.
    ///
    /// # Errors
    /// Requires the same inputs as [`Self::award_difference`].
    pub fn check_difference_award(
        &self,
        bid: &Document,
        reference: (&str, &Document),
        contract: &Document,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        self.check_award(&self.source.combined(bid, reference)?, contract)
    }
}

impl Document {
    // GAEB 3.1 §§2.8.2.12 and 4.3, 3.2 §§4.6.14 and 3.3. Totals inherited
    // here carry discount and tax terms only. X86 valuation recalculates amounts.
    fn combined(&self, bid: &Self, (name, base): (&str, &Self)) -> Result<Self, Diagnostic> {
        if self.identified()?.version != base.identified()?.version {
            return Err(Diagnostic::unlocated(
                "phase.edition",
                "base offer belongs to another GAEB version",
            ));
        }
        if let Some(issue) = crate::Translated::<crate::central::Award>::try_from(self)?
            .check_difference_bid(bid, name)?
            .into_iter()
            .chain(crate::Translated::<crate::central::Award>::try_from(self)?.check_bid(base)?)
            .next()
        {
            return Err(issue);
        }
        self.authorize(crate::transition::ALTERNATIVE)?;
        compatible(base, bid)?;
        let mut combined = root_of(bid)?.clone();
        let missing = |doc: &Self, name: &str| {
            doc.at(
                crate::At::from(0),
                "gaeb.missing",
                format!("missing {name}"),
            )
        };
        let original = award_in(root_of(self)?).ok_or_else(|| missing(self, "Award"))?;
        let quoted = award_in(root_of(base)?).ok_or_else(|| missing(base, "Award"))?;
        let c::Root::GAEB(gaeb) = &mut combined else {
            return Err(missing(bid, "Award"));
        };
        let change = gaeb
            .award
            .as_deref_mut()
            .ok_or_else(|| missing(bid, "Award"))?;
        self.inherit(original, quoted, change, bid)?;
        let xsd = bid
            .xsd
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no XSD for the offer"))?;
        let mut to = crate::model::To::new(xsd);
        let mut w =
            crate::xml::Writer::around(xsd.namespace(), bid.prefix.as_deref(), &bid.outside);
        xsd.write(&combined, &mut to, &mut w);
        if let Some(invalid) = to.invalid.first() {
            return Err(Diagnostic::unlocated("phase.input", invalid.reason.clone()));
        }
        let document = Self::read(w.finish().as_bytes());
        document.identified()?;
        Ok(document)
    }

    // The difference offer completed from the base offer: its terms, totals
    // and every position it does not change.
    fn inherit(
        &self,
        original: &c::Award,
        base: &c::Award,
        change: &mut c::Award,
        bid: &Self,
    ) -> Result<(), Diagnostic> {
        take_terms(base, change);
        let missing = |doc: &Self, at: crate::model::Origin| {
            doc.at(crate::At::of(at), "gaeb.missing", "missing BoQ".into())
        };
        let bill = change
            .boq
            .as_deref_mut()
            .ok_or_else(|| missing(bid, change.at))?;
        let source = original
            .boq
            .as_deref()
            .ok_or_else(|| missing(self, original.at))?;
        let quoted = base.boq.as_deref().ok_or_else(|| missing(self, base.at))?;
        let quoted_info = quoted.boq_info.as_deref().ok_or_else(|| {
            self.at(
                crate::At::of(quoted.at),
                "gaeb.missing",
                "missing BoQInfo".into(),
            )
        })?;
        let info = bill.boq_info.as_deref_mut().ok_or_else(|| {
            bid.at(
                crate::At::of(bill.at),
                "gaeb.missing",
                "missing BoQInfo".into(),
            )
        })?;
        if quoted_info.totals.is_some() {
            info.totals.clone_from(&quoted_info.totals);
        }
        let mask = self
            .content
            .observations
            .masks
            .first()
            .and_then(|m| Sequence::new(&m.levels))
            .ok_or_else(|| {
                self.at(
                    crate::At::of(source.at),
                    "phase.reference",
                    "missing numbering layout".into(),
                )
            })?;
        let mut edits = changes(bid, &mask, bill)?;
        let mut body = source.boq_body.clone();
        let mut groups = categories_of(quoted.boq_body.as_deref()).into_iter();
        let mut replies = rows(quoted.boq_body.as_deref())
            .into_iter()
            .map(|(_, row)| row);
        if let Some(body) = body.as_deref_mut() {
            let mut work = Merge {
                source: self,
                mask: &mask,
                edits: &mut edits,
                groups: &mut groups,
                quotes: &mut replies,
                _b: std::marker::PhantomData,
            };
            work.body(body, &mut Vec::new())?;
        }
        if !edits.values().all(BTreeMap::is_empty) {
            return Err(bid.at(
                crate::At::of(change.at),
                "phase.reference",
                "new category has no corresponding base list".into(),
            ));
        }
        bill.boq_body = body;
        Ok(())
    }
}

use crate::generated::central as c;
use crate::model as cm;

// The combination is a new element, written from the model, with the
// terms of the base offer.
fn take_terms(base: &c::Award, change: &mut c::Award) {
    change.kept = None;
    change.add_text.clear();
    if base.wg_change.is_some() {
        change.wg_change.clone_from(&base.wg_change);
    }
    let Some(info) = &base.award_info else {
        return;
    };
    match change.award_info.as_deref_mut() {
        Some(next) if !info.cash_discount.is_empty() => {
            next.cash_discount.clone_from(&info.cash_discount);
        }
        Some(_) => {}
        None => change.award_info = Some(info.clone()),
    }
}

// The changed positions of the difference bid by their category path and OZ.
type Changes = HashMap<Vec<String>, BTreeMap<[u8; 14], c::ItemlistMember>>;

fn changes(bid: &Document, mask: &Sequence<'_>, bill: &c::BoQ) -> Result<Changes, Diagnostic> {
    let mut edits: Changes = HashMap::new();
    for (path, row) in rows(bill.boq_body.as_deref()) {
        let at = row_at(&row);
        let number = model_key(mask, &row).ok_or_else(|| {
            bid.at(
                crate::At::of(at),
                "phase.reference",
                "invalid item number in difference bid".into(),
            )
        })?;
        if edits.entry(path).or_default().insert(number, row).is_some() {
            return Err(bid.at(
                crate::At::of(at),
                "alternative.duplicate",
                "duplicate difference OZ".into(),
            ));
        }
    }
    Ok(edits)
}

fn row_at(row: &c::ItemlistMember) -> crate::model::Origin {
    match row {
        c::ItemlistMember::Item(x) => x.at,
        c::ItemlistMember::MarkupItem(x) => x.at,
        _ => crate::model::Origin::default(),
    }
}

fn model_key(mask: &Sequence<'_>, row: &c::ItemlistMember) -> Option<[u8; 14]> {
    let (part, index) = match row {
        c::ItemlistMember::Item(x) => (x.r_no_part.as_deref(), x.r_no_index.as_deref()),
        c::ItemlistMember::MarkupItem(x) => (x.r_no_part.as_deref(), x.r_no_index.as_deref()),
        _ => return None,
    };
    let part = super::super::fields::token(part?);
    mask.key(&[], part, index.map(super::super::fields::token))
}

// The positions of a bill body with the RNoPart path of their categories,
// in document order.
fn rows(body: Option<&c::BoQBody>) -> Vec<(Vec<String>, c::ItemlistMember)> {
    fn visit(
        body: &c::BoQBody,
        path: &mut Vec<String>,
        out: &mut Vec<(Vec<String>, c::ItemlistMember)>,
    ) {
        for member in &body.items {
            if let c::BoQBodyMember::BoQCtgy(group) = member {
                path.push(
                    group
                        .r_no_part
                        .as_deref()
                        .map_or_default(super::super::fields::token)
                        .to_owned(),
                );
                if let Some(inner) = group.boq_body.as_deref() {
                    visit(inner, path, out);
                }
                path.pop();
            }
        }
        for row in body.itemlist.iter().flat_map(|l| &l.items) {
            if matches!(
                row,
                c::ItemlistMember::Item(_) | c::ItemlistMember::MarkupItem(_)
            ) {
                out.push((path.clone(), row.clone()));
            }
        }
    }
    let mut out = Vec::new();
    if let Some(body) = body {
        visit(body, &mut Vec::new(), &mut out);
    }
    out
}

// The categories of a bill body in document order.
fn categories_of(body: Option<&c::BoQBody>) -> Vec<&c::BoQCtgy> {
    fn visit<'b>(body: &'b c::BoQBody, out: &mut Vec<&'b c::BoQCtgy>) {
        for member in &body.items {
            if let c::BoQBodyMember::BoQCtgy(group) = member {
                out.push(group);
                if let Some(inner) = group.boq_body.as_deref() {
                    visit(inner, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    if let Some(body) = body {
        visit(body, &mut out);
    }
    out
}

struct Merge<'w, 'b, G, Q> {
    source: &'w Document,
    mask: &'w Sequence<'w>,
    edits: &'w mut Changes,
    groups: &'w mut G,
    quotes: &'w mut Q,
    _b: std::marker::PhantomData<&'b ()>,
}

impl<'b, G: Iterator<Item = &'b c::BoQCtgy>, Q: Iterator<Item = c::ItemlistMember>>
    Merge<'_, 'b, G, Q>
{
    fn body(&mut self, body: &mut c::BoQBody, path: &mut Vec<String>) -> Result<(), Diagnostic> {
        for member in &mut body.items {
            if let c::BoQBodyMember::BoQCtgy(group) = member {
                if let Some(quoted) = self.groups.next()
                    && quoted.totals.is_some()
                {
                    group.totals.clone_from(&quoted.totals);
                }
                path.push(
                    group
                        .r_no_part
                        .as_deref()
                        .map_or_default(super::super::fields::token)
                        .to_owned(),
                );
                if let Some(inner) = group.boq_body.as_deref_mut() {
                    self.body(inner, path)?;
                }
                path.pop();
            }
        }
        if let Some(list) = body.itemlist.as_deref_mut() {
            let mut selected = self.edits.remove(path.as_slice()).unwrap_or_default();
            let mut rows = Vec::new();
            for node in std::mem::take(&mut list.items) {
                if !matches!(
                    node,
                    c::ItemlistMember::Item(_) | c::ItemlistMember::MarkupItem(_)
                ) {
                    rows.push(node);
                    continue;
                }
                let at = row_at(&node);
                let quote = self.quotes.next().ok_or_else(|| {
                    self.source.at(
                        crate::At::of(at),
                        "bid.missing",
                        "missing base position".into(),
                    )
                })?;
                let number = model_key(self.mask, &node).ok_or_else(|| {
                    self.source.at(
                        crate::At::of(at),
                        "phase.reference",
                        "invalid item number in difference bid".into(),
                    )
                })?;
                while let Some(entry) = selected.first_entry()
                    && entry.key() < &number
                {
                    rows.push(entry.remove());
                }
                rows.push(
                    selected
                        .remove(&number)
                        .unwrap_or_else(|| with_unit(quote, &node)),
                );
            }
            rows.extend(std::mem::take(&mut selected).into_values());
            list.items = rows;
        }
        Ok(())
    }
}

// A base position keeps the unit that the difference bid states for it.
fn with_unit(mut quote: c::ItemlistMember, node: &c::ItemlistMember) -> c::ItemlistMember {
    if let (c::ItemlistMember::Item(q), c::ItemlistMember::Item(o)) = (&mut quote, node)
        && o.qu.is_some()
    {
        q.qu.clone_from(&o.qu);
    }
    quote
}

fn root_of(doc: &Document) -> Result<&c::Root, Diagnostic> {
    doc.central()
        .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))
}

fn award_in(root: &c::Root) -> Option<&c::Award> {
    root.gaeb().and_then(|g| g.award.as_deref())
}

// CTR/Address of an award.
fn address<'a>(doc: &Document, award: &'a c::Award) -> Result<&'a c::Address, Diagnostic> {
    let missing = |at, name: &str| doc.at(At::of(at), "gaeb.missing", format!("missing {name}"));
    let ctr = award
        .ctr
        .as_deref()
        .ok_or_else(|| missing(award.at, "CTR"))?;
    ctr.address
        .as_deref()
        .ok_or_else(|| missing(ctr.at, "Address"))
}

fn compatible(base: &Document, bid: &Document) -> Result<(), Diagnostic> {
    let prior = award_of(base)?;
    let change = award_of(bid)?;
    let original = c::Element::Address(address(base, prior)?);
    let other = address(bid, change)?;
    for tag in ["Name1", "Name2", "Street", "PCode", "City", "Country"] {
        if cm::text(original, tag) != cm::text(c::Element::Address(other), tag) {
            return Err(bid.at(
                At::of(other.at),
                "phase.bidder",
                "difference and base offer must identify the same contractor".into(),
            ));
        }
    }
    let currency = |a: &c::Award| a.award_info.as_deref().and_then(|i| i.cur.clone());
    if currency(prior)
        .zip(currency(change))
        .is_some_and(|(a, b)| a != b)
    {
        return Err(bid.at(
            At::of(change.at),
            "phase.currency",
            "currency differs from the base offer".into(),
        ));
    }
    let mut stray = None;
    let mut aggregate = false;
    cm::walk("Award", c::Element::Award(change), &mut |trail| {
        let Some(&(name, element)) = trail.last() else {
            return;
        };
        aggregate |=
            matches!(name, "Totals" | "CashDiscount") || (name == "WgChange" && trail.len() == 2);
        if stray.is_none()
            && !matches!(name, "Item" | "MarkupItem")
            && cm::text(element, "AlterBidStatus").is_some()
        {
            stray = Some(At::child(element.at(), "AlterBidStatus"));
        }
    });
    if let Some(at) = stray {
        return Err(bid.at(
            at,
            "phase.reference",
            "only item differences can be resolved against an X84".into(),
        ));
    }
    if aggregate {
        return Err(bid.at(
            At::of(change.at),
            "phase.reference",
            "ambiguous aggregate terms in a difference offer".into(),
        ));
    }
    Ok(())
}
