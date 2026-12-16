//! X83 to X85 alternative and difference bids, and their check against the invitation by OZ.
use super::{Derivation, Input, Node, Writer, bid::Response, contract::items, member, parse};
use crate::{
    AlternativeData, Diagnostic, Document, IssueData,
    award::{
        alternative::{self, Entry, Reference},
        preparation::Line,
    },
    translator::{COMPONENTS, fields::text},
};
use quick_xml::escape::escape;
use std::collections::HashSet;

// GAEB 3.1 §§2.7.4.5, 2.8.2.12 and 3.2 §§4.4.5, 4.6.14 require the
// name but define no reference field. BIMRails uses an Award/AddText
// caption so the name remains human-readable and BoQInfo/Name stays intact.
const LABEL: &str = "Bezugsangebot";

pub(super) fn reference(root: Node<'_, '_>, version: crate::Version) -> Reference {
    let value = |node: Node<'_, '_>| {
        node.descendants()
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .collect::<String>()
    };
    let names = member(root, "Award")
        .into_iter()
        .flat_map(|award| award.children())
        .filter(|n| n.has_tag_name((root.tag_name().namespace().unwrap_or_default(), "AddText")))
        .filter(|n| member(*n, "OutlineAddText").is_some_and(|t| value(t).trim() == LABEL))
        .map(|n| {
            let detail = member(n, "DetailAddText");
            (
                detail.unwrap_or(n).range().start,
                detail.map_or_default(value),
            )
        })
        .collect();
    Reference {
        allowed: version.translator().difference_bids,
        names,
    }
}

impl crate::Translated<'_, crate::Award> {
    /// Prepare an X85 from an X83 with proposed new and modified items.
    ///
    /// # Errors
    /// Rejects inconsistent bid data, unknown item IDs and invalid statuses.
    pub fn prepare_alternative(
        &self,
        data: &IssueData<'_>,
        offer: &AlternativeData,
    ) -> Result<Derivation, crate::Error> {
        self.source.transfer(
            crate::transition::ALTERNATIVE,
            data,
            Input::Alternative(offer),
        )
    }

    /// Check a full or named difference X85 against the original X83 by OZ.
    ///
    /// # Errors
    /// Requires identifiable X83 and X85 documents of the same version.
    pub fn check_alternative(&self, bid: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        self.source.alternative_issues(bid, None)
    }

    /// Check an X85 difference bid and the expected base offer name.
    ///
    /// # Errors
    /// Requires identifiable X83 and X85 documents of the same version.
    pub fn check_difference_bid(
        &self,
        bid: &Document,
        reference_name: &str,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        self.source.alternative_issues(bid, Some(reference_name))
    }
}

impl Document {
    fn alternative_issues(
        &self,
        bid: &Self,
        expected: Option<&str>,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.bid_model("83")?;
        let target = bid.identified()?;
        if target.phase != crate::transition::ALTERNATIVE.target
            || self.identified()?.version != target.version
        {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "expected X83 and X85 of the same version",
            )
            .into());
        }
        let xml = parse(bid)?;
        let root = xml.root_element();
        let reply = bid.bid_model(crate::transition::ALTERNATIVE.target)?;
        let entries: Vec<_> = items(root).map(entry).collect();
        let issues = bid.report(alternative::check(
            source,
            reply,
            &entries,
            &reference(root, target.version),
            expected,
            self.unparsed_change(source, bid, reply)?,
        ));
        Ok(Self::with_header(issues, bid, &[self]))
    }
}

fn entry(node: Node<'_, '_>) -> Entry {
    let description = member(node, "Description").is_some_and(|d| {
        node.tag_name().name() == "Item"
            && d.descendants()
                .any(|n| matches!(n.tag_name().name(), "Text" | "OutlineText" | "StLNo"))
    });
    Entry {
        status: text(node, "AlterBidStatus").unwrap_or_else(|| "Identical".into()),
        at: member(node, "AlterBidStatus").unwrap_or(node).range().start,
        description,
        priced: ["UP", "IT", "Markup", "ITMarkup", "DiscountPcnt"]
            .iter()
            .any(|k| member(node, k).is_some()),
    }
}

