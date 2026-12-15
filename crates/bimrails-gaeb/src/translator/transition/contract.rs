use super::{Node, Shape, Step, Writer, calendar, field, member};
use crate::{
    AwardData, Diagnostic, Document,
    award::contract::{Choices, Prices, price},
    translator::{
        award::{
            categories, project, required, text,
            totals::{adjustment, number},
        },
        error,
    },
};
use bigdecimal::BigDecimal;
use std::collections::HashMap;

type Element<'a> = Node<'a, 'a>;

pub(super) enum Change<'a> {
    Copy(Vec<Element<'a>>),
    Generated(String),
}

pub(super) type Changes<'a> = HashMap<Element<'a>, HashMap<&'static str, Change<'a>>>;

pub(super) fn nodes<'a>(
    root: Element<'a>,
    name: &'static str,
) -> impl Iterator<Item = Element<'a>> {
    let ns = root.tag_name().namespace().unwrap_or_default();
    root.descendants()
        .filter(move |n| n.has_tag_name((ns, name)))
}

pub(super) fn items(root: Element<'_>) -> impl Iterator<Item = Element<'_>> {
    let ns = root.tag_name().namespace().unwrap_or_default();
    nodes(root, "Itemlist")
        .flat_map(|list| list.children())
        .filter(move |n| n.has_tag_name((ns, "Item")) || n.has_tag_name((ns, "MarkupItem")))
}

impl<'a> Writer<'a> {
    pub(super) fn generated(&mut self, node: Element<'a>, key: &'static str, xml: String) {
        self.changes
            .entry(node)
            .or_default()
            .insert(key, Change::Generated(xml));
    }

    pub(super) fn replace(&mut self, node: Element<'a>, key: &'static str, value: Option<&str>) {
        let mut xml = String::new();
        if let Some(text) = value {
            field(&mut xml, key, text);
        }
        self.generated(node, key, xml);
    }

    pub(super) fn copy(&mut self, node: Element<'a>, source: Element<'a>, key: &'static str) {
        let ns = source.tag_name().namespace().unwrap_or_default();
        let copies: Vec<_> = source
            .children()
            .filter(|n| n.has_tag_name((ns, key)))
            .collect();
        if !copies.is_empty() {
            self.changes
                .entry(node)
                .or_default()
                .insert(key, Change::Copy(copies));
        }
    }

    // X83 and X84 carry disjoint parts of the X86 sequence. Insert each
    // replacement at its target schema position, including repeated elements.
    pub(super) fn merge(
        &mut self,
        node: Element<'a>,
        shape: Shape,
        stack: &mut Vec<Step<'a>>,
    ) -> bool {
        let Some(mut changes) = self.changes.remove(&node) else {
            return false;
        };
        let ns = node.tag_name().namespace().unwrap_or_default();
        let mut kept = vec![];
        for (tag, kind) in shape.elements().rev() {
            if tag == "DP" && !matches!(self.route.strategy, super::Strategy::Takeoff) {
                kept.push(tag);
                continue;
            }
            let children = match changes.remove(tag) {
                Some(Change::Copy(copies)) => copies,
                Some(Change::Generated(xml)) => {
                    if !xml.is_empty() {
                        stack.push(Step::Xml(xml));
                        kept.push(tag);
                    }
                    continue;
                }
                None if self.compact(node, tag) => continue,
                None => node
                    .children()
                    .filter(|n| n.has_tag_name((ns, tag)))
                    .collect(),
            };
            for child in children.into_iter().rev() {
                stack.push(Step::Start(child, kind));
                kept.push(tag);
            }
        }
        self.required(node, shape, &kept);
        true
    }

    // GAEB 3.1 §4.3, 3.2–3.4 §3.3, X86 tgAwardInfo and tgOWN.
    fn contract_header(
        &mut self,
        request: Element<'a>,
        response: Element<'a>,
        data: &AwardData,
    ) -> Result<(), Diagnostic> {
        self.copy(request, response, "CTR");
        self.copy(request, response, "WgChange");
        if member(response, "CTR").is_none() {
            self.open.push(error(
                request,
                "phase.bidder",
                "missing selected contractor",
            ));
            self.replace(request, "CTR", None);
        }
        let info = member(request, "AwardInfo").or_else(|| {
            self.copy(request, response, "AwardInfo");
            member(response, "AwardInfo")
        });
        let at = info.unwrap_or(request);
        let number = data
            .contract_number
            .as_deref()
            .filter(|v| !v.trim().is_empty());
        let issued = data
            .contract_date
            .as_deref()
            .filter(|v| !v.trim().is_empty());
        if issued.is_some_and(|v| !calendar(v)) || number.is_some_and(|s| s.chars().count() > 20) {
            return Err(error(
                at,
                "phase.contract",
                "invalid contract date or number",
            ));
        }
        let mut xml = String::from("<AwardInfo>");
        for (key, value) in [("ContrNo", number), ("ContrDate", issued)] {
            if value.is_none() {
                self.open.push(error(
                    at,
                    "phase.contract",
                    &format!("missing AwardInfo/{key}"),
                ));
            }
            if let Some(node) = info {
                self.replace(node, key, value);
            } else if let Some(v) = value {
                field(&mut xml, key, v);
            }
        }
        if let Some(node) = info {
            if let Some(offer) = member(response, "AwardInfo") {
                self.copy(node, offer, "BidDate");
                self.copy(node, offer, "CashDiscount");
            }
        } else {
            xml.push_str("</AwardInfo>");
            self.generated(request, "AwardInfo", xml);
        }
        self.owner(request, data)
    }

    fn owner(&mut self, request: Element<'a>, data: &AwardData) -> Result<(), Diagnostic> {
        let own = member(request, "OWN");
        if own.and_then(|n| member(n, "Address")).is_some() {
            if data.owner.is_some() {
                return Err(error(
                    request,
                    "phase.owner",
                    "existing authority address cannot be replaced",
                ));
            }
            return Ok(());
        }
        let Some(owner) = &data.owner else {
            if self.target.profile.version != "3.1" {
                self.open.push(error(
                    own.unwrap_or(request),
                    "phase.owner",
                    "missing contracting authority address",
                ));
            }
            return Ok(());
        };
        let mut address = String::from("<Address>");
        for (key, value) in [
            ("Name1", &owner.name),
            ("Street", &owner.street),
            ("PCode", &owner.postal_code),
            ("City", &owner.city),
        ] {
            if value.trim().is_empty() {
                self.open.push(error(
                    request,
                    "phase.owner",
                    &format!("missing OWN/Address/{key}"),
                ));
            } else {
                field(&mut address, key, value);
            }
        }
        address.push_str("</Address>");
        if let Some(node) = own {
            self.generated(node, "Address", address);
        } else {
            self.generated(request, "OWN", format!("<OWN>{address}</OWN>"));
        }
        Ok(())
    }

    // GAEB 3.1 DA84 and 3.2–3.4 §3.3. Keep the invitation's caption
    // and tail and fill only the bidder's requested gap.
    fn complements(&mut self, item: Element<'a>, response: Element<'a>) {
        let labels = |row: Element<'a>| {
            nodes(row, "TextComplement")
                .filter(|n| n.attribute("Kind") == Some("Bidder"))
                .filter_map(|n| Some((n.attribute("MarkLbl")?, n)))
        };
        let replies: HashMap<_, _> = labels(response).collect();
        for (label, gap) in labels(item) {
            if let Some(&reply) = replies.get(label) {
                for tag in ["ComplBody", "ComplBodyDec", "ComplBodyInt"] {
                    self.copy(gap, reply, tag);
                }
            }
        }
    }
    fn offered(&mut self, request: Element<'a>, response: Element<'a>) {
        for tag in [
            "UP",
            "UP110",
            "UPComp1",
            "UPComp2",
            "UPComp3",
            "UPComp4",
            "UPComp5",
            "UPComp6",
            "DiscountPcnt",
            "Markup",
            "TimeQu",
            "VAT",
            "BidComm",
            "Product",
            "Sustainability",
        ] {
            self.copy(request, response, tag);
        }
        if member(request, "QtyTBD").is_some() {
            self.copy(request, response, "Qty");
            self.copy(request, response, "QtyDeterm");
        }
    }
    fn detail(&mut self, item: Element<'a>, reply: Element<'a>) {
        self.offered(item, reply);
        self.complements(item, reply);
        let sub: HashMap<_, _> = nodes(reply, "SubDescr")
            .filter_map(|n| Some((text(n, "SubDNo")?, n)))
            .collect();
        for part in nodes(item, "SubDescr") {
            if let Some(other) = text(part, "SubDNo").and_then(|id| sub.get(&id)) {
                self.offered(part, *other);
            }
        }
    }
    fn supplement_status(
        &mut self,
        node: Element<'a>,
        choices: &mut Choices,
        data: &AwardData,
    ) -> Result<(), Diagnostic> {
        let number = text(node, "CONo").and_then(|v| v.trim().parse::<u16>().ok());
        if !matches!(number, Some(1..=998)) {
            return Ok(());
        }
        let owner = if node.tag_name().name() == "BoQInfo" {
            node.parent_element().unwrap_or(node)
        } else {
            node
        };
        let id = owner
            .attribute("ID")
            .ok_or_else(|| error(owner, "phase.id", "missing supplement ID"))?;
        let status = choices
            .supplement(data, id.trim(), node.range().start)
            .map_err(|issue| self.source.at(issue.offset, issue.code, issue.message))?;
        self.replace(node, "COStatus", status);
        Ok(())
    }

    fn execution(
        &mut self,
        node: Element<'a>,
        choices: &mut Choices,
        data: &AwardData,
    ) -> Result<Option<bool>, Diagnostic> {
        self.supplement_status(node, choices, data)?;
        let (group, serial) = if node.tag_name().name() == "BoQCtgy" {
            ("ALNBGroupNo", "ALNBSerNo")
        } else {
            ("ALNGroupNo", "ALNSerNo")
        };
        let at = node.range().start;
        let mut include = Some(true);
        if let Some(id) = text(node, group) {
            let value = text(node, serial)
                .unwrap_or_else(|| "0".to_owned())
                .parse::<u16>()
                .map_err(|_| error(node, "phase.alternative", "invalid execution serial"))?;
            include = choices.alternative(data, &id, value, at);
            let status = match (value, include) {
                (0, Some(false)) => Some("BasReject"),
                (1.., Some(true)) => Some("AltAccept"),
                _ => None,
            };
            self.replace(node, "Accepted", status);
        }
        if member(node, "Provis").is_some() {
            let id = node
                .attribute("ID")
                .ok_or_else(|| error(node, "phase.id", "missing provisional item ID"))?;
            let decision = choices.provisional(data, id, at);
            self.replace(
                node,
                "ProvisAccpt",
                decision.map(|yes| if yes { "Yes" } else { "No" }),
            );
            include = include.zip(decision).map(|(a, b)| a && b);
        }
        Ok(include)
    }

    pub(super) fn amount(
        &mut self,
        item: Element<'a>,
        reply: Element<'a>,
        key: &'static str,
        expected: Option<&BigDecimal>,
    ) {
        if let Some(value) = expected
            && text(reply, key)
                .as_deref()
                .and_then(crate::Decimal::parse)
                .is_some_and(|offered| offered.value() == value)
        {
            self.copy(item, reply, key);
        } else {
            self.replace(
                item,
                key,
                expected.map(BigDecimal::to_plain_string).as_deref(),
            );
        }
    }

    pub(super) fn totals_for_contract(
        &mut self,
        node: Element<'a>,
        reply: Element<'a>,
        include: bool,
        prices: &mut Prices,
    ) -> Result<(), Diagnostic> {
        let path = categories(node, self.source.identified()?.namespace)?;
        let totals = member(reply, "Totals");
        let change = totals.map(adjustment).transpose()?.flatten();
        let Some((total, net)) = prices.close(path, include, change.as_ref()) else {
            if let Some(group) = member(node, "Totals") {
                for tag in [
                    "Total",
                    "TotAfterDisc",
                    "TotalNet",
                    "VATAmount",
                    "TotalGross",
                ] {
                    self.replace(group, tag, None);
                }
            }
            return Ok(());
        };
        let Some(group) = totals else {
            self.generated(
                node,
                "Totals",
                format!(
                    "<Totals><Total>{}</Total></Totals>",
                    total.to_plain_string()
                ),
            );
            return Ok(());
        };
        self.copy(node, reply, "Totals");
        if number(group, "Total")?
            .as_ref()
            .is_some_and(|v| v.value() == &total)
        {
            return Ok(());
        }
        self.replace(group, "Total", Some(&total.to_plain_string()));
        for tag in ["TotAfterDisc", "TotalNet"] {
            if member(group, tag).is_some() {
                self.replace(group, tag, Some(&net.to_plain_string()));
            }
        }
        if let Some(rate) = number(group, "VAT")? {
            let vat = crate::pricing::surcharge(&net, &rate, None);
            if member(group, "VATAmount").is_some() {
                self.replace(group, "VATAmount", Some(&vat.to_plain_string()));
            }
            self.replace(group, "TotalGross", Some(&(net + vat).to_plain_string()));
        }
        Ok(())
    }

    fn valuation(
        &mut self,
        root: Element<'a>,
        reply: Element<'a>,
        selected: &Document,
        data: &AwardData,
    ) -> Result<(), Diagnostic> {
        let mut request = project(root, self.source.identified()?)?;
        let bid = selected.bid_model(selected.identified()?.phase)?;
        let mut choices = Choices::default();
        let groups = |source: Element<'a>| nodes(source, "BoQInfo").chain(nodes(source, "BoQCtgy"));
        let mut categories = Vec::new();
        for (category, response) in groups(root).zip(groups(reply)) {
            let include = self.execution(category, &mut choices, data)? == Some(true)
                && text(category, "NotApplBoQ").as_deref() != Some("Yes");
            if !include {
                request
                    .omitted
                    .extend(crate::translator::award::omitted_item_ids(category));
            }
            categories.push((category, response, include));
        }
        for ((item, offer), position) in items(root).zip(items(reply)).zip(&mut request.positions) {
            self.detail(item, offer);
            if text(offer, "AlterBidStatus").as_deref() == Some("N/A") {
                self.supplement_status(item, &mut choices, data)?;
                position.unit_only = true;
                continue;
            }
            let include = self.execution(item, &mut choices, data)?;
            position.unit_only = include != Some(true);
        }
        let diagnostic = |i: crate::award::Issue| self.source.at(i.offset, i.code, i.message);
        choices.check(data, request.offset).map_err(diagnostic)?;
        let complete = choices.prices_known();
        self.open.extend(choices.open.into_iter().map(diagnostic));
        let mut prices = price(&request, bid);
        for (((item, response), pos), line) in items(root)
            .zip(items(reply))
            .zip(request.positions)
            .zip(&prices.lines)
        {
            if pos.markup.is_some() && !complete {
                continue;
            }
            self.amount(item, response, "IT", line.total.as_ref());
            if let Some(base) = &line.basis {
                self.amount(item, response, "ITMarkup", Some(base));
            }
            if line.total.is_none() && !pos.unit_only && !pos.item.facts.status.cancelled {
                self.open
                    .push(error(item, "phase.price", "missing offered amount"));
            }
        }
        if complete {
            for (category, response, include) in categories.into_iter().rev() {
                self.totals_for_contract(category, response, include, &mut prices)?;
            }
        }
        Ok(())
    }
    pub(super) fn award(
        &mut self,
        root: Element<'a>,
        bid: &Document,
        offer: Element<'a>,
        data: &AwardData,
    ) -> Result<(), Diagnostic> {
        if self.source.identified()?.version != bid.identified()?.version {
            return Err(error(
                offer,
                "phase.edition",
                "invitation and offer must have the same version",
            ));
        }
        self.contract_header(required(root, "Award")?, required(offer, "Award")?, data)?;
        // GAEB §4.6.3 and tgCOInfo: item decisions take precedence. No collective
        // status or award date is implied by an earlier invitation.
        for info in nodes(root, "COInfo") {
            self.replace(info, "COPhase", Some("SupplAgree"));
            self.replace(info, "COStatus", None);
            self.replace(info, "CODate", None);
        }
        self.valuation(root, offer, bid, data)
    }
}
