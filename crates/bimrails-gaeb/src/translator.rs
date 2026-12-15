use self::version::Translator;
use crate::location::Coordinates;
use crate::{
    Decimal, Diagnostic, Profile,
    profiles::{PROFILES, decimal_name},
    rules::{
        ObservedItem, RuleContext,
        digits::{self, Width},
    },
};
use roxmltree::{Document as Xml, Node};
use std::sync::{Arc, OnceLock};

/// A decimal occurrence in a translated document, in source order.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Field {
    /// GAEB element name.
    pub name: &'static str,
    /// Byte offset of the opening tag.
    pub offset: usize,
    /// Exact value and lexical form.
    pub number: Decimal,
}

/// Retain the immutable projection for the lifetime of the input. A partial
/// document can still expose item observations when a bill is ambiguous.
#[derive(Debug, Default)]
struct Projection {
    edition: Option<shapes::Edition>,
    family: Option<family::Family>,
    other: Vec<ObservedItem>,
    coordinates: OnceLock<Coordinates>,
    widths: Vec<(usize, Width)>,
    costs: Vec<(usize, crate::rules::costs::Observation)>,
    invoice: Vec<(usize, crate::rules::invoice::Observation)>,
    order: Vec<(usize, crate::rules::order::Observation)>,
    structure: Vec<(usize, crate::rules::structure::Observation)>,
    sustainability: Vec<(usize, crate::rules::sustainability::Observation)>,
    takeoffs: Vec<(usize, crate::rules::takeoff::Observation)>,
    texts: Vec<(usize, crate::rules::text::Observation)>,
    masks: Vec<crate::rules::numbering::Mask>,
}

impl Projection {
    fn read(root: Node<'_, '_>, profile: Profile, edition: Option<shapes::Edition>) -> Self {
        let family = family::Family::project(root, profile);
        let other = if family.as_ref().and_then(family::Family::bill).is_some() {
            Vec::new()
        } else {
            positions(root, profile.namespace)
                .map(|node| observe(node, profile.namespace))
                .collect()
        };
        Self {
            family,
            edition,
            other,
            coordinates: OnceLock::new(),
            widths: vec![],
            costs: costs::observe(root, profile),
            invoice: invoice::observe(root, profile),
            order: order::observe(root, profile),
            structure: structure::observe(root, profile),
            sustainability: sustainability::observe(root, profile),
            takeoffs: measurements::observe(root, profile),
            texts: text::observe(root, profile),
            masks: numbering::masks(root, profile),
        }
    }

    fn items(&self) -> impl Iterator<Item = &ObservedItem> {
        self.positions().filter(|item| !item.is_markup)
    }

    fn positions(&self) -> impl Iterator<Item = &ObservedItem> {
        self.other.iter().chain(
            self.family
                .as_ref()
                .and_then(family::Family::bill)
                .into_iter()
                .flat_map(|b| b.positions.iter())
                .map(|p| &p.item),
        )
    }
}

/// Lossless translation result. Even malformed input can be recovered with
/// [`Document::as_bytes`]. Identity checks are separate from XSD validation.
#[derive(Clone, Debug)]
pub struct Document {
    bytes: Arc<[u8]>,
    encoded: Option<utf16::Utf16>,
    view: Option<Arc<[u8]>>,
    profile: Option<Profile>,
    diagnostics: Vec<Diagnostic>,
    decimals: Vec<Field>,
    content: Arc<Projection>,
    pub(crate) well_formed: bool,
}

