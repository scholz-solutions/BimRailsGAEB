//! Derivation of a follow-up phase document from its source, with open inputs and losses.
//!
//! `crate::transition` decides which phase may follow which, and the submodules write each route's content.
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
    fields::child as member,
    parse, scalar,
    shapes::{Edition, Shape},
};
use crate::{
    AwardData, BidData, Diagnostic, Document, IssueData, Loss, OrderReply, Purchase,
    transition::{self, Strategy, Transition},
};
use quick_xml::escape::escape;
use roxmltree::{Node, NodeType};
use std::fmt::Write;

/// A document for another exchange phase and outstanding issuer input.
///
/// Most routes write a new UTF-8 document from the source's GAEB content, as
/// [`losses`](Self::losses) reports. Content that a route replaces or omits by
/// its exchange rules, such as prices in a tender, is not a loss.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Derivation {
    /// New document, independent of its source.
    pub document: Document,
    /// Source content the new document does not carry, in source order:
    /// comments, processing instructions, elements and attributes outside
    /// the GAEB namespace or unknown to the target schema, and the spelling
    /// of the XML declaration, byte order mark, UTF-16 encoding and CDATA
    /// sections. Entity and character references, quoting and whitespace
    /// inside tags are spelling that is never reported.
    pub losses: Vec<Loss>,
    /// Missing fields, with locations in the source.
    pub open: Vec<Diagnostic>,
}

