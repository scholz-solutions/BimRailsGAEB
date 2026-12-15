mod alternative;
mod bid;
mod billing;
mod calculation;
mod call_off;
mod contract;
mod difference;
mod estimate;
mod framework;
mod inquiry;
mod resolution;
mod supplement;
mod supplier;
mod takeoff;
mod tender;
mod time;
use super::{
    parse, scalar,
    shapes::{Edition, Shape},
};
use crate::{
    AwardData, BidData, Diagnostic, Document, IssueData, OrderReply, Purchase,
    transition::{self, Strategy, Transition},
};
use quick_xml::escape::escape;
use roxmltree::Node;
use std::fmt::Write;

/// A document for another exchange phase and outstanding issuer input.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Derivation {
    /// New document, independent of its source.
    pub document: Document,
    /// Missing fields, with locations in the source.
    pub open: Vec<Diagnostic>,
}

fn member<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    let namespace = node.tag_name().namespace()?;
    node.children().find(|n| n.has_tag_name((namespace, name)))
}

pub(super) fn calendar(value: &str) -> bool {
    let [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] = *value.as_bytes() else {
        return false;
    };
    if ![y1, y2, y3, y4, m1, m2, d1, d2]
        .iter()
        .all(u8::is_ascii_digit)
    {
        return false;
    }
    let year = value[..4].parse::<u32>().unwrap_or_default();
    let month = value[5..7].parse::<u32>().unwrap_or_default();
    let day = value[8..].parse::<u32>().unwrap_or_default();
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let last = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    year > 0 && (1..=last).contains(&day)
}

#[derive(Default, Clone, Copy)]
struct Inputs<'a> {
    billing: billing::Inputs<'a>,
    bid: Option<&'a BidData>,
    alternative: Option<&'a crate::AlternativeData>,
    time_bid: Option<&'a crate::TimeBid>,
    order: Option<&'a OrderReply>,
    inquiry: Option<&'a crate::Inquiry>,
    purchase: Option<&'a Purchase>,
    supplement: Option<&'a std::collections::BTreeSet<String>>,
    selected: Option<(&'a Document, &'a AwardData)>,
    framework: Option<(&'a Document, &'a crate::TimeAward)>,
    call_off: Option<&'a crate::CallOff>,
    estimate: Option<&'a crate::EstimateData>,
    method: Option<&'a str>,
}

impl Document {
    /// Derive a follow-up document and report outstanding inputs.
    ///
    /// # Errors
    /// Rejects unsupported routes, ambiguous editions and invalid issuer data.
    pub fn derive(&self, phase: &str, data: &IssueData<'_>) -> Result<Derivation, Diagnostic> {
        self.transfer(phase, data, Inputs::default())
    }

    /// Derive an X84 from this X83, retaining the invitation's award key.
    ///
    /// # Errors
    /// Rejects invalid item IDs, attempts to change fixed quantities and invalid headers.
    pub fn prepare_bid(
        &self,
        data: &IssueData<'_>,
        bid: &BidData,
    ) -> Result<Derivation, Diagnostic> {
        self.transfer(
            "84",
            data,
            Inputs {
                bid: Some(bid),
                ..Inputs::default()
            },
        )
    }

    /// Award this X83 to the selected X84 or full X85 (GAEB 3.1 §4.3, 3.2–3.4 §3.3).
    ///
    /// # Errors
    /// Rejects inconsistent bids and decisions unrelated to the invitation.
    pub fn award_bid(
        &self,
        data: &IssueData<'_>,
        bid: &Self,
        award: &AwardData,
    ) -> Result<Derivation, Diagnostic> {
        let route = self.route("86")?;
        if let Some(issue) = self.check_selected(bid)?.into_iter().next() {
            return Err(issue);
        }
        self.contract_terms(bid)?.project(
            route,
            data,
            Inputs {
                selected: Some((bid, award)),
                ..Inputs::default()
            },
        )
    }