impl Document {
    /// Read UTF-8 or BOM-marked UTF-16 XML in memory. DTDs are disabled, including internal subsets.
    /// No URI in an instance is ever dereferenced.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Self {
        if let Some((encoded, text)) = utf16::Utf16::decode(bytes) {
            let mut doc = Self::read_inner(text.as_bytes(), Some(encoded.order));
            for field in &mut doc.decimals {
                field.offset = encoded.offset(&doc.bytes, field.offset);
            }
            doc.encoded = Some(encoded);
            return doc;
        }
        Self::read_inner(bytes, None)
    }

    fn read_inner(bytes: &[u8], order: Option<utf16::Order>) -> Self {
        let view = declaration::view(bytes, order);
        if bytes.len() > 512 * 1024
            && view.is_none()
            && let Some(doc) = parallel::read(bytes, order)
        {
            return doc;
        }
        let mut doc = Self {
            bytes: bytes.into(),
            encoded: None,
            view,
            profile: None,
            diagnostics: vec![],
            decimals: vec![],
            content: Arc::default(),
            well_formed: false,
        };
        match parse_bytes(doc.view.as_deref().unwrap_or(bytes), order) {
            Err(error) => doc.diagnostics.push(error),
            Ok(xml) => {
                doc.well_formed = true;
                let root = xml.root_element();
                match detect(root) {
                    Ok((reader, profile)) => {
                        doc.profile = Some(profile);
                        (doc.decimals, doc.content) = translate(root, reader, profile);
                    }
                    Err(errors) => doc.diagnostics = errors,
                }
            }
        }
        doc
    }

    /// Return the original bytes including BOM, comments and unknown markup.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.serialized()
    }

    fn serialized(&self) -> &Arc<[u8]> {
        self.encoded
            .as_ref()
            .map_or(&self.bytes, |source| &source.raw)
    }

    pub(super) fn xml_bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn original_offset(&self, offset: usize) -> usize {
        self.encoded
            .as_ref()
            .map_or(offset, |source| source.offset(&self.bytes, offset))
    }

    /// Return the serialized XML in an owned immutable buffer. Cloning the
    /// handle shares the bytes and leaves them valid after the document drops.
    #[must_use]
    pub fn to_bytes(&self) -> Arc<[u8]> {
        Arc::clone(self.serialized())
    }

    pub(super) fn position(&self, offset: usize) -> (usize, usize) {
        self.content
            .coordinates
            .get_or_init(|| Coordinates::new(&self.bytes))
            .position(&self.bytes, offset)
    }

    fn at(&self, offset: usize, code: &'static str, message: String) -> Diagnostic {
        let (line, column) = self.position(offset);
        Diagnostic {
            code,
            message,
            line,
            column,
        }
    }

    fn identified(&self) -> Result<Profile, Diagnostic> {
        self.profile.ok_or_else(|| {
            self.diagnostics
                .first()
                .cloned()
                .unwrap_or_else(|| self.at(0, "gaeb.identity", "no unambiguous phase".into()))
        })
    }

    /// Identity, only when all header and phase values agree.
    #[must_use]
    pub fn profile(&self) -> Option<Profile> {
        self.profile
    }

    /// Parsing and identity errors. Use [`crate::Schema::validate`] for XSD errors.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Numeric content of GAEB elements with decimal declarations in the XSD
    /// catalog. This lexical projection does not establish schema validity.
    #[must_use]
    pub fn decimals(&self) -> &[Field] {
        &self.decimals
    }
}

fn source(bytes: &[u8], order: Option<utf16::Order>) -> Result<&str, Diagnostic> {
    let source = std::str::from_utf8(bytes).map_err(|e| {
        let (line, column) = crate::location::prefix(&bytes[..e.valid_up_to()]);
        Diagnostic {
            code: "xml.encoding",
            message: e.to_string(),
            line,
            column,
        }
    })?;
    declaration::check(source, order)?;
    Ok(source)
}

pub(super) fn parse(doc: &Document) -> Result<Xml<'_>, Diagnostic> {
    parse_bytes(
        doc.view.as_deref().unwrap_or(&doc.bytes),
        doc.encoded.as_ref().map(|s| s.order),
    )
}

fn parse_bytes(bytes: &[u8], order: Option<utf16::Order>) -> Result<Xml<'_>, Diagnostic> {
    let source = source(bytes, order)?;
    Xml::parse(source).map_err(|e| {
        let (line, column) = syntax_position(source, e.pos());
        Diagnostic {
            code: "xml.syntax",
            message: e.to_string(),
            line,
            column,
        }
    })
}

// roxmltree 0.21 counts only LF. Recover the offset before normalizing bare CR.
fn syntax_position(source: &str, pos: roxmltree::TextPos) -> (usize, usize) {
    let (row, col) = (pos.row as usize, pos.col as usize);
    if !source.contains('\r') || row == 0 || col == 0 {
        return (row, col);
    }
    let start = if row == 1 {
        0
    } else {
        source
            .match_indices('\n')
            .nth(row - 2)
            .map_or(source.len(), |(i, _)| i + 1)
    };
    let offset = source[start..]
        .char_indices()
        .nth(col - 1)
        .map_or(source.len(), |(i, _)| start + i);
    crate::location::prefix(&source.as_bytes()[..offset])
}

