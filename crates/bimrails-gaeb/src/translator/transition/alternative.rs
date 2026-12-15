use super::{Derivation, Inputs, Node, Writer, bid::Response, contract::items, member, parse};
use crate::{
    AlternativeData, Diagnostic, Document, IssueData,
    award::{
        alternative::{self, Entry},
        preparation::Line,
    },
    translator::{
        COMPONENTS,
        award::{project, text},
    },
};
use quick_xml::escape::escape;

impl Document {
    /// Prepare a complete X85 from an X83 with proposed new and modified items.
    ///
    /// # Errors
    /// Rejects inconsistent bid data, unknown item IDs and invalid statuses.
    pub fn prepare_alternative(
        &self,
        data: &IssueData<'_>,
        offer: &AlternativeData,
    ) -> Result<Derivation, Diagnostic> {
        self.transfer(
            "85",
            data,
            Inputs {
                alternative: Some(offer),
                ..Inputs::default()
            },
        )
    }

    /// Check a complete X85 against the original X83 by OZ.
    ///
    /// # Errors
    /// Requires identifiable X83 and X85 documents of the same version.
    pub fn check_alternative(&self, bid: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let source = self.bid_model("83")?;
        let target = bid.identified()?;
        if target.phase != "85" || self.identified()?.version != target.version {
            return Err(bid.at(
                0,
                "gaeb.phase",
                "expected X83 and X85 of the same version".into(),
            ));
        }
        let xml = parse(bid.as_bytes())?;
        let root = xml.root_element();
        let reply = project(root, target)?;
        let entries: Vec<_> = items(root).map(entry).collect();
        Ok(alternative::check(source, &reply, &entries)
            .into_iter()
            .map(|e| bid.at(e.offset, e.code, e.message))
            .collect())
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
        priced: ["UP", "IT", "Markup", "ITMarkup"]
            .iter()
            .any(|k| member(node, k).is_some()),
    }
}

fn status<'a>(offer: &'a AlternativeData, node: Node<'_, '_>) -> &'a str {
    offer.status(node.attribute("ID").unwrap_or_default())
}

impl<'a> Writer<'a> {
    pub(super) fn alternative(
        &mut self,
        root: Node<'a, 'a>,
        data: &'a AlternativeData,
    ) -> Result<(), Diagnostic> {
        let model = project(root, self.source.identified()?)?;
        let allowed = member(root, "PrjInfo")
            .and_then(|n| text(n, "AlterBidPerm"))
            .as_deref()
            == Some("Yes");
        let diagnostic = |e: crate::award::Issue| self.source.at(e.offset, e.code, e.message);
        let mut plan = data
            .prepare(model, self.target.profile, allowed)
            .map_err(diagnostic)?;
        self.open.extend(plan.open.drain(..).map(diagnostic));
        self.alternative = Some(data);
        // In X85 tgBoQInfo, Totals precedes the catalogue and quantity metadata.
        if let Some(info) = member(root, "Award")
            .and_then(|award| member(award, "BoQ"))
            .and_then(|bill| member(bill, "BoQInfo"))
            && let Some(Some(total)) = plan.totals.get(&Vec::new())
        {
            self.generated(
                info,
                "Totals",
                format!(
                    "<Totals><Total>{}</Total></Totals>",
                    total.to_plain_string()
                ),
            );
        }
        for node in items(root) {
            let kind = status(data, node);
            self.replace(node, "AlterBidStatus", Some(kind));
            if let Some(line) = plan.lines.get(&node.range().start) {
                self.offer_values(node, line);
                if matches!(kind, "New" | "Modified") || node.tag_name().name() == "MarkupItem" {
                    self.fill_labels(node, line);
                } else if !line.texts.is_empty() {
                    let body = super::bid::description(
                        &line.texts,
                        true,
                        self.target.profile.version == "3.1",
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
        match node.tag_name().name() {
            "Item" => tag != "QU" || self.target.profile.version == "3.1",
            _ => !matches!(tag, "MarkupType" | "Description" | "MarkupSubQty"),
        }
    }

    fn offer_values(&mut self, node: Node<'a, 'a>, line: &Line) {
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
        self.amount(node, node, "ITMarkup", line.base.as_ref());
        if !line.unit_only {
            self.amount(node, node, "IT", offer.contribution.as_ref());
        }
    }

    fn fill_labels(&mut self, node: Node<'a, 'a>, line: &Line) {
        for n in node.descendants().filter(|n| {
            n.tag_name().name() == "TextComplement" && n.attribute("Kind") == Some("Bidder")
        }) {
            if let Some((_, value)) = line
                .texts
                .iter()
                .find(|(k, _)| Some(k.as_str()) == n.attribute("MarkLbl"))
            {
                self.generated(
                    n,
                    "ComplBody",
                    format!("<ComplBody><span>{}</span></ComplBody>", escape(value)),
                );
                self.replace(n, "ComplBodyDec", None);
                self.replace(n, "ComplBodyInt", None);
            }
        }
    }
}