fn status<'a>(offer: &'a AlternativeData, node: Node<'_, '_>) -> &'a str {
    offer.status(node.attribute("ID").unwrap_or_default())
}

impl<'a> Writer<'a> {
    pub(super) fn base_offer(&mut self) {
        if let Some(name) = self.alternative.and_then(|a| a.reference_name.as_deref()) {
            self.xml.push_str("<AddText><OutlineAddText>");
            self.field("span", LABEL);
            self.xml.push_str("</OutlineAddText><DetailAddText>");
            if !name.trim().is_empty() {
                self.field("span", name);
            }
            self.xml.push_str("</DetailAddText></AddText>");
        }
    }

    fn select_changes(
        &mut self,
        root: Node<'a, 'a>,
        plan: &crate::award::preparation::Plan,
        data: &AlternativeData,
    ) {
        let mut groups = HashSet::new();
        let group = |n: &Node<'a, 'a>| n.tag_name().name() == "BoQCtgy";
        for node in items(root) {
            if plan.lines.contains_key(&node.range().start) || status(data, node) == "N/A" {
                groups.extend(node.ancestors().filter(group));
            } else {
                self.skipped.insert(node);
            }
        }
        self.skipped.extend(
            root.descendants()
                .filter(group)
                .filter(|n| !groups.contains(n)),
        );
    }

    pub(super) fn alternative(
        &mut self,
        root: Node<'a, 'a>,
        data: &'a AlternativeData,
    ) -> Result<(), Diagnostic> {
        if data.reference_name.is_some()
            && !self.target.profile.version.translator().difference_bids
        {
            return Err(crate::translator::error(
                root,
                "phase.transition",
                "GAEB 3.3/3.4 §4.6.15 requires a complete X85",
            ));
        }
        let model = crate::Translated::<crate::Award>::try_from(self.source)?
            .data
            .clone();
        self.validate_discounts(&model, &data.bid)?;
        let allowed = member(root, "PrjInfo")
            .and_then(|n| text(n, "AlterBidPerm"))
            .as_deref()
            == Some("Yes");
        let diagnostic = |e: crate::rules::Issue| self.source.diagnostic(e);
        let mut plan = data
            .prepare(model, self.target.profile.rules(), allowed)
            .map_err(diagnostic)?;
        self.open.extend(plan.open.drain(..).map(diagnostic));
        self.alternative = Some(data);
        if data.reference_name.is_some() {
            self.select_changes(root, &plan, data);
        }
        // In X85 tgBoQInfo, Totals precedes the catalogue and quantity metadata.
        if let Some(info) = member(root, "Award")
            .and_then(|award| member(award, "BoQ"))
            .and_then(|bill| member(bill, "BoQInfo"))
            && let Some(totals) = self.bid_totals(info, &plan, &[])?
        {
            self.generated(info, "Totals", totals);
        }
        for node in items(root) {
            if self.skipped.contains(&node) {
                continue;
            }
            let kind = status(data, node);
            self.replace(node, "AlterBidStatus", Some(kind));
            if let Some(line) = plan.lines.get(&node.range().start) {
                self.offer_values(node, line)?;
                self.sub_offers(node, &plan);
                if let Some(entries) = plan.comments.get(&node.range().start) {
                    self.generated(node, "BidComm", super::bid::comments(entries));
                }
                if plan.indicators.contains_key(&node.range().start) {
                    self.generated(
                        node,
                        "Sustainability",
                        super::bid::indicators(&plan, node.range().start),
                    );
                }
                if matches!(kind, "New" | "Modified") || node.tag_name().name() == "MarkupItem" {
                    self.fill_labels(node, &line.texts);
                } else if !line.texts.is_empty() {
                    let body = super::bid::description(
                        &line.texts,
                        member(node, "Description").and_then(|d| d.attribute("ID")),
                        true,
                        self.target.root.at("Award/BoQ/BoQBody/Itemlist/Item/Description/CompleteText/DetailTxt/TextComplement")
                            .is_some_and(|t| t.requires("ComplCaption")),
                    );
                    self.generated(node, "Description", body);
                }
            }
        }
        self.bid = Some(Response {
            plan,
            bidder: data.bid.bidder.as_ref(),
        });
        Ok(())
    }