    /// Prepare an X94 quotation or X97 confirmation from an X93 or X96.
    ///
    /// # Errors
    /// Rejects unknown item IDs, conflicting terms and invalid headers or prices.
    pub fn prepare_order_reply(
        &self,
        data: &IssueData<'_>,
        reply: &OrderReply,
    ) -> Result<Derivation, Diagnostic> {
        let (target, _) = transition::supplier(self.identified()?.phase).ok_or_else(|| {
            self.at(
                0,
                "phase.transition",
                "expected an inquiry or order (GAEB 3.1 §7.1, 3.2–3.4 §9.1)".into(),
            )
        })?;
        self.transfer(
            target,
            data,
            Inputs {
                order: Some(reply),
                ..Inputs::default()
            },
        )
    }

    fn route(&self, phase: &str) -> Result<&'static Transition, Diagnostic> {
        let profile = self.identified()?;
        transition::find(profile.phase, phase).ok_or_else(|| {
            self.at(
                0,
                "phase.transition",
                format!(
                    "no supported transition from X{} to X{phase} (GAEB 3.1 §4.3, 3.2–3.4 §3.3)",
                    profile.phase
                ),
            )
        })
    }

    /// Order X94 items or request a delivery from an X96 call order.
    /// A delivery requires explicit quantities and retains the agreed prices.
    ///
    /// # Errors
    /// Rejects unavailable items, unknown IDs, invalid quantities and invalid headers.
    pub fn prepare_purchase(
        &self,
        data: &IssueData<'_>,
        purchase: &Purchase,
    ) -> Result<Derivation, Diagnostic> {
        self.transfer(
            "96",
            data,
            Inputs {
                purchase: Some(purchase),
                ..Inputs::default()
            },
        )
    }

    fn transfer(
        &self,
        phase: &str,
        data: &IssueData<'_>,
        input: Inputs<'_>,
    ) -> Result<Derivation, Diagnostic> {
        self.project(self.route(phase)?, data, input)
    }

    fn target(&self, root: Node<'_, '_>, phase: &str) -> Result<Edition, Diagnostic> {
        let profile = self.identified()?;
        let release = member(root, "GAEBInfo")
            .and_then(|h| member(h, "VersDate"))
            .and_then(scalar)
            .ok_or_else(|| self.at(0, "gaeb.missing", "missing GAEBInfo/VersDate".into()))?;
        // GAEB 3.1 Order and 3.2 X86ZE use different releases from their source LVs.
        let release = match (profile.version, profile.phase, phase, release.as_str()) {
            ("3.1", "83", "93", "2009-12") => "2007-06",
            ("3.2", "86", "86ZE", "2013-10") => "2014-03",
            (_, _, _, date) => date,
        };
        Edition::find(profile.version, phase, Some(release)).ok_or_else(|| {
            self.at(
                0,
                "phase.edition",
                format!(
                    "X{phase} is unavailable for {} ({release})",
                    profile.version
                ),
            )
        })
    }

    fn writer<'a>(
        &'a self,
        data: &'a IssueData<'a>,
        target: Edition,
        route: &'static Transition,
    ) -> Writer<'a> {
        Writer {
            source: self,
            target,
            route,
            bid: None,
            alternative: None,
            time_bid: None,
            stamp: time::Stamp::default(),
            order: None,
            skipped: std::collections::HashSet::new(),
            changes: contract::Changes::new(),
            resolved: std::collections::HashMap::new(),
            lists: std::collections::HashMap::new(),
            data,
            open: Vec::new(),
            xml: String::with_capacity(self.as_bytes().len()),
        }
    }

    fn project(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
        input: Inputs<'_>,
    ) -> Result<Derivation, Diagnostic> {
        let xml = parse(self)?;
        let root = xml.root_element();
        let target = self.target(root, route.target)?;
        let contract = input.selected;
        let offer = contract
            .map(|(doc, _)| doc)
            .or_else(|| input.framework.map(|(doc, _)| doc))
            .map(parse)
            .transpose()?;
        let empty_time_bid = crate::TimeBid::default();
        let details = input.billing.template(target)?;
        let mut writer = self.writer(data, target, route);
        let empty_bid = BidData::default();
        let empty_alternative = crate::AlternativeData::default();
        let empty_order = OrderReply::default();
        let empty_purchase = Purchase::default();
        writer.key_override(root)?;
        match route.strategy {
            Strategy::Calculation => return Err(calculation::missing_bill(self)),
            Strategy::Invoice => writer.invoice(
                root,
                input.billing,
                details.as_ref().map(roxmltree::Document::root_element),
            )?,
            Strategy::Takeoff => writer.takeoffs(root, input.method)?,
            Strategy::TimeAward => writer.framework(
                root,
                input
                    .framework
                    .zip(offer.as_ref())
                    .map(|((doc, data), xml)| (doc, data, xml.root_element())),
            )?,
            Strategy::CallOff => {
                writer.call_off(root, input.call_off.unwrap_or(&crate::CallOff::default()))?;
            }
            Strategy::Alternative => {
                writer.alternative(root, input.alternative.unwrap_or(&empty_alternative))?;
            }
            Strategy::TimeBid => {
                writer.time_offer(root, input.time_bid.unwrap_or(&empty_time_bid))?;
            }
            transition::Strategy::Bid => writer.prepare(input.bid.unwrap_or(&empty_bid))?,
            transition::Strategy::Supplier(exchange) => {
                writer.supply(root, exchange, input.order.unwrap_or(&empty_order))?;
            }
            Strategy::Inquiry => {
                writer.inquiry(root, input.inquiry.unwrap_or(&crate::Inquiry::default()))?;
            }
            Strategy::Purchase => writer.buy(root, input.purchase.unwrap_or(&empty_purchase))?,
            Strategy::Invitation { supplement: true } => writer.supplement(
                root,
                input
                    .supplement
                    .unwrap_or(&std::collections::BTreeSet::new()),
            )?,
            Strategy::Invitation { supplement: false }
            | Strategy::ContractBid
            | Strategy::Confirmation => {}
            Strategy::Estimate => {
                writer.estimate(
                    root,
                    input.estimate.unwrap_or(&crate::EstimateData::default()),
                )?;
            }
            Strategy::Contract => {
                if let Some(((selected, award), xml)) = contract.zip(offer.as_ref()) {
                    writer.award(root, selected, xml.root_element(), award)?;
                } else {
                    writer.open.push(self.at(
                        root.range().start,
                        "phase.bid",
                        "missing selected X84 or X85".into(),
                    ));
                }
            }
        }
        writer.write(root)?;
        writer.finish()
    }
}