fn error(node: Node<'_, '_>, code: &'static str, message: &str) -> Diagnostic {
    let (line, column) =
        crate::location::prefix(&node.document().input_text().as_bytes()[..node.range().start]);
    Diagnostic {
        code,
        message: message.into(),
        line,
        column,
    }
}

fn single(parent: Node<'_, '_>, name: &str, errors: &mut Vec<Diagnostic>) -> Option<String> {
    let mut nodes = parent
        .children()
        .filter(|n| n.has_tag_name((parent.tag_name().namespace().unwrap_or_default(), name)));
    let Some(node) = nodes.next() else {
        errors.push(error(parent, "gaeb.missing", &format!("missing {name}")));
        return None;
    };
    for extra in nodes {
        errors.push(error(extra, "gaeb.duplicate", &format!("duplicate {name}")));
    }
    scalar(node)
}

fn scalar(node: Node<'_, '_>) -> Option<String> {
    if node.children().any(|child| child.is_element()) {
        return None;
    }
    Some(
        node.children()
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .collect(),
    )
}

fn check_release(
    reader: &Translator,
    header: Node<'_, '_>,
    profile: Profile,
    errors: &mut Vec<Diagnostic>,
) {
    let mut dates = header
        .children()
        .filter(|n| n.has_tag_name((profile.namespace, "VersDate")));
    let Some(date) = dates.next() else { return };
    for extra in dates {
        errors.push(error(extra, "gaeb.duplicate", "duplicate VersDate"));
    }
    if let Some(value) = scalar(date)
        && let Some(month) = shapes::year_month(&value)
        && !reader.supports(profile, month)
    {
        errors.push(error(
            date,
            "gaeb.edition",
            "GAEBInfo/VersDate disagrees with version or phase",
        ));
    }
}

// GAEB tgOrder/DP uses xs:token. Other DP declarations derive from
// xs:normalizedString (XSD 1.0 Part 2 §§3.3.1–2).
fn phase_value(family: Node<'_, '_>, errors: &mut Vec<Diagnostic>) -> Option<String> {
    let dp = single(family, "DP", errors)?;
    Some(if family.tag_name().name() == "Order" {
        dp.trim_matches([' ', '\t', '\n', '\r']).to_owned()
    } else {
        dp
    })
}

// GAEB entry schemas: tgGAEB, tgGAEBQD and tgGAEB_Cost. Restrict lookup
// to the actual header and family. Embedded markup cannot spoof a DP.
fn detect(root: Node<'_, '_>) -> Result<(&'static Translator, Profile), Vec<Diagnostic>> {
    let ns = root.tag_name().namespace();
    let candidates: Vec<_> = PROFILES
        .iter()
        .filter(|p| Some(p.namespace) == ns)
        .collect();
    if root.tag_name().name() != "GAEB" || candidates.is_empty() {
        return Err(vec![error(
            root,
            "gaeb.namespace",
            "unknown GAEB root or namespace",
        )]);
    }
    let reader = Translator::find(candidates[0].version)
        .ok_or_else(|| vec![error(root, "gaeb.unsupported", "unknown version")])?;
    let mut errors = Vec::new();
    let mut headers = root
        .children()
        .filter(|n| n.has_tag_name((ns.unwrap_or_default(), "GAEBInfo")));
    let first = headers.next();
    if let Some(header) = first {
        if single(header, "Version", &mut errors).as_deref() != Some(candidates[0].version) {
            errors.push(error(
                header,
                "gaeb.version",
                "GAEBInfo/Version disagrees with namespace",
            ));
        }
        for extra in headers {
            errors.push(error(extra, "gaeb.duplicate", "duplicate GAEBInfo"));
        }
    } else {
        errors.push(error(root, "gaeb.missing", "missing GAEBInfo"));
    }
    // GAEB_DA_XML_89_3.2_2013-10.xsd, tgGAEB/Invoice has minOccurs="0".
    let mut selected = match candidates.as_slice() {
        [p] if (p.version, p.phase) == ("3.2", "89") => Some(**p),
        _ => None,
    };
    for family in root.children().filter(|n| {
        n.is_element()
            && n.tag_name().namespace() == ns
            && PROFILES.iter().any(|p| p.family == n.tag_name().name())
    }) {
        let dp = phase_value(family, &mut errors);
        let matched = candidates
            .iter()
            .copied()
            .find(|p| p.family == family.tag_name().name() && Some(p.phase) == dp.as_deref());
        match matched {
            Some(p) if selected.is_none() || selected == Some(*p) => selected = Some(*p),
            _ => errors.push(error(
                family,
                "gaeb.phase",
                "inconsistent DP, family or namespace",
            )),
        }
    }
    if selected.is_none() && errors.is_empty() {
        errors.push(error(root, "gaeb.missing", "missing GAEB document family"));
    }
    if let (Some(header), Some(profile)) = (first, selected) {
        check_release(reader, header, profile, &mut errors);
    }
    selected
        .filter(|_| errors.is_empty())
        .map(|p| (reader, p))
        .ok_or(errors)
}

