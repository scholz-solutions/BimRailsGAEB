//! X83 and X84 to X86 contract award, with the element replacement and totals other routes share.
use super::{Node, Shape, Step, Writer, calendar, field, member};
use crate::{
    AwardData, Diagnostic, Document,
    award::{
        complements::{Passage, links},
        contract::{Choices, Prices, price},
    },
    rules::text::label,
    translator::{
        award::totals::{adjustment, number},
        error,
        fields::{categories, required, supplement_number, text},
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

/// GAEB 3.2–3.4 §2.1.2 and `tgDecimal_13_2`: an amount has at most 11
/// integer digits. Caller prices or quantities that exceed it cannot be
/// written as a valid document.
pub(super) fn representable(
    node: Element<'_>,
    key: &str,
    value: &BigDecimal,
) -> Result<(), Diagnostic> {
    if value.abs() < 100_000_000_000_i64 {
        return Ok(());
    }
    Err(error(
        node,
        "phase.input",
        &format!(
            "{key} {} exceeds the 11 integer digits of an amount (GAEB 3.2–3.4 §2.1.2)",
            value.to_plain_string()
        ),
    ))
}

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

    pub(super) fn copy_fields(&mut self, node: Element<'a>, from: Element<'a>) {
        for &key in self.route.transfer.copies(from.tag_name().name()) {
            self.copy(node, from, key);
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
        // Children are rebuilt by the target's names, so content the target
        // cannot hold is reported here, as `contents` does; a takeoff keeps
        // comments at the end.
        let moved: Vec<Element<'a>> = changes
            .values()
            .filter_map(|change| match change {
                Change::Copy(nodes) => Some(nodes.iter().copied()),
                Change::Generated(_) => None,
            })
            .flatten()
            .collect();
        for child in node.children() {
            if child.is_text() {
                continue;
            }
            if !child.is_element() || child.tag_name().namespace() != Some(ns) {
                self.takeoff_extension(child, stack);
                continue;
            }
            let tag = child.tag_name().name();
            if shape.child(tag).is_none()
                && !changes.contains_key(tag)
                && !moved.iter().any(|n| n.ancestors().any(|a| a == child))
                && self.retains(node, child)
            {
                let reason = self.unrepresentable();
                self.lose(child, crate::translator::conversion::path(child), reason);
            }
        }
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
        self.copy_fields(request, response);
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
                self.copy_fields(node, offer);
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
            if self
                .target
                .root
                .child("Award")
                .is_some_and(|a| a.requires("OWN"))
            {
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
            member(row, "Description")
                .into_iter()
                .flat_map(|d| nodes(d, "TextComplement"))
                .filter(|n| n.attribute("Kind") == Some("Bidder"))
                .filter_map(|n| Some((label(n.attribute("MarkLbl")?), n)))
        };
        let replies: HashMap<_, _> = labels(response).collect();
        for (label, gap) in labels(item) {
            if let Some(&reply) = replies.get(&label)
                && !reply.has_attribute("Empty")
            {
                self.answer(gap, reply);
            }
        }
    }

    // tgTextComplement: Empty=Yes marks a placeholder even when its ComplBody contains text.
    pub(super) fn filled_bidder(&self, gap: Element<'a>) -> bool {
        let Some(changes) = self.changes.get(&gap) else {
            return false;
        };
        self.alternative.is_some()
            || matches!(self.route.strategy, super::Strategy::Contract(_))
                && changes.values().any(|change| match change {
                    Change::Copy(nodes) => nodes
                        .first()
                        .and_then(Node::parent_element)
                        .is_some_and(|parent| !parent.has_attribute("Empty")),
                    Change::Generated(_) => false,
                })
    }

    // GAEB 3.1 §4.3 D84/D86, 3.2–3.4 §3.3 X84/X86 and tgTextComplement.
    fn answer(&mut self, gap: Element<'a>, reply: Element<'a>) {
        for &tag in self.route.transfer.copies("TextComplement") {
            if member(reply, tag).is_some() {
                self.copy(gap, reply, tag);
            } else if member(gap, tag).is_some() {
                self.replace(gap, tag, None);
            }
        }
    }

    fn contract_passages(
        &mut self,
        root: Element<'a>,
        reply: Element<'a>,
        source: &[Passage],
        target: &[Passage],
    ) {
        if target.is_empty() {
            return;
        }
        let labels = |root| {
            nodes(root, "TextComplement")
                .map(|n| (n.range().start, n))
                .collect::<HashMap<_, _>>()
        };
        let prompts = labels(root);
        let answers = labels(reply);
        for link in links(source, target) {
            let Some(&answer) = link.target.and_then(|at| answers.get(&at)) else {
                continue;
            };
            if answer.has_attribute("Empty") {
                continue;
            }
            if let Some(&gap) = prompts.get(&link.source) {
                self.answer(gap, answer);
            }
        }
    }

    fn offered(&mut self, request: Element<'a>, response: Element<'a>) {
        self.copy_fields(request, response);
        if member(request, "QtyTBD").is_some() {
            self.copy(request, response, "Qty");
            self.copy(request, response, "QtyDeterm");
        }
    }
    fn detail(&mut self, item: Element<'a>, reply: Element<'a>) {
        self.offered(item, reply);
        self.complements(item, reply);
        // tgSubDNo is a positive integer up to 99. Preserve the request's spelling.
        let number = |n| text(n, "SubDNo")?.trim().parse::<u8>().ok();
        let sub: HashMap<_, _> = nodes(reply, "SubDescr")
            .filter_map(|n| Some((number(n)?, n)))
            .collect();
        for part in nodes(item, "SubDescr") {
            if let Some(other) = number(part).and_then(|id| sub.get(&id)) {
                self.offered(part, *other);
                self.complements(part, *other);
            }
        }
    }
    fn supplement_status(
        &mut self,
        node: Element<'a>,
        choices: &mut Choices,
        data: &AwardData,
    ) -> Result<(), Diagnostic> {
        if supplement_number(node).is_none() {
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
            .map_err(|issue| self.source.diagnostic(issue))?;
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
    ) -> Result<(), Diagnostic> {
        if let Some(value) = expected {
            representable(item, key, value)?;
        }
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
        Ok(())
    }

    /// Write the totals of a category or bill from its priced lines and
    /// return the net that carries upwards, if the lines determine it.
    pub(super) fn totals_for_contract(
        &mut self,
        node: Element<'a>,
        reply: Element<'a>,
        include: bool,
        prices: &mut Prices,
    ) -> Result<Option<BigDecimal>, Diagnostic> {
        let path = categories(node, self.source.identified()?.namespace)?;
        let change = member(reply, "Totals")
            .map(adjustment)
            .transpose()?
            .flatten();
        let sums = prices.close(path, include, change.as_ref());
        self.write_totals(node, reply, sums.as_ref())?;
        Ok(sums.map(|(_, net)| net))
    }

    /// Write `Total` and the amounts derived from it into the `Totals` of
    /// `node`, or clear them when the amounts are unknown.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "The two currency amounts have arbitrary precision and the same scale"
    )]
    pub(super) fn write_totals(
        &mut self,
        node: Element<'a>,
        reply: Element<'a>,
        sums: Option<&(BigDecimal, BigDecimal)>,
    ) -> Result<(), Diagnostic> {
        let totals = member(reply, "Totals");
        let Some((total, net)) = sums else {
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
        representable(node, "Total", total)?;
        representable(node, "TotAfterDisc", net)?;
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
        // Each stated amount follows the computed one; an equal value keeps
        // its spelling. An unchanged Total does not make a stale net right.
        let set = |writer: &mut Self, tag: &'static str, value: &BigDecimal| {
            if number(group, tag)?.is_none_or(|v| v.value() != value) {
                writer.replace(group, tag, Some(&value.to_plain_string()));
            }
            Ok::<_, Diagnostic>(())
        };
        set(self, "Total", total)?;
        for tag in ["TotAfterDisc", "TotalNet"] {
            if member(group, tag).is_some() {
                set(self, tag, net)?;
            }
        }
        if let Some(rate) = number(group, "VAT")? {
            let vat = crate::pricing::surcharge(net, &rate, None);
            representable(node, "TotalGross", &(net + &vat))?;
            if member(group, "VATAmount").is_some() {
                set(self, "VATAmount", &vat)?;
            }
            set(self, "TotalGross", &(net + vat))?;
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
        let mut request = crate::Translated::<crate::Award>::try_from(self.source)?
            .data
            .clone();
        let bid = selected.bid_model(selected.identified()?.phase.as_str())?;
        self.contract_passages(root, reply, &request.passages, &bid.passages);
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
        let diagnostic = |i: crate::rules::Issue| self.source.diagnostic(i);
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
            self.amount(item, response, "IT", line.total.as_ref())?;
            if let Some(base) = &line.basis {
                self.amount(item, response, "ITMarkup", Some(base))?;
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