impl Writer<'_> {
    fn finish(self) -> Result<Derivation, Diagnostic> {
        let document = Document::read(self.xml.as_bytes());
        document.identified()?;
        Ok(Derivation {
            document,
            open: self.open,
        })
    }
}

struct Writer<'a> {
    source: &'a Document,
    target: Edition,
    route: &'a Transition,
    data: &'a IssueData<'a>,
    bid: Option<bid::Response<'a>>,
    alternative: Option<&'a crate::AlternativeData>,
    time_bid: Option<&'a crate::TimeBid>,
    stamp: time::Stamp,
    order: Option<supplier::Preparation<'a>>,
    skipped: std::collections::HashSet<Node<'a, 'a>>,
    changes: contract::Changes<'a>,
    resolved: std::collections::HashMap<Node<'a, 'a>, Node<'a, 'a>>,
    lists: std::collections::HashMap<Node<'a, 'a>, Vec<Node<'a, 'a>>>,
    open: Vec<Diagnostic>,
    xml: String,
}

enum Step<'a> {
    Start(Node<'a, 'a>, Shape),
    End(&'a str),
    Field(&'static str, String),
    Totals(Node<'a, 'a>),
    Xml(String),
}

fn field(xml: &mut String, name: &str, text: &str) {
    let _ = write!(xml, "<{name}>{}</{name}>", escape(text));
}

impl<'a> Writer<'a> {
    fn field(&mut self, name: &str, text: &str) {
        field(&mut self.xml, name, text);
    }

    // GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2.
    fn header(&mut self, node: Node<'_, '_>) -> Result<(), Diagnostic> {
        let offset = node.range().start;
        self.field("Version", self.target.profile.version);
        self.field("VersDate", self.target.date);
        if self.data.date.is_empty() {
            self.open.push(
                self.source
                    .at(offset, "phase.date", "missing GAEBInfo/Date".into()),
            );
        } else if calendar(self.data.date) {
            self.field("Date", self.data.date);
        } else {
            return Err(self
                .source
                .at(offset, "phase.date", "invalid creation date".into()));
        }
        if let Some(value) = self.stamp.time.as_deref() {
            field(&mut self.xml, "Time", value);
        }
        if self.data.program.chars().count() > 60 {
            return Err(self.source.at(
                offset,
                "phase.program",
                "ProgSystem exceeds 60 characters".into(),
            ));
        }
        if !self.data.program.is_empty() {
            self.field("ProgSystem", self.data.program);
        }
        if let Some(value) = self.stamp.program.as_deref() {
            field(&mut self.xml, "ProgName", value);
        }
        Ok(())
    }

    fn key_override(&self, root: Node<'_, '_>) -> Result<(), Diagnostic> {
        if self.data.boq_id.is_none()
            || !matches!(
                self.route.strategy,
                Strategy::Estimate | Strategy::Contract | Strategy::Confirmation
            )
        {
            return Ok(());
        }
        let source_key = member(root, "Award")
            .and_then(|a| member(a, "AwardInfo"))
            .and_then(|a| member(a, "BoQID"))
            .and_then(scalar);
        if source_key.as_deref() != self.data.boq_id {
            return Err(self
                .source
                .at(0, "phase.key", "confirmation cannot replace BoQID".into()));
        }
        Ok(())
    }

    fn key(&mut self, award: Node<'_, '_>, shape: Shape) -> Result<(), Diagnostic> {
        let offset = award.range().start;
        let enabled = shape
            .child("AwardInfo")
            .and_then(|a| a.child("BoQID"))
            .is_some();
        let info = member(award, "AwardInfo");
        let original = info.and_then(|n| member(n, "BoQID")).and_then(scalar);
        if let Some(key) = self.data.boq_id {
            if !enabled
                || key.trim().is_empty()
                || (self.target.profile.version == "3.2" && key.chars().count() > 36)
            {
                return Err(self.source.at(
                    offset,
                    "phase.key",
                    "unsupported or invalid AwardInfo/BoQID".into(),
                ));
            }
            if original.as_deref().is_some_and(|id| id != key) {
                return Err(self.source.at(
                    offset,
                    "phase.key",
                    "conflicting AwardInfo/BoQID".into(),
                ));
            }
            if info.is_none() {
                self.xml.push_str("<AwardInfo>");
                self.field("BoQID", key);
                self.xml.push_str("</AwardInfo>");
            }
        } else if enabled && original.as_deref().is_none_or(|id| id.trim().is_empty()) {
            self.open.push(self.source.at(
                offset,
                "phase.key",
                "missing AwardInfo/BoQID (GAEB 3.2–3.4 §4.6.1)".into(),
            ));
        }
        Ok(())
    }

    fn open_tag(&mut self, node: Node<'_, '_>, mut shape: Shape) -> Shape {
        let name = node.tag_name().name();
        self.xml.push('<');
        self.xml.push_str(name);
        if node.parent_element().is_none() {
            let _ = write!(self.xml, r#" xmlns="{}""#, self.target.profile.namespace);
        }
        // X94 and X96 restrict tgDP differently. A text field refined to
        // tgDP can retain its value only through its declared base type.
        if let Some(local) = super::shapes::refinement(node)
            && let Some(actual) = shape.child(&format!("^{local}"))
            && !actual.incompatible(shape, || scalar(node))
        {
            let _ = write!(
                self.xml,
                r#" xmlns:xsi="{}" xsi:type="{}""#,
                super::shapes::XSI,
                escape(local)
            );
            shape = actual;
        }
        // GAEB 3.3 tgTextComplement and BVBS X81 mark unanswered bidder fields.
        if self.blank_bidder(node)
            && !node.has_attribute("Empty")
            && shape.child("@Empty").is_some()
        {
            self.xml.push_str(r#" Empty="Yes""#);
        }
        for attr in node.attributes() {
            if self.alternative.is_some()
                && attr.name() == "Empty"
                && self.changes.contains_key(&node)
            {
                continue;
            }
            let field = match attr.namespace() {
                None => attr.name().to_owned(),
                Some("http://www.w3.org/XML/1998/namespace") => format!("xml:{}", attr.name()),
                _ => continue,
            };
            if shape.child(&format!("@{field}")).is_some() {
                let _ = write!(self.xml, r#" {field}="{}""#, escape(attr.value()));
            }
        }
        self.xml.push('>');
        shape
    }

    fn overrides(&mut self, node: Node<'a, 'a>, shape: Shape, stack: &mut Vec<Step<'a>>) -> bool {
        if node.tag_name().name() == "COStatus"
            && matches!(
                self.route.strategy,
                Strategy::Invitation { supplement: true }
            )
        {
            self.xml.push_str(crate::award::supplement::FILED);
            return true;
        }
        if let Some(rows) = self.lists.remove(&node) {
            for child in rows.into_iter().rev() {
                if let Some(kind) = shape.child(child.tag_name().name()) {
                    stack.push(Step::Start(child, kind));
                }
            }
            return true;
        }
        !self.changes.is_empty() && self.merge(node, shape, stack)
    }

    fn contents(&mut self, node: Node<'a, 'a>, shape: Shape, stack: &mut Vec<Step<'a>>) {
        if self.overrides(node, shape, stack) {
            return;
        }
        let ns = node.tag_name().namespace();
        let name = node.tag_name().name();
        let free = matches!(self.route.strategy, Strategy::Invitation { .. })
            && name == "Item"
            && member(node, "QtyTBD").is_some();
        let mut retained = Vec::new();
        if self.bid.is_some() {
            match name {
                "BoQInfo" | "BoQCtgy" => {
                    stack.push(Step::Totals(node));
                    retained.push("Totals");
                }
                "Award" => retained.push("CTR"),
                _ => {}
            }
        }
        let surcharge = matches!(self.route.strategy, Strategy::Confirmation)
            && name == "MarkupItem"
            && member(node, "IT").is_none()
            && shape.required().any(|field| field == "IT");
        for child in node.children().rev() {
            if child.is_text() {
                stack.push(Step::Start(child, shape));
                continue;
            }
            if !child.is_element() || child.tag_name().namespace() != ns {
                self.takeoff_extension(child, stack);
                continue;
            }
            let tag = child.tag_name().name();
            if !self.route.strategy.retains(name, tag)
                || (free && tag == "Qty")
                || !self.tender_field(node, child)
            {
                continue;
            }
            let Some(kind) = shape.child(tag) else {
                continue;
            };
            retained.push(tag);
            if matches!(name, "Award" | "Order") && tag == "DP" {
                continue;
            }
            stack.push(Step::Start(child, kind));
            // X87 tgMarkupItem requires IT immediately before Description.
            if surcharge
                && tag == "Description"
                && let Some(total) = super::award::confirmation::surcharge(node)
            {
                stack.push(Step::Field("IT", total.to_plain_string()));
                retained.push("IT");
            }
        }
        self.required(node, shape, &retained);
    }

    fn required(&mut self, node: Node<'_, '_>, shape: Shape, retained: &[&str]) {
        let name = node.tag_name().name();
        for key in shape.required() {
            if matches!(self.route.strategy, Strategy::TimeAward) && key == "MastAgrDate"
                || matches!(self.route.strategy, Strategy::CallOff) && key == "CnstSite"
            {
                continue;
            }
            if self.time_bid.is_some()
                && matches!(key, "BidDate" | "UP" | "Markup" | "BidUpDownPct" | "CTR")
            {
                continue;
            }
            let present = match key.strip_prefix('@') {
                Some(attr) => node.has_attribute(attr),
                None => key.split('|').any(|tag| retained.contains(&tag)),
            };
            if !present {
                self.open.push(self.source.at(
                    node.range().start,
                    "phase.required",
                    format!("missing {name}/{key}"),
                ));
            }
        }
    }

    fn family_tag(&self, name: &str) -> Option<&'static str> {
        match (&self.route.strategy, name) {
            (Strategy::Takeoff, "Award" | "Invoice") => Some("QtyDeterm"),
            (Strategy::Invoice, "Award") => Some("Invoice"),
            _ => None,
        }
    }

    fn start(
        &mut self,
        node: Node<'a, 'a>,
        shape: Shape,
        stack: &mut Vec<Step<'a>>,
    ) -> Result<(), Diagnostic> {
        if node.is_text() {
            self.xml.push_str(&escape(node.text().unwrap_or_default()));
            return Ok(());
        }
        let name = node.tag_name().name();
        if self.skipped.contains(&node)
            || (matches!(self.route.strategy, Strategy::Bid) && self.bid_text(node))
        {
            return Ok(());
        }
        if let Some(tag) = self.family_tag(name) {
            let _ = write!(self.xml, "<{tag}>");
            if tag == "Invoice" {
                self.field("DP", self.route.target);
            }
            stack.push(Step::End(tag));
            self.contents(node, shape, stack);
            return Ok(());
        }
        if name == "OrderItem"
            && self
                .order
                .as_ref()
                .is_some_and(|order| order.omits(node.range().start))
        {
            return Ok(());
        }
        if self.time_bid.is_some() && time::omits(node) {
            return Ok(());
        }
        if name == "BoQ" && (self.bid.is_some() || self.time_bid.is_some()) {
            self.contractor(node);
            self.base_offer();
        }
        let shape = self.open_tag(node, shape);
        stack.push(Step::End(name));
        match name {
            "GAEBInfo" => self.header(node)?,
            "ComplBody" if node.parent_element().is_some_and(|p| self.blank_bidder(p)) => {}
            "Totals" if self.omits_section(node) => self.field("Total", "0.00"),
            "Order" if self.order.is_some() => {
                self.order_header(node, shape);
                self.contents(node, shape, stack);
            }
            "OrderInfo" | "OrderItem" if self.order.is_some() => {
                self.order_fields(node, shape, stack);
            }
            "Item" | "MarkupItem" if matches!(self.route.strategy, Strategy::Bid) => {
                self.bid_line(node)?;
            }
            "Award" => {
                self.field("DP", self.route.target);
                if matches!(
                    self.route.strategy,
                    Strategy::Invitation { .. } | Strategy::ContractBid
                ) {
                    self.key(node, shape)?;
                }
                self.contents(node, shape, stack);
            }
            "AwardInfo" => {
                if self.bid.is_none()
                    && let Some(key) = self.data.boq_id
                    && !matches!(self.route.strategy, Strategy::Contract)
                    && member(node, "BoQID").is_none()
                {
                    self.field("BoQID", key);
                }
                self.contents(node, shape, stack);
            }
            _ => self.contents(node, shape, stack),
        }
        Ok(())
    }

    fn write(&mut self, root: Node<'a, 'a>) -> Result<(), Diagnostic> {
        self.write_fragment(root, self.target.root)
    }

    fn write_fragment(&mut self, root: Node<'a, 'a>, shape: Shape) -> Result<(), Diagnostic> {
        let mut stack = vec![Step::Start(root, shape)];
        while let Some(step) = stack.pop() {
            match step {
                Step::Field(name, value) => self.field(name, &value),
                Step::Xml(xml) => self.xml.push_str(&xml),
                Step::Start(n, shape) => self.start(
                    self.resolved.get(&n).copied().unwrap_or(n),
                    shape,
                    &mut stack,
                )?,
                Step::Totals(node) => self.totals(node)?,
                Step::End(name) => {
                    let _ = write!(self.xml, "</{name}>");
                }
            }
        }
        Ok(())
    }
}
