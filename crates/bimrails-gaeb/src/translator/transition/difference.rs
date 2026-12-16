//! Award of a GAEB 3.1/3.2 difference X85 together with its named main X84 into X86.
use super::{
    Derivation, Document, IssueData, Node, Writer,
    contract::{items, nodes},
    member, parse,
};
use crate::{
    AwardData, Diagnostic,
    rules::numbering::Sequence,
    translator::{
        error,
        fields::{categories, position_number, required, text},
    },
};
use std::collections::{BTreeMap, HashMap};

type Element<'a> = Node<'a, 'a>;

impl crate::Translated<'_, crate::Award> {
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
        if let Some(issue) = crate::Translated::<crate::Award>::try_from(self)?
            .check_difference_bid(bid, name)?
            .into_iter()
            .chain(crate::Translated::<crate::Award>::try_from(self)?.check_bid(base)?)
            .next()
        {
            return Err(issue);
        }
        let source = parse(self)?;
        let offer = parse(bid)?;
        let prior = parse(base)?;
        let root = source.root_element();
        let reply = offer.root_element();
        let data = IssueData::default();
        let route = self.authorize(crate::transition::ALTERNATIVE)?;
        let mut writer = self.writer(&data, self.target(root, route.target)?, route);
        writer.inherit(root, prior.root_element(), reply)?;
        writer.write(reply)?;
        Ok(writer.finish()?.document)
    }
}

fn compatible(base: Element<'_>, change: Element<'_>) -> Result<(), Diagnostic> {
    let address = |n| required(required(n, "CTR")?, "Address");
    let original = address(base)?;
    let other = address(change)?;
    for tag in ["Name1", "Name2", "Street", "PCode", "City", "Country"] {
        if text(original, tag) != text(other, tag) {
            return Err(error(
                other,
                "phase.bidder",
                "difference and base offer must identify the same contractor",
            ));
        }
    }
    let currency = |n| member(n, "AwardInfo").and_then(|i| text(i, "Cur"));
    if currency(base)
        .zip(currency(change))
        .is_some_and(|(a, b)| a != b)
    {
        return Err(error(
            change,
            "phase.currency",
            "currency differs from the base offer",
        ));
    }
    if let Some(other) = nodes(change, "AlterBidStatus").find(|n| {
        !n.parent_element()
            .is_some_and(|p| matches!(p.tag_name().name(), "Item" | "MarkupItem"))
    }) {
        return Err(error(
            other,
            "phase.reference",
            "only item differences can be resolved against an X84",
        ));
    }
    if nodes(change, "Totals").next().is_some()
        || nodes(change, "CashDiscount").next().is_some()
        || member(change, "WgChange").is_some()
    {
        return Err(error(
            change,
            "phase.reference",
            "ambiguous aggregate terms in a difference offer",
        ));
    }
    Ok(())
}

impl<'a> Writer<'a> {
    fn inherit(
        &mut self,
        root: Element<'a>,
        prior: Element<'a>,
        reply: Element<'a>,
    ) -> Result<(), Diagnostic> {
        let base = required(prior, "Award")?;
        let change = required(reply, "Award")?;
        compatible(base, change)?;
        self.replace(change, "AddText", None);
        self.copy(change, base, "WgChange");
        if let Some(info) = member(base, "AwardInfo") {
            if let Some(next) = member(change, "AwardInfo") {
                self.copy(next, info, "CashDiscount");
            } else {
                self.copy(change, base, "AwardInfo");
            }
        }
        let bill = required(change, "BoQ")?;
        let original = required(required(root, "Award")?, "BoQ")?;
        self.copy(bill, original, "BoQBody");
        let info = required(bill, "BoQInfo")?;
        self.copy(info, required(required(base, "BoQ")?, "BoQInfo")?, "Totals");
        for (group, quoted) in nodes(original, "BoQCtgy").zip(nodes(base, "BoQCtgy")) {
            self.copy(group, quoted, "Totals");
        }
        self.inherit_items(original, base, change)
    }

    fn inherit_items(
        &mut self,
        original: Element<'a>,
        base: Element<'a>,
        change: Element<'a>,
    ) -> Result<(), Diagnostic> {
        let mask = self
            .source
            .content
            .observations
            .masks
            .first()
            .and_then(|m| Sequence::new(&m.levels))
            .ok_or_else(|| error(original, "phase.reference", "missing numbering layout"))?;
        let ns = original.tag_name().namespace().unwrap_or_default();
        let mut edits = HashMap::new();
        for row in items(change) {
            self.copy(row, row, "AlterBidStatus");
            let path = categories(row, row.tag_name().namespace().unwrap_or_default())?;
            let group = edits.entry(path).or_insert_with(BTreeMap::new);
            if group.insert(key(&mask, row)?, row).is_some() {
                return Err(error(
                    row,
                    "alternative.duplicate",
                    "duplicate difference OZ",
                ));
            }
        }
        let mut quoted = items(base);
        for list in nodes(original, "Itemlist") {
            let mut selected = edits.remove(&categories(list, ns)?).unwrap_or_default();
            let mut rows = Vec::new();
            for node in list.children().filter(Node::is_element) {
                if !matches!(node.tag_name().name(), "Item" | "MarkupItem") {
                    rows.push(node);
                    continue;
                }
                let quote = quoted
                    .next()
                    .ok_or_else(|| error(node, "bid.missing", "missing base position"))?;
                let number = key(&mask, node)?;
                while let Some(entry) = selected.first_entry()
                    && entry.key() < &number
                {
                    rows.push(entry.remove());
                }
                if let Some(item) = selected.remove(&number) {
                    rows.push(item);
                } else {
                    self.copy(quote, node, "QU");
                    rows.push(quote);
                }
            }
            rows.extend(selected.into_values());
            self.lists.insert(list, rows);
        }
        if !edits.is_empty() {
            return Err(error(
                change,
                "phase.reference",
                "new category has no corresponding base list",
            ));
        }
        Ok(())
    }
}

fn key(mask: &Sequence<'_>, node: Element<'_>) -> Result<[u8; 14], Diagnostic> {
    let oz = position_number(node, node.tag_name().namespace().unwrap_or_default())?;
    mask.key(&[], &oz.item, oz.index.as_deref()).ok_or_else(|| {
        error(
            node,
            "phase.reference",
            "invalid item number in difference bid",
        )
    })
}