/// Escape an attribute value so that a parser reads it back unchanged.
///
/// XML 1.0 §3.3.3 normalizes literal tabs and line breaks in attribute
/// values to spaces, so they are written as character references.
pub(super) fn attribute(value: &str) -> String {
    escape(value)
        .replace('\t', "&#9;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
}

fn calendar(value: &str) -> bool {
    crate::IssueDate::parse(value).is_some()
}

enum Input<'a> {
    None,
    Invoice(billing::Inputs<'a>),
    Bid(&'a BidData),
    Alternative(&'a crate::AlternativeData),
    TimeBid(&'a crate::TimeBid),
    Order(&'a OrderReply),
    Inquiry(&'a crate::Inquiry),
    Purchase(&'a Purchase),
    Supplement(&'a std::collections::BTreeSet<String>),
    Contract(&'a Document, &'a AwardData),
    Framework(&'a Document, &'a crate::TimeAward),
    CallOff(&'a crate::CallOff),
    Estimate(&'a crate::EstimateData),
    Takeoff(Option<&'a str>),
}

impl crate::Translated<'_, crate::Order> {
    /// Prepare an X94 quotation or X97 confirmation from an X93 or X96.
    ///
    /// # Errors
    /// Rejects unknown item IDs, conflicting terms and invalid headers or prices.
    pub fn prepare_order_reply(
        &self,
        data: &IssueData<'_>,
        reply: &OrderReply,
    ) -> Result<Derivation, crate::Error> {
        let (target, _) = transition::supplier(self.source.identified()?.phase.as_str())
            .ok_or_else(|| {
                Diagnostic::unlocated(
                    "phase.transition",
                    "expected an inquiry or order (GAEB 3.1 §7.1, 3.2–3.4 §9.1)",
                )
            })?;
        self.source
            .project(self.source.route(target)?, data, Input::Order(reply))
            .map_err(Into::into)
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
    ) -> Result<Derivation, crate::Error> {
        self.source
            .transfer(transition::PURCHASE, data, Input::Purchase(purchase))
    }
}

impl crate::Translated<'_, crate::Award> {
    /// Derive an X84 from this X83, retaining the invitation's award key.
    ///
    /// # Errors
    /// Rejects invalid item IDs, attempts to change fixed quantities and invalid headers.
    pub fn prepare_bid(
        &self,
        data: &IssueData<'_>,
        bid: &BidData,
    ) -> Result<Derivation, crate::Error> {
        self.source.transfer(transition::BID, data, Input::Bid(bid))
    }

    /// Award this X83 to the selected X84 or full X85 (GAEB 3.1 §4.3, 3.2–3.4 §3.3).
    ///
    /// # Errors
    /// Rejects inconsistent bids and decisions unrelated to the invitation.
    pub fn award_bid(
        &self,
        data: &IssueData<'_>,
        bid: &Document,
        award: &AwardData,
    ) -> Result<Derivation, crate::Error> {
        let route = self.source.authorize(transition::CONTRACT)?;
        if let Some(issue) = self.source.check_selected(bid)?.into_iter().next() {
            return Err(issue.into());
        }
        self.source
            .contract_terms(bid)?
            .project(route, data, Input::Contract(bid, award))
            .map_err(Into::into)
    }
}

impl Document {
    /// Derive a follow-up document and report outstanding inputs.
    ///
    /// # Errors
    /// Rejects unsupported routes, ambiguous editions and invalid issuer data.
    pub fn derive(
        &self,
        phase: crate::Phase,
        data: &IssueData<'_>,
    ) -> Result<Derivation, crate::Error> {
        let route = self.route(phase.as_str())?;
        let input = match route.strategy {
            Strategy::Bid => Input::Bid(&BidData::default()),
            Strategy::Alternative => Input::Alternative(&crate::AlternativeData::default()),
            Strategy::TimeBid => Input::TimeBid(&crate::TimeBid::default()),
            Strategy::Supplier(_) => Input::Order(&OrderReply::default()),
            Strategy::Purchase => Input::Purchase(&Purchase::default()),
            Strategy::Invoice => Input::Invoice(billing::Inputs::default()),
            Strategy::Inquiry => Input::Inquiry(&crate::Inquiry::default()),
            Strategy::CallOff => Input::CallOff(&crate::CallOff::default()),
            Strategy::Estimate => Input::Estimate(&crate::EstimateData::default()),
            Strategy::Takeoff => Input::Takeoff(None),
            Strategy::Invitation { supplement: true } => {
                Input::Supplement(&std::collections::BTreeSet::new())
            }
            Strategy::Calculation => return Err(calculation::missing_bill().into()),
            Strategy::TimeAward(_)
            | Strategy::Contract(_)
            | Strategy::Invitation { supplement: false }
            | Strategy::ContractBid
            | Strategy::Confirmation => Input::None,
        };
        self.project(route, data, input).map_err(Into::into)
    }

    fn route(&self, phase: &str) -> Result<&'static Transition, Diagnostic> {
        let profile = self.identified()?;
        transition::find(profile.phase.as_str(), phase).ok_or_else(|| {
            Diagnostic::unlocated(
                "phase.transition",
                transition::rejection(profile.phase.as_str(), phase),
            )
        })
    }

    fn authorize(&self, route: &'static Transition) -> Result<&'static Transition, Diagnostic> {
        let source = self.identified()?.phase.as_str();
        if !route.accepts(source) {
            return Err(Diagnostic::unlocated(
                "phase.transition",
                route.rejection(source),
            ));
        }
        Ok(route)
    }

    fn transfer(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
        input: Input<'_>,
    ) -> Result<Derivation, crate::Error> {
        self.project(self.authorize(route)?, data, input)
            .map_err(Into::into)
    }

    fn target(&self, root: Node<'_, '_>, phase: &str) -> Result<Edition, Diagnostic> {
        let profile = self.identified()?;
        let release = member(root, "GAEBInfo")
            .and_then(|h| member(h, "VersDate"))
            .and_then(scalar)
            .ok_or_else(|| Diagnostic::unlocated("gaeb.missing", "missing GAEBInfo/VersDate"))?;
        let release =
            profile
                .version
                .translator()
                .target_date(profile.phase.as_str(), phase, &release);
        profile
            .version
            .edition(phase, Some(release))
            .ok_or_else(|| {
                Diagnostic::unlocated(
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
            markup: std::collections::HashSet::new(),
            lost: Vec::new(),
            changes: contract::Changes::new(),
            resolved: std::collections::HashMap::new(),
            lists: std::collections::HashMap::new(),
            data,
            open: Vec::new(),
            losses: Vec::new(),
            xml: String::with_capacity(self.as_bytes().len()),
        }
    }

    fn project(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
        input: Input<'_>,
    ) -> Result<Derivation, Diagnostic> {
        let xml = parse(self)?;
        let root = xml.root_element();
        let target = self.target(root, route.target)?;
        let details;
        let offer;
        let mut writer = self.writer(data, target, route);
        writer.key_override(root)?;
        match (&route.strategy, input) {
            (Strategy::Invoice, Input::Invoice(billing)) => {
                details = billing.template(target)?;
                writer.invoice(
                    root,
                    billing,
                    details.as_ref().map(roxmltree::Document::root_element),
                )?;
            }
            (Strategy::TimeAward(selection), Input::Framework(doc, agreement)) => {
                offer = parse(doc)?;
                writer.framework(
                    root,
                    selection.missing,
                    Some((doc, agreement, offer.root_element())),
                )?;
            }
            (Strategy::TimeAward(selection), Input::None) => {
                writer.framework(root, selection.missing, None)?;
            }
            (Strategy::Contract(_), Input::Contract(doc, award)) => {
                offer = parse(doc)?;
                writer.award(root, doc, offer.root_element(), award)?;
            }
            (Strategy::Contract(selection), Input::None) => {
                writer.open.push(self.at(
                    root.range().start,
                    "phase.bid",
                    selection.missing.into(),
                ));
            }
            (Strategy::Supplier(exchange), Input::Order(order)) => {
                writer.supply(root, *exchange, order)?;
            }
            (Strategy::CallOff, Input::CallOff(order)) => writer.call_off(root, order)?,
            (Strategy::Alternative, Input::Alternative(data)) => writer.alternative(root, data)?,
            (Strategy::TimeBid, Input::TimeBid(data)) => writer.time_offer(root, data)?,
            (Strategy::Bid, Input::Bid(data)) => writer.prepare(data)?,
            (Strategy::Inquiry, Input::Inquiry(data)) => writer.inquiry(root, data)?,
            (Strategy::Purchase, Input::Purchase(data)) => writer.buy(root, data)?,
            (Strategy::Invitation { supplement: true }, Input::Supplement(items)) => {
                writer.supplement(root, items)?;
            }
            (Strategy::Estimate, Input::Estimate(data)) => writer.estimate(root, data)?,
            (Strategy::Takeoff, Input::Takeoff(method)) => writer.takeoffs(root, method)?,
            (
                Strategy::Invitation { supplement: false }
                | Strategy::ContractBid
                | Strategy::Confirmation,
                Input::None,
            ) => {}
            _ => {
                return Err(Diagnostic::unlocated(
                    "phase.input",
                    "inputs do not match transition",
                ));
            }
        }
        writer.write(root)?;
        writer.unvisited(root);
        writer.outside(root);
        writer.finish()
    }
}

impl Writer<'_> {
    fn finish(mut self) -> Result<Derivation, Diagnostic> {
        let document = Document::read(self.xml.as_bytes());
        document.identified()?;
        self.losses.sort_by_key(|loss| loss.offset);
        Ok(Derivation {
            document,
            losses: self.losses,
            open: self.open,
        })
    }

    fn lose(&mut self, node: Node<'_, '_>, path: String, reason: impl Into<String>) {
        self.lost.push(node.range());
        self.losses
            .push(self.source.loss(path, reason.into(), node.range()));
    }

    fn unrepresentable(&self) -> String {
        let profile = self.target.profile;
        format!(
            "not representable in GAEB {} ({}) X{}",
            profile.version, self.target.date, profile.phase
        )
    }

    // A dropped node outside the GAEB element tree: markup the writer has no
    // target for. Its whole subtree is one loss.
    fn foreign(&mut self, node: Node<'_, '_>) {
        if !self.markup.insert(node.range().start) {
            return;
        }
        // The path of a comment or instruction is that of its parent element.
        let mut path = super::conversion::path(node);
        if path.is_empty() {
            path.push('/');
        }
        let reason = match node.node_type() {
            NodeType::Comment => "comment is not written",
            NodeType::PI => "processing instruction is not written",
            NodeType::Element => "element outside the GAEB namespace is not written",
            NodeType::Root | NodeType::Text => return,
        };
        self.lose(node, path, reason);
    }

    // Comments, processing instructions and elements outside the GAEB
    // namespace are not subject to the exchange rules, so wherever a route
    // replaces or omits their surroundings they are reported here.
    fn unvisited(&mut self, root: Node<'_, '_>) {
        let ns = root.tag_name().namespace();
        for node in root.descendants() {
            let foreign = match node.node_type() {
                NodeType::Comment | NodeType::PI => true,
                NodeType::Element => node.tag_name().namespace() != ns,
                NodeType::Root | NodeType::Text => false,
            };
            let inside = node
                .ancestors()
                .skip(1)
                .any(|n| n.is_element() && n.tag_name().namespace() != ns);
            let range = node.range();
            let reported = self
                .lost
                .iter()
                .any(|lost| lost.start <= range.start && range.end <= lost.end);
            if foreign && !inside && !reported {
                self.foreign(node);
            }
        }
    }

    // The writer starts at the root element and emits UTF-8 without a BOM or
    // XML declaration; XML 1.0 §2.8 and §4.3.3 make both optional for UTF-8.
    fn outside(&mut self, root: Node<'_, '_>) {
        let source = self.source;
        if let Some(encoded) = &source.encoded {
            let bom = encoded.raw.get(..2).unwrap_or_default().to_vec();
            self.losses.push(Loss {
                path: "/".into(),
                reason: "UTF-16 input is written as UTF-8 without a byte order mark".into(),
                offset: 0,
                original: bom,
            });
        }
        let text = source.xml_bytes();
        let start = if text.starts_with(b"\xef\xbb\xbf") {
            self.losses.push(source.loss(
                "/".into(),
                "byte order mark is not written".into(),
                0..3,
            ));
            3
        } else {
            0
        };
        if let Some(rest) = text.get(start..)
            && let Some([b' ' | b'\t' | b'\n' | b'\r', ..]) = rest.strip_prefix(b"<?xml")
            && let Some(end) = rest.windows(2).position(|pair| pair == b"?>")
        {
            let range = start..start.saturating_add(end).saturating_add(2);
            self.losses.push(source.loss(
                "/".into(),
                "XML declaration is not written".into(),
                range,
            ));
        }
        let outer = root.parent().into_iter().flat_map(|doc| doc.children());
        for node in outer.filter(|n| !n.is_element()) {
            self.foreign(node);
        }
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
    // Source offsets of comments, instructions and foreign elements that
    // were written or reported.
    markup: std::collections::HashSet<usize>,
    // Source ranges reported as a whole.
    lost: Vec<std::ops::Range<usize>>,
    changes: contract::Changes<'a>,
    resolved: std::collections::HashMap<Node<'a, 'a>, Node<'a, 'a>>,
    lists: std::collections::HashMap<Node<'a, 'a>, Vec<Node<'a, 'a>>>,
    open: Vec<Diagnostic>,
    losses: Vec<Loss>,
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
        self.field("Version", self.target.profile.version.as_str());
        self.field("VersDate", self.target.date);
        if let Some(date) = self.data.date {
            self.field("Date", date.as_str());
        } else {
            self.open.push(
                self.source
                    .at(offset, "phase.date", "missing GAEBInfo/Date".into()),
            );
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
        if self.data.boq_id.is_none() || self.route.transfer.key != transition::Key::Preserve {
            return Ok(());
        }
        let source_key = member(root, "Award")
            .and_then(|a| member(a, "AwardInfo"))
            .and_then(|a| member(a, "BoQID"))
            .and_then(scalar);
        if source_key.as_deref() != self.data.boq_id {
            return Err(Diagnostic::unlocated(
                "phase.key",
                "confirmation cannot replace BoQID",
            ));
        }
        Ok(())
    }

    fn key(&mut self, award: Node<'_, '_>, shape: Shape) -> Result<(), Diagnostic> {
        let offset = award.range().start;
        let key_type = shape.at("AwardInfo/BoQID");
        let info = member(award, "AwardInfo");
        let original = info.and_then(|n| member(n, "BoQID")).and_then(scalar);
        if let Some(key) = self.data.boq_id {
            if key_type.is_none()
                || key.trim().is_empty()
                || key_type
                    .and_then(Shape::max_length)
                    .is_some_and(|max| key.chars().count() > max)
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
        } else if key_type.is_some() && original.as_deref().is_none_or(|id| id.trim().is_empty()) {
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
        let refinement = super::shapes::refinement(node);
        let mut refined = false;
        if let Some(local) = refinement
            && let Some(actual) = shape.child(&format!("^{local}"))
            && !actual.incompatible(shape, || scalar(node))
        {
            refined = true;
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
            if attr.name() == "Empty" && self.filled_bidder(node) {
                continue;
            }
            let field = match attr.namespace() {
                None => attr.name().to_owned(),
                Some("http://www.w3.org/XML/1998/namespace") => format!("xml:{}", attr.name()),
                Some(super::shapes::XSI) if attr.name() == "type" && refined => continue,
                Some(_) => {
                    self.lose_attribute(
                        node,
                        &attr,
                        attr.name(),
                        "attribute outside the GAEB namespace is not written".into(),
                    );
                    continue;
                }
            };
            if shape.child(&format!("@{field}")).is_some() {
                let _ = write!(self.xml, r#" {field}="{}""#, attribute(attr.value()));
            } else {
                let reason = self.unrepresentable();
                self.lose_attribute(node, &attr, &field, reason);
            }
        }
        self.xml.push('>');
        shape
    }

    fn lose_attribute(
        &mut self,
        node: Node<'_, '_>,
        attr: &roxmltree::Attribute<'_, '_>,
        name: &str,
        reason: String,
    ) {
        let path = format!("{}/@{name}", super::conversion::path(node));
        self.losses
            .push(self.source.loss(path, reason, attr.range()));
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
        let surcharge = self.route.transfer.complete_surcharge
            && name == "MarkupItem"
            && member(node, "IT").is_none()
            && shape.required().any(|field| field == "IT");
        for child in node.children().rev() {
            if child.is_text() {
                stack.push(Step::Start(child, shape));
                continue;
            }
            if !child.is_element() || child.tag_name().namespace() != ns {
                if !self.takeoff_extension(child, stack) {
                    self.foreign(child);
                }
                continue;
            }
            let tag = child.tag_name().name();
            if !self.retains(node, child) {
                continue;
            }
            let Some(kind) = shape.child(tag) else {
                let reason = self.unrepresentable();
                self.lose(child, super::conversion::path(child), reason);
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
        for key in shape.missing(node, retained) {
            if !self.route.transfer.supplied.contains(&key) {
                self.open.push(self.source.at(
                    node.range().start,
                    "phase.required",
                    format!("missing {name}/{key}"),
                ));
            }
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
            if super::raw(node).contains("<![CDATA[") {
                self.lose(
                    node,
                    super::conversion::path(node),
                    "CDATA section is written as escaped character data",
                );
            }
            return Ok(());
        }
        let name = node.tag_name().name();
        if self.skipped.contains(&node)
            || (matches!(self.route.strategy, Strategy::Bid) && self.bid_text(node))
        {
            return Ok(());
        }
        if let Some(tag) = self.route.transfer.family(name) {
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
                if self.route.transfer.key == transition::Key::Require {
                    self.key(node, shape)?;
                }
                self.contents(node, shape, stack);
            }
            "AwardInfo" => {
                if self.bid.is_none()
                    && let Some(key) = self.data.boq_id
                    && self.route.transfer.key != transition::Key::Preserve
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