fn translate(
    root: Node<'_, '_>,
    reader: &Translator,
    profile: Profile,
) -> (Vec<Field>, Arc<Projection>) {
    let decimals = || {
        let mut widths = Vec::new();
        let fields = fields(root, profile, &mut widths);
        (fields, widths)
    };
    let content = || reader.read(root, profile);
    let ((fields, widths), mut model) = if root.range().len() < 256 * 1024 {
        (decimals(), content())
    } else {
        std::thread::scope(|scope| {
            let worker = std::thread::Builder::new().spawn_scoped(scope, decimals);
            let model = content();
            let numbers = match worker {
                Ok(thread) => thread.join().unwrap_or_else(|_| decimals()),
                Err(_) => decimals(),
            };
            (numbers, model)
        })
    };
    model.widths = widths;
    (fields, Arc::new(model))
}

// GAEB_DA_XML_Order.xsd 3.1, tgPriceModification: Multiplicator has xs:anyType.
fn decimal_factor(node: Node<'_, '_>, namespace: &str) -> bool {
    let Some(qname) = node.attribute(("http://www.w3.org/2001/XMLSchema-instance", "type")) else {
        return false;
    };
    let (prefix, name) = qname
        .trim()
        .split_once(':')
        .map_or((None, qname.trim()), |(prefix, name)| (Some(prefix), name));
    match node.lookup_namespace_uri(prefix) {
        Some("http://www.w3.org/2001/XMLSchema") => name == "decimal",
        Some(uri) if uri == namespace => matches!(
            name,
            "tgDecimal"
                | "tgDecimal_5_2"
                | "tgDecimal_6_4"
                | "tgDecimal_11_3"
                | "tgDecimal_13_2"
                | "tgDecimal_13_3"
                | "tgDecimal_10_2"
                | "tgDecimal_13_0"
        ),
        _ => false,
    }
}

fn width(parent: &str, name: &str, value: &Decimal) -> Option<Width> {
    let digits = || digits::integer_digits(value);
    match (parent, name) {
        ("Item" | "HourItem", "Qty" | "BillQty" | "PredQty")
        | ("QtySplit" | "SubDescr", "Qty")
        | ("RefItem", "SubQty") => Some(Width::Quantity(digits())),
        ("Item" | "SubDescr" | "HourItem", "UP" | "UP110") => Some(Width::UnitPrice(digits())),
        ("Item" | "SubDescr", part) if COMPONENTS.contains(&part) => {
            Some(Width::UnitPrice(digits()))
        }
        ("Item" | "MarkupItem" | "HourItem", "IT") | ("MaterialItem", "PredIT") => {
            Some(Width::Total(digits()))
        }
        _ => None,
    }
}

fn fields(root: Node<'_, '_>, profile: Profile, widths: &mut Vec<(usize, Width)>) -> Vec<Field> {
    root.descendants()
        .filter(move |n| n.is_element() && n.tag_name().namespace() == Some(profile.namespace))
        .filter_map(move |node| {
            let name = decimal_name(node.tag_name().name())?;
            if name == "Multiplicator"
                && profile.version == "3.1"
                && !decimal_factor(node, profile.namespace)
            {
                return None;
            }
            // GAEB Lib: tgDimension/Length vs tgBoQBkdn and tgECBkdn;
            // tgCostApproach/Value vs the string in tgUserValue.
            let parent = node.parent_element()?;
            let context = match name {
                "Length" => "Dimension",
                "Value" => "CostApproach",
                _ => "",
            };
            if !context.is_empty() && !parent.has_tag_name((profile.namespace, context)) {
                return None;
            }
            let number = Decimal::parse(&scalar(node)?)?;
            let offset = node.range().start;
            if parent.tag_name().namespace() == Some(profile.namespace)
                && let Some(width) = width(parent.tag_name().name(), name, &number)
            {
                widths.push((offset, width));
            }
            Some(Field {
                name,
                offset,
                number,
            })
        })
        .collect()
}

