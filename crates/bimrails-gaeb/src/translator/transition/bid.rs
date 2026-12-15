use super::{Node, Writer};
use crate::{
    BidData, Bidder, Diagnostic,
    award::{Issue, preparation::Plan},
    translator::{award::categories, error},
};
use quick_xml::escape::escape;
use std::fmt::Write;

pub(super) struct Response<'a> {
    plan: Plan,
    bidder: Option<&'a Bidder>,
}

impl<'a> Writer<'a> {
    pub(super) fn prepare(&mut self, data: &'a BidData) -> Result<(), Diagnostic> {
        let request = self.source.bid_model("83")?;
        if self
            .data
            .boq_id
            .is_some_and(|key| request.key.as_deref() != Some(key))
        {
            return Err(self.source.at(
                request.key_offset,
                "phase.key",
                "the bidder cannot change BoQID (GAEB 3.2–3.4 §4.6.1)".into(),
            ));
        }
        let diagnostic = |issue: Issue| self.source.at(issue.offset, issue.code, issue.message);
        let mut plan = Plan::prepare(request, data, self.target.profile).map_err(diagnostic)?;
        self.open.extend(plan.open.drain(..).map(diagnostic));
        self.bid = Some(Response {
            plan,
            bidder: data.bidder.as_ref(),
        });
        Ok(())
    }

    pub(super) fn contractor(&mut self, node: Node<'_, '_>) {
        let Some(input) = self
            .bid
            .as_ref()
            .and_then(|b| b.bidder)
            .or_else(|| self.time_bid.and_then(|b| b.bidder.as_ref()))
        else {
            self.open
                .push(error(node, "phase.bidder", "missing CTR/Address"));
            return;
        };
        self.xml.push_str("<CTR><Address>");
        let legacy = self.target.profile.version == "3.1";
        for (tag, value, required) in [
            ("Name1", &input.name, true),
            ("Street", &input.street, !legacy),
            ("PCode", &input.postal_code, true),
            ("City", &input.city, !legacy),
        ] {
            if !value.trim().is_empty() {
                self.field(tag, value);
            } else if required {
                self.open.push(error(
                    node,
                    "phase.bidder",
                    &format!("missing CTR/Address/{tag}"),
                ));
            }
        }
        self.xml.push_str("</Address></CTR>");
    }

    pub(super) fn bid_line(&mut self, node: Node<'_, '_>) -> Result<(), Diagnostic> {
        let line = self
            .bid
            .as_ref()
            .and_then(|b| b.plan.lines.get(&node.range().start))
            .ok_or_else(|| error(node, "phase.item", "missing item projection"))?;
        let offer = &line.offer;
        if line.free
            && let Some(quantity) = &offer.quantity
        {
            super::field(&mut self.xml, "Qty", quantity.lexical());
        }
        if let Some(up) = &offer.unit_price {
            super::field(&mut self.xml, "UP", up.lexical());
        }
        for (name, value) in super::super::COMPONENTS.iter().zip(&line.components) {
            if let Some(value) = value {
                super::field(&mut self.xml, name, value.lexical());
            }
        }
        if let Some(base) = &line.base {
            super::field(&mut self.xml, "ITMarkup", &base.to_plain_string());
        }
        if let Some(percent) = &offer.markup_percent {
            super::field(&mut self.xml, "Markup", percent.lexical());
        }
        if !line.unit_only
            && let Some(amount) = &offer.contribution
        {
            super::field(&mut self.xml, "IT", &amount.to_plain_string());
        }
        if !line.texts.is_empty() {
            self.xml.push_str("<Description><CompleteText><DetailTxt>");
            for (label, text) in &line.texts {
                let _ = write!(
                    self.xml,
                    r#"<TextComplement MarkLbl="{}" Kind="Bidder"><ComplBody><span>{}</span></ComplBody></TextComplement>"#,
                    escape(label),
                    escape(text)
                );
            }
            self.xml
                .push_str("</DetailTxt></CompleteText></Description>");
        }
        Ok(())
    }

    pub(super) fn totals(&mut self, node: Node<'_, '_>) -> Result<(), Diagnostic> {
        let path = categories(node, self.source.identified()?.namespace)?;
        if let Some(Some(amount)) = self.bid.as_ref().and_then(|b| b.plan.totals.get(&path)) {
            let _ = write!(
                self.xml,
                "<Totals><Total>{}</Total></Totals>",
                amount.to_plain_string()
            );
        }
        Ok(())
    }
}