    // X85 tgItem still requires QU in 3.2–3.4. tgMarkupItem requires type and description.
    pub(super) fn compact(&self, node: Node<'_, '_>, tag: &str) -> bool {
        let Some(offer) = self.alternative else {
            return false;
        };
        if !matches!(node.tag_name().name(), "Item" | "MarkupItem") {
            return false;
        }
        if tag == "QtyTBD" {
            return true;
        }
        if !matches!(status(offer, node), "Identical" | "N/A") {
            return false;
        }
        // X85 tgSubDescr needs its source description even on an Identical item.
        if matches!(tag, "SumDescr" | "SubDescr" | "RefRNo" | "RefDescr")
            && super::contract::nodes(node, "SubDescr").any(|n| self.changes.contains_key(&n))
        {
            return false;
        }
        match node.tag_name().name() {
            "Item" => {
                tag != "QU"
                    || !self
                        .target
                        .root
                        .at("Award/BoQ/BoQBody/Itemlist/Item")
                        .is_some_and(|i| i.requires(tag))
            }
            _ => !matches!(tag, "MarkupType" | "Description" | "MarkupSubQty"),
        }
    }

    fn sub_offers(&mut self, node: Node<'a, 'a>, plan: &crate::award::preparation::Plan) {
        if plan.subitems.is_empty() {
            return;
        }
        for part in super::contract::nodes(node, "SubDescr") {
            let Some(input) = plan.subitems.get(&part.range().start) else {
                continue;
            };
            if let Some(desc) = member(part, "Description")
                && let Some(texts) = plan.descriptions.get(&desc.range().start)
            {
                self.fill_labels(part, texts);
            }
            if let Some(quantity) = &input.quantity {
                self.replace(part, "Qty", Some(quantity.lexical()));
            }
            self.replace(
                part,
                "UP",
                input.price.as_ref().map(crate::Decimal::lexical),
            );
            for (key, value) in COMPONENTS.iter().zip(&input.components) {
                self.replace(part, key, value.as_ref().map(crate::Decimal::lexical));
            }
        }
    }

    fn offer_values(&mut self, node: Node<'a, 'a>, line: &Line) -> Result<(), Diagnostic> {
        let offer = &line.offer;
        if line.free {
            self.replace(
                node,
                "Qty",
                offer.quantity.as_ref().map(crate::Decimal::lexical),
            );
        }
        self.replace(
            node,
            "UP",
            offer.unit_price.as_ref().map(crate::Decimal::lexical),
        );
        for (key, value) in COMPONENTS.iter().zip(&line.components) {
            self.replace(node, key, value.as_ref().map(crate::Decimal::lexical));
        }
        self.replace(
            node,
            "Markup",
            offer.markup_percent.as_ref().map(crate::Decimal::lexical),
        );
        self.amount(node, node, "ITMarkup", line.base.as_ref())?;
        self.replace(
            node,
            "DiscountPcnt",
            line.discount.as_ref().map(crate::Decimal::lexical),
        );
        if !line.unit_only {
            self.amount(node, node, "IT", offer.contribution.as_ref().map(|n| &n.0))?;
        }
        Ok(())
    }

    fn fill_labels(&mut self, node: Node<'a, 'a>, texts: &[(String, String)]) {
        let Some(desc) = member(node, "Description") else {
            return;
        };
        for n in desc.descendants().filter(|n| {
            n.tag_name().name() == "TextComplement" && n.attribute("Kind") == Some("Bidder")
        }) {
            if let Some((_, value)) = texts
                .iter()
                .find(|(k, _)| Some(k.as_str()) == n.attribute("MarkLbl"))
            {
                self.generated(
                    n,
                    "ComplBody",
                    format!(
                        "<ComplBody><span>{}</span></ComplBody>",
                        escape(value).replace('\r', "&#13;")
                    ),
                );
                self.replace(n, "ComplBodyDec", None);
                self.replace(n, "ComplBodyInt", None);
            }
        }
    }
}