impl Document {
    /// Compute unit-price totals for ordinary Item elements in source order.
    /// This does not sum categories or include `MarkupItem` elements.
    ///
    /// # Errors
    /// Returns an error if the identity is ambiguous or an item lacks its ID.
    pub fn item_amounts(&self) -> Result<Vec<crate::ItemAmount>, Diagnostic> {
        self.identified()?;
        self.content
            .items()
            .map(|item| {
                let id = item.id.as_ref().ok_or_else(|| {
                    self.at(item.offset, "gaeb.missing", "missing Item ID".into())
                })?;
                Ok(crate::ItemAmount {
                    id: id.clone(),
                    total: crate::pricing::item_total(&item.facts),
                })
            })
            .collect()
    }

    fn check_numbering(
        &self,
        profile: RuleContext,
        mut report: impl FnMut(usize, &'static str, String),
    ) {
        let masks = &self.content.masks;
        crate::rules::check(
            profile,
            crate::rules::numbering::MASK_RULES,
            masks.iter().map(|m| (m.offset, m)),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::numbering::DEPTH_RULES,
            masks.iter().flat_map(|m| located(&m.depths)),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::numbering::CATEGORY_RULES,
            masks
                .iter()
                .flat_map(|m| &m.categories)
                .map(|c| (c.offset, c)),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::numbering::POSITION_RULES,
            masks
                .iter()
                .flat_map(|m| &m.positions)
                .map(|p| (p.offset, p)),
            report,
        );
    }

    fn check_items(
        &self,
        profile: RuleContext,
        mut report: impl FnMut(usize, &'static str, String),
    ) {
        crate::rules::check(
            profile,
            crate::rules::ITEM_RULES,
            self.content.items().map(|i| (i.offset, &i.facts)),
            &mut report,
        );
        crate::rules::check(
            profile,
            &[crate::rules::PRICE_COMPONENTS],
            self.content.items().flat_map(|i| located(&i.sub_prices)),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::contents::RULES,
            self.content
                .items()
                .filter(|i| i.facts.full_required(profile))
                .map(|i| (i.offset, &i.facts.content)),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::contents::CHANGE_RULES,
            self.content
                .positions()
                .map(|i| (i.offset, &i.facts.content)),
            report,
        );
    }

    /// Apply registered business rules to the original document.
    ///
    /// # Errors
    /// Invalid or conflicting identities prevent selection of a rule set.
    pub fn check_rules(&self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let profile = self.identified()?.rules();
        let mut errors = vec![];
        let mut report = |offset, code, message| errors.push(self.at(offset, code, message));
        self.check_items(profile, &mut report);
        self.check_numbering(profile, &mut report);
        crate::rules::check(
            profile,
            crate::rules::costs::RULES,
            located(&self.content.costs),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::invoice::RULES,
            located(&self.content.invoice),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::order::RULES,
            located(&self.content.order),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::structure::RULES,
            located(&self.content.structure),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::text::RULES,
            located(&self.content.texts),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::takeoff::RULES,
            located(&self.content.takeoffs),
            &mut report,
        );
        crate::rules::check(
            profile,
            crate::rules::sustainability::RULES,
            located(&self.content.sustainability),
            &mut report,
        );
        crate::rules::check(
            profile,
            digits::RULES,
            located(&self.content.widths),
            report,
        );
        Ok(errors)
    }
}

fn located<T>(entries: &[(usize, T)]) -> impl Iterator<Item = (usize, &T)> {
    entries.iter().map(|(offset, value)| (*offset, value))
}

fn items<'a>(root: Node<'a, 'a>, ns: &'static str) -> impl Iterator<Item = Node<'a, 'a>> {
    positions(root, ns).filter(move |n| n.has_tag_name((ns, "Item")))
}

fn positions<'a>(root: Node<'a, 'a>, ns: &'static str) -> impl Iterator<Item = Node<'a, 'a>> {
    root.descendants().filter(move |n| {
        (n.has_tag_name((ns, "Item")) || n.has_tag_name((ns, "MarkupItem")))
            && n.parent_element()
                .is_some_and(|p| p.has_tag_name((ns, "Itemlist")))
    })
}

