//! Bidder prices, texts and totals for X83 to X84, shared with the X85 route.
use super::{Node, Writer};
use crate::{
    BidData, Bidder, Diagnostic,
    award::{Award, Issue, preparation::Plan},
    pricing::Adjustment,
    translator::{error, fields::categories},
};
use quick_xml::escape::escape;
use std::fmt::Write;

pub(super) struct Response<'a> {
    pub(super) plan: Plan,
    pub(super) bidder: Option<&'a Bidder>,
}

impl<'a> Writer<'a> {
    // X84/X85 tgItem, tgMarkupItem and tgTotals share the same DiscountPcnt facets.
    pub(super) fn validate_discounts(
        &self,
        award: &Award,
        data: &BidData,
    ) -> Result<(), Diagnostic> {
        let (digits, scale) = self.target.profile.version.translator().discount;
        if let Some((id, _)) = data.discounts.iter().find(|(_, d)| !d.fits(digits, scale))
            && let Some(row) = award
                .positions
                .iter()
                .find(|p| p.item.id.as_ref() == Some(id))
        {
            return Err(self.source.at(
                row.item.offset,
                "phase.discount",
                format!("DiscountPcnt outside GAEB tgDecimal_{digits}_{scale}"),
            ));
        }
        for section in &award.sections {
            let Some(id) = &section.id else { continue };
            if data
                .section_discounts
                .get(id)
                .is_some_and(|rate| !rate.fits(digits, scale))
                || data.section_amounts.get(id).is_some_and(|d| !d.fits(13, 2))
            {
                return Err(self.source.at(section.offset, "phase.discount",
                    format!("GAEB tgTotals requires DiscountPcnt tgDecimal_{digits}_{scale} or DiscountAmt tgDecimal_13_2")));
            }
        }
        Ok(())
    }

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
        self.validate_discounts(request, data)?;
        let diagnostic = |issue: Issue| self.source.diagnostic(issue);
        let mut plan =
            Plan::prepare(request, data, self.target.profile.rules()).map_err(diagnostic)?;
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
        let address = self.target.root.at("Award/CTR/Address");
        for (tag, value) in [
            ("Name1", &input.name),
            ("Street", &input.street),
            ("PCode", &input.postal_code),
            ("City", &input.city),
        ] {
            if !value.trim().is_empty() {
                self.field(tag, value);
            } else if address.is_some_and(|a| a.requires(tag)) {
                self.open.push(error(
                    node,
                    "phase.bidder",
                    &format!("missing CTR/Address/{tag}"),
                ));
            }
        }
        self.xml.push_str("</Address></CTR>");
    }

    pub(super) fn bid_text(&mut self, node: Node<'_, '_>) -> bool {
        let Some(bid) = &self.bid else { return false };
        match node.tag_name().name() {
            "Remark" | "PerfDescr" => !node
                .children()
                .any(|n| bid.plan.descriptions.contains_key(&n.range().start)),
            "Description" => {
                if let Some(texts) = bid.plan.descriptions.get(&node.range().start) {
                    self.xml
                        .push_str(&description(texts, node.attribute("ID"), false, false));
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn bid_line(&mut self, node: Node<'_, '_>) -> Result<(), Diagnostic> {
        let line = self
            .bid
            .as_ref()
            .and_then(|b| b.plan.lines.get(&node.range().start))
            .ok_or_else(|| error(node, "phase.item", "missing item projection"))?;
        let offer = &line.offer;
        if offer.not_offered {
            super::field(&mut self.xml, "NotOffered", "Yes");
        }
        if line.free
            && let Some(quantity) = &offer.quantity
        {
            super::field(&mut self.xml, "Qty", quantity.lexical());
        }
        unit_price(&mut self.xml, offer.unit_price.as_ref(), &line.components);
        if let Some(base) = &line.base {
            super::contract::representable(node, "ITMarkup", base)?;
            super::field(&mut self.xml, "ITMarkup", &base.to_plain_string());
        }
        if let Some(percent) = &offer.markup_percent {
            super::field(&mut self.xml, "Markup", percent.lexical());
        }
        if let Some(discount) = &line.discount {
            super::field(&mut self.xml, "DiscountPcnt", discount.lexical());
        }
        if !line.unit_only
            && let Some(amount) = &offer.contribution
        {
            super::contract::representable(node, "IT", &amount.0)?;
            super::field(&mut self.xml, "IT", &amount.to_plain_string());
        }
        let id = super::member(node, "Description").and_then(|d| d.attribute("ID"));
        if !line.texts.is_empty() || id.is_some() {
            self.xml
                .push_str(&description(&line.texts, id, false, false));
        }
        if let Some(bid) = &self.bid {
            if let Some(entries) = bid.plan.comments.get(&node.range().start) {
                self.xml.push_str(&comments(entries));
            }
            subitems(&mut self.xml, node, &bid.plan);
            self.xml
                .push_str(&indicators(&bid.plan, node.range().start));
        }
        Ok(())
    }

    pub(super) fn totals(&mut self, node: Node<'_, '_>) -> Result<(), Diagnostic> {
        let path = categories(node, self.source.identified()?.namespace)?;
        if let Some(bid) = &self.bid
            && let Some(totals) = self.bid_totals(node, &bid.plan, &path)?
        {
            self.xml.push_str(&totals);
        }
        Ok(())
    }

    /// The `Totals` of a bid section. GAEB 3.2–3.4 §2.1.2: amounts beyond
    /// eleven integer digits are refused, since no valid bid can state them.
    pub(super) fn bid_totals(
        &self,
        node: Node<'_, '_>,
        plan: &Plan,
        path: &[String],
    ) -> Result<Option<String>, Diagnostic> {
        let Some(row) = plan.totals.get(path) else {
            return Ok(None);
        };
        super::contract::representable(node, "Total", &row.total)?;
        super::contract::representable(node, "TotAfterDisc", &row.net)?;
        let mut xml = format!("<Totals><Total>{}</Total>", row.total.to_plain_string());
        let discount = match &row.adjustment {
            Some(Adjustment::Percent(p)) => Some(("DiscountPcnt", p)),
            Some(Adjustment::Amount(a)) => Some(("DiscountAmt", a)),
            _ => None,
        };
        if let Some((tag, value)) = discount {
            super::field(&mut xml, tag, value.lexical());
            super::field(&mut xml, "TotAfterDisc", &row.net.to_plain_string());
        }
        if path.is_empty()
            && let Some(vat) = &plan.vat
        {
            super::contract::representable(node, "TotalGross", vat.gross.value())?;
            super::field(&mut xml, "VAT", vat.rate.lexical());
            // GAEB 3.1 tgTotals has no separate VATAmount.
            if self
                .target
                .root
                .at("Award/BoQ/BoQInfo/Totals/VATAmount")
                .is_some()
            {
                super::field(&mut xml, "VATAmount", vat.amount.lexical());
            }
            super::field(&mut xml, "TotalGross", vat.gross.lexical());
        }
        xml.push_str("</Totals>");
        Ok(Some(xml))
    }
}

fn unit_price(
    xml: &mut String,
    price: Option<&crate::Decimal>,
    components: &[Option<crate::Decimal>],
) {
    if let Some(up) = price {
        super::field(xml, "UP", up.lexical());
    }
    for (name, value) in super::super::COMPONENTS.iter().zip(components) {
        if let Some(value) = value {
            super::field(xml, name, value.lexical());
        }
    }
}

fn subitems(xml: &mut String, node: Node<'_, '_>, plan: &Plan) {
    if plan.subitems.is_empty() {
        return;
    }
    for part in super::contract::nodes(node, "SubDescr") {
        let Some(input) = plan.subitems.get(&part.range().start) else {
            continue;
        };
        let Some(number) = crate::translator::fields::text(part, "SubDNo") else {
            continue;
        };
        xml.push_str("<SubDescr>");
        super::field(xml, "SubDNo", &number);
        if let Some(desc) = super::member(part, "Description")
            && let Some(texts) = plan.descriptions.get(&desc.range().start)
        {
            xml.push_str(&description(texts, desc.attribute("ID"), false, false));
        }
        if let Some(qty) = &input.quantity {
            super::field(xml, "Qty", qty.lexical());
        }
        unit_price(xml, input.price.as_ref(), &input.components);
        xml.push_str("</SubDescr>");
    }
}

pub(super) fn comments(entries: &[String]) -> String {
    let mut xml = String::new();
    for entry in entries {
        // XML 1.0 §2.11 normalizes literal CR, including a CR within CRLF.
        let text = escape(entry).replace('\r', "&#13;");
        let _ = write!(xml, "<BidComm><span>{text}</span></BidComm>");
    }
    xml
}

pub(super) fn description(
    texts: &[(String, String)],
    id: Option<&str>,
    marked: bool,
    wrappers: bool,
) -> String {
    let mut body = String::from("<Description");
    if let Some(id) = id {
        let _ = write!(body, r#" ID="{}""#, super::attribute(id));
    }
    body.push_str("><CompleteText>");
    if marked {
        body.push_str("<ComplTSB>Yes</ComplTSB>");
    }
    body.push_str("<DetailTxt>");
    let caption = if wrappers { "<ComplCaption/>" } else { "" };
    let tail = if wrappers { "<ComplTail/>" } else { "" };
    for (label, value) in texts {
        let _ = write!(
            body,
            r#"<TextComplement MarkLbl="{}" Kind="Bidder">{caption}<ComplBody><span>{}</span></ComplBody>{tail}</TextComplement>"#,
            super::attribute(label),
            escape(value).replace('\r', "&#13;")
        );
    }
    body.push_str("</DetailTxt></CompleteText></Description>");
    body
}

// X84 and X85 tgItem place Sustainability after the description and quantity data.
pub(super) fn indicators(plan: &Plan, offset: usize) -> String {
    let Some(values) = plan.indicators.get(&offset).filter(|v| !v.is_empty()) else {
        return String::new();
    };
    let mut xml = String::from("<Sustainability>");
    for answer in values {
        let data = &answer.data;
        let _ = write!(xml, r#"<Indicator Key="{}""#, super::attribute(&answer.key));
        for (attr, value) in [
            ("Value", data.value.as_ref().map(crate::Decimal::lexical)),
            ("UoM", data.unit.as_deref()),
            ("ConversionFactor", answer.factor.as_deref()),
        ] {
            if let Some(text) = value {
                let _ = write!(xml, r#" {attr}="{}""#, super::attribute(text));
            }
        }
        xml.push('>');
        if let Some(source) = &data.source {
            super::field(&mut xml, "Source", source);
        }
        if let Some(comment) = &data.comment {
            super::field(&mut xml, "Comment", comment);
        }
        for (key, value) in &data.stages {
            let _ = write!(
                xml,
                r#"<Stage Key="{}" Value="{}"/>"#,
                escape(key),
                value.lexical()
            );
        }
        xml.push_str("</Indicator>");
    }
    xml.push_str("</Sustainability>");
    xml
}