fn observe(node: Node<'_, '_>, ns: &str) -> ObservedItem {
    let facts = item_facts(node, ns);
    let mut sub_prices = vec![];
    if facts.content.lead.parts {
        for part in node.children().filter(|n| n.has_tag_name((ns, "SubDescr"))) {
            let price = item_facts(part, ns);
            if !price.components.is_empty() {
                sub_prices.push((part.range().start, price));
            }
        }
    }
    ObservedItem {
        is_markup: node.has_tag_name((ns, "MarkupItem")),
        id: node.attribute("ID").map(str::to_owned),
        offset: node.range().start,
        end: node.range().end,
        facts,
        sub_prices,
    }
}

fn allocation(node: Node<'_, '_>, ns: &str) -> Option<crate::rules::Allocation> {
    use crate::rules::Allocation;
    let mut parts = node
        .children()
        .filter(|n| n.has_tag_name((ns, "Qty")) || n.has_tag_name((ns, "QtyPcnt")));
    let part = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let amount = Decimal::parse(&scalar(part)?)?;
    Some(if part.tag_name().name() == "Qty" {
        Allocation::Quantity(amount)
    } else {
        Allocation::Percent(amount)
    })
}

const COMPONENTS: [&str; 6] = [
    "UPComp1", "UPComp2", "UPComp3", "UPComp4", "UPComp5", "UPComp6",
];

// GAEB Lib tgItem. Only direct children are price components of this item.
// SubDescr has its own fields which must not be added to the main price.
fn item_facts(node: Node<'_, '_>, ns: &str) -> crate::rules::ItemFacts {
    item_fields(node.children(), ns)
}

fn item_fields<'a>(
    fields: impl Iterator<Item = Node<'a, 'a>>,
    ns: &str,
) -> crate::rules::ItemFacts {
    let mut facts = crate::rules::ItemFacts::default();
    for child in fields.filter(|n| n.is_element() && n.tag_name().namespace() == Some(ns)) {
        let number = || scalar(child).as_deref().and_then(Decimal::parse);
        let content = &mut facts.content;
        match child.tag_name().name() {
            "Qty" | "QtyTBD" | "LumpSumItem" => content.quantity_or_exception = true,
            "QU" => content.unit = true,
            "Description" => content.description = true,
            "SumDescr" => content.lead.declared = true,
            "SubDescr" => content.lead.parts = true,
            "RefRNo" => content.lead.repetition = true,
            "CONo" => content.change_number = scalar(child).and_then(|s| s.trim().parse().ok()),
            "COStatus" => content.change_status = scalar(child),
            "AlterBidStatus" => {
                facts.status.full_alternative =
                    matches!(scalar(child).as_deref(), Some("New" | "Modified"));
            }
            _ => {}
        }
        match child.tag_name().name() {
            "Qty" | "BillQty" => {
                facts.quantity = number();
                facts.lump_sum.malformed_quantity = facts.quantity.is_none();
            }
            "LumpSumItem" => facts.lump_sum.declared = scalar(child).as_deref() == Some("Yes"),
            "QU" => facts.lump_sum.unit = scalar(child),
            "Provis" => {
                facts.lump_sum.without_total = scalar(child).as_deref() == Some("WithoutTotal");
            }
            "QtyTBD" => facts.free_quantity = scalar(child).as_deref() == Some("Yes"),
            "QtySplit" => facts.allocations.push(allocation(child, ns)),
            "NotOffered" => facts.status.not_offered = scalar(child).as_deref() == Some("Yes"),
            "NotAppl" => facts.status.cancelled = scalar(child).as_deref() == Some("Yes"),
            "DiscountPcnt" => {
                facts.discount = number();
                facts.invalid_discount = facts.discount.is_none();
            }
            "UP" => facts.unit_price = number(),
            name if name.starts_with("UPComp") => {
                if let Some(index) = COMPONENTS.iter().position(|&tag| tag == name) {
                    facts.components.resize_with(6, || None);
                    facts.components[index] = number();
                }
            }
            _ => {}
        }
    }
    facts
}
mod award;
pub(crate) mod conversion;
mod costs;
mod declaration;
mod difference;
mod edits;
mod family;
mod invoice;
mod issue;
mod structure;
mod sustainability;
mod text;
mod utf16;
mod version;
pub use edits::editor::{Editor, Element};
mod measurements;
mod numbering;
mod order;
mod parallel;
mod reconcile;
mod rewrite;
mod rule_context;
mod shapes;
pub(crate) mod transition;
