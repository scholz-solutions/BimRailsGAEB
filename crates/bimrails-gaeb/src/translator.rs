//! Reads GAEB XML into a `Document` and derives its models and observations.
//! Reading uses the read-only parse tree of roxmltree, which retains source
//! ranges for nodes and attribute values to locate diagnostics. Writing goes
//! through the mutable tree in `tree`, built from the same parse.

use self::decimals::decimal_name;
use crate::location::Coordinates;
use crate::{
    Decimal, Diagnostic, Profile,
    rules::{
        Issue, Observations, ObservedItem,
        digits::{self, Width},
    },
};
use roxmltree::{Document as Xml, Node};
use std::sync::{Arc, OnceLock};
pub(crate) use version::profiles;

fn raw<'a>(node: Node<'_, 'a>) -> &'a str {
    node.document()
        .input_text()
        .get(node.range())
        .unwrap_or_default()
}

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
    family: Option<Result<family::Family, Diagnostic>>,
    // An X86 can supply invoice terms even if it has no bill (GAEB §8).
    contract: Option<Result<crate::invoice::Statement, Diagnostic>>,
    lots: Vec<crate::award::LotGroup>,
    other: Vec<ObservedItem>,
    coordinates: OnceLock<Coordinates>,
    observations: Observations,
    // Stated takeoff totals checked against their rows (measurement.total).
    totals: Vec<(usize, crate::rules::takeoff::Observation)>,
    overlong: Vec<usize>,
}

impl Projection {
    fn read(root: Node<'_, '_>, profile: Profile, edition: Option<shapes::Edition>) -> Self {
        // A tree that bypassed `parse_bytes` must not reach the projection.
        if let Some(node) = limits::too_deep(root) {
            return Self {
                family: Some(Err(limits::depth_error(node))),
                ..Self::default()
            };
        }
        let family = family::Family::project(root, profile);
        let other = if family.as_ref().is_ok_and(|f| f.bill().is_some()) {
            Vec::new()
        } else {
            positions(root, profile.namespace)
                .map(|node| observe(node, profile.namespace))
                .collect()
        };
        Self {
            family: Some(family),
            contract: (profile.phase == "86").then(|| invoice::project(root, profile)),
            lots: family::lots(root, profile),
            edition,
            other,
            coordinates: OnceLock::new(),
            overlong: overlong_decimals(root, profile),
            totals: measurements::totals(root, profile),
            observations: Observations {
                widths: vec![],
                costs: costs::observe(root, profile),
                invoice: invoice::observe(root, profile),
                order: order::observe(root, profile),
                structure: structure::observe(root, profile),
                sustainability: sustainability::observe(root, profile),
                takeoffs: measurements::observe(root, profile),
                texts: text::observe(root, profile),
                masks: numbering::masks(root, profile),
            },
        }
    }

    fn items(&self) -> impl Iterator<Item = &ObservedItem> {
        self.positions().filter(|item| !item.is_markup)
    }

    fn positions(&self) -> impl Iterator<Item = &ObservedItem> + Clone {
        self.other.iter().chain(
            self.family
                .as_ref()
                .and_then(|f| f.as_ref().ok())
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
    well_formed: bool,
}

impl Document {
    /// Read UTF-8 or BOM-marked UTF-16 XML in memory. DTDs are disabled, including internal subsets.
    /// No URI in an instance is ever dereferenced.
    ///
    /// # Encodings
    ///
    /// Only UTF-8 and UTF-16, the two encodings every XML 1.0 processor must
    /// read (XML 1.0 §4.3.3), are decoded. A declaration naming US-ASCII or
    /// ISO-8859-1 is accepted only for pure ASCII content, which reads the same
    /// in UTF-8. Any other declared encoding, including ISO-8859-1 with
    /// umlauts, and bytes that are not valid UTF-8 are reported as
    /// `xml.encoding` in [`Self::diagnostics`].
    /// Convert such files to UTF-8 before reading; the original bytes are kept
    /// as given.
    ///
    /// # Limits
    ///
    /// Elements nested deeper than 256 levels are reported as `xml.depth`
    /// and the document is treated as malformed. Decimal elements longer than
    /// 1024 characters are reported as `xml.limit` and left out of
    /// [`Self::decimals`] and the models. See [`crate::Decimal::parse`].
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
                    Ok(profile) => {
                        doc.profile = Some(profile);
                        (doc.decimals, doc.content) = translate(root, profile);
                    }
                    Err(errors) => doc.diagnostics = errors,
                }
            }
        }
        doc.with_limits()
    }

    // Report decimals that `Decimal::parse` refuses for their length. They are
    // absent from `decimals` and the models, so the omission must be visible.
    fn with_limits(mut self) -> Self {
        for &offset in &self.content.overlong {
            let message = format!(
                "decimal exceeds {} characters",
                crate::decimal::MAX_LEXICAL_LENGTH
            );
            let diagnostic = self.at(offset, "xml.limit", message);
            self.diagnostics.push(diagnostic);
        }
        self
    }

    /// Return the bytes this document was read from, including BOM, comments and unknown markup.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.serialized()
    }

    fn serialized(&self) -> &Arc<[u8]> {
        self.encoded
            .as_ref()
            .map_or(&self.bytes, |source| &source.raw)
    }

    /// Well-formed XML for an external validator, normalized to UTF-8.
    /// On parse failure use [`Self::diagnostics`] instead.
    #[must_use]
    pub fn validation_source(&self) -> Option<Arc<[u8]>> {
        self.well_formed
            .then(|| Arc::clone(self.view.as_ref().unwrap_or(&self.bytes)))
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

    /// Resolve a span obtained from this document to a one-based line and column.
    #[must_use]
    pub fn locate(&self, source: crate::Span) -> Option<(usize, usize)> {
        self.xml_bytes()
            .get(source.0)
            .map(|_| self.position(source.0))
    }

    pub(super) fn position(&self, offset: usize) -> (usize, usize) {
        self.content
            .coordinates
            .get_or_init(|| Coordinates::new(&self.bytes))
            .position(&self.bytes, offset)
    }

    fn at(&self, offset: usize, code: &'static str, message: String) -> Diagnostic {
        let (line, column) = self.position(offset);
        Diagnostic::new(code, message, line, column)
    }

    fn located(&self, offset: Option<usize>, code: &'static str, message: String) -> Diagnostic {
        match offset {
            Some(offset) => self.at(offset, code, message),
            None => Diagnostic::unlocated(code, message),
        }
    }

    fn identified(&self) -> Result<Profile, Diagnostic> {
        self.profile.ok_or_else(|| {
            self.diagnostics
                .first()
                .cloned()
                .unwrap_or_else(|| Diagnostic::unlocated("gaeb.identity", "no unambiguous phase"))
        })
    }

    /// Identity, only when all header and phase values agree.
    #[must_use]
    pub fn profile(&self) -> Option<Profile> {
        self.profile
    }

    /// Identity, or the reason it is missing.
    ///
    /// # Errors
    /// Returns the first parsing or identity diagnostic, or `gaeb.identity`
    /// when the document has none but still no unambiguous phase.
    pub fn identity(&self) -> Result<Profile, crate::Error> {
        self.identified().map_err(Into::into)
    }

    /// Parsing and identity errors. Use [`crate::SchemaValidator::validate`] for XSD errors.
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
        let (line, column) = crate::location::prefix_at(bytes, e.valid_up_to());
        Diagnostic::new("xml.encoding", e.to_string(), line, column)
    })?;
    declaration::check(source, order)?;
    Ok(source)
}

/// Read the document a tree serializes to. The result must still be a GAEB document.
pub(super) fn written(tree: &tree::Tree) -> Result<Document, Diagnostic> {
    let result = Document::read(&tree.serialize());
    result.identified()?;
    Ok(result)
}

pub(super) fn parse(doc: &Document) -> Result<Xml<'_>, Diagnostic> {
    parse_bytes(
        doc.view.as_deref().unwrap_or(&doc.bytes),
        doc.encoded.as_ref().map(|s| s.order),
    )
}

fn parse_bytes(bytes: &[u8], order: Option<utf16::Order>) -> Result<Xml<'_>, Diagnostic> {
    let source = source(bytes, order)?;
    let xml = Xml::parse(source).map_err(|e| {
        let (line, column) = syntax_position(source, e.pos());
        Diagnostic::new("xml.syntax", syntax_message(&e), line, column)
    })?;
    if let Some(node) = limits::too_deep(xml.root_element()) {
        return Err(limits::depth_error(node));
    }
    Ok(xml)
}

// The diagnostic carries the corrected position. roxmltree's own position in
// its message would contradict it for bare CR line ends.
fn syntax_message(error: &roxmltree::Error) -> String {
    error
        .to_string()
        .replacen(&format!(" at {}", error.pos()), "", 1)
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
            .nth(row.saturating_sub(2))
            .map_or(source.len(), |(i, _)| i.saturating_add(1))
    };
    let offset = source
        .get(start..)
        .unwrap_or_default()
        .char_indices()
        .nth(col.saturating_sub(1))
        .map_or(source.len(), |(i, _)| start.saturating_add(i));
    crate::location::prefix_at(source.as_bytes(), offset)
}

fn error(node: Node<'_, '_>, code: &'static str, message: &str) -> Diagnostic {
    let (line, column) =
        crate::location::prefix_at(node.document().input_text().as_bytes(), node.range().start);
    Diagnostic::new(code, message, line, column)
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

fn check_release(header: Node<'_, '_>, profile: Profile, errors: &mut Vec<Diagnostic>) {
    let mut dates = header
        .children()
        .filter(|n| n.has_tag_name((profile.namespace, "VersDate")));
    let Some(date) = dates.next() else { return };
    for extra in dates {
        errors.push(error(extra, "gaeb.duplicate", "duplicate VersDate"));
    }
    if let Some(value) = scalar(date)
        && let Some(month) = shapes::year_month(&value)
        && !profile.supports(month)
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
fn detect(root: Node<'_, '_>) -> Result<Profile, Vec<Diagnostic>> {
    let ns = root.tag_name().namespace();
    let candidates: Vec<_> = profiles()
        .iter()
        .filter(|p| Some(p.namespace) == ns)
        .collect();
    let Some(first_profile) = candidates
        .first()
        .filter(|_| root.tag_name().name() == "GAEB")
    else {
        return Err(vec![error(
            root,
            "gaeb.namespace",
            "unknown GAEB root or namespace",
        )]);
    };
    let mut errors = Vec::new();
    let mut headers = root
        .children()
        .filter(|n| n.has_tag_name((ns.unwrap_or_default(), "GAEBInfo")));
    let first = headers.next();
    if let Some(header) = first {
        if single(header, "Version", &mut errors).as_deref() != Some(first_profile.version.as_str())
        {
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
    let mut selected = match candidates.as_slice() {
        [p] if p.version.translator().optional_phase == Some(p.phase.as_str()) => Some(**p),
        _ => None,
    };
    for family in root.children().filter(|n| {
        n.is_element()
            && n.tag_name().namespace() == ns
            && profiles()
                .iter()
                .any(|p| p.family.as_str() == n.tag_name().name())
    }) {
        let dp = phase_value(family, &mut errors);
        let matched = candidates.iter().copied().find(|p| {
            p.family.as_str() == family.tag_name().name() && Some(p.phase.as_str()) == dp.as_deref()
        });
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
        check_release(header, profile, &mut errors);
    }
    selected.filter(|_| errors.is_empty()).ok_or(errors)
}

fn translate(root: Node<'_, '_>, profile: Profile) -> (Vec<Field>, Arc<Projection>) {
    let decimals = || {
        let mut widths = Vec::new();
        let fields = fields(root, profile, &mut widths);
        (fields, widths)
    };
    let content = || profile.version.translator().read(root, profile);
    let ((fields, widths), mut model) = if root.range().len() < 256 * 1024 {
        (decimals(), content())
    } else {
        parallel::both(decimals, content)
    };
    model.observations.widths = widths;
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

// The GAEB elements whose XSD declaration is a decimal, with their parents.
fn decimal_elements<'a>(
    root: Node<'a, 'a>,
    profile: Profile,
) -> impl Iterator<Item = (&'static str, Node<'a, 'a>, Node<'a, 'a>)> {
    root.descendants()
        .filter(move |n| n.is_element() && n.tag_name().namespace() == Some(profile.namespace))
        .filter_map(move |node| {
            let name = decimal_name(node.tag_name().name())?;
            if name == "Multiplicator"
                && profile.version.translator().order.untyped_factor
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
            Some((name, node, parent))
        })
}

// Offsets of decimal elements whose text exceeds the lexical bound of `Decimal::parse`.
fn overlong_decimals(root: Node<'_, '_>, profile: Profile) -> Vec<usize> {
    decimal_elements(root, profile)
        .filter(|(_, node, _)| {
            let length: usize = node
                .children()
                .filter(Node::is_text)
                .filter_map(|n| n.text())
                .map(str::len)
                .sum();
            length > crate::decimal::MAX_LEXICAL_LENGTH
                && scalar(*node).is_some_and(|text| {
                    text.trim_matches([' ', '\t', '\r', '\n']).len()
                        > crate::decimal::MAX_LEXICAL_LENGTH
                })
        })
        .map(|(_, node, _)| node.range().start)
        .collect()
}

fn fields(root: Node<'_, '_>, profile: Profile, widths: &mut Vec<(usize, Width)>) -> Vec<Field> {
    // GAEB §2.1.2, tgPrjInfo/UPFracDig: a requested number of price decimals.
    // Without the request the XSD admits three decimals, as in the BVBS files.
    let requested = fields::child(root, "PrjInfo")
        .and_then(|info| fields::text(info, "UPFracDig"))
        .and_then(|digits| digits.trim().parse::<usize>().ok());
    decimal_elements(root, profile)
        .filter_map(|(name, node, parent)| {
            let number = Decimal::parse(&scalar(node)?)?;
            let offset = node.range().start;
            if parent.tag_name().namespace() == Some(profile.namespace)
                && let Some(width) = width(parent.tag_name().name(), name, &number)
            {
                if let (Width::UnitPrice(_), Some(allowed)) = (&width, requested) {
                    let digits = digits::fraction_digits(&number);
                    widths.push((offset, Width::PriceFraction { digits, allowed }));
                }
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

impl<T: crate::CostSource> crate::Translated<'_, T> {
    /// Compute unit-price totals for ordinary Item elements in source order.
    /// This does not sum categories or include `MarkupItem` elements.
    ///
    /// # Errors
    /// Returns an error if the identity is ambiguous or an item lacks its ID.
    pub fn item_amounts(&self) -> Result<Vec<crate::ItemAmount>, crate::Error> {
        self.source.identified()?;
        self.source
            .content
            .items()
            .map(|item| {
                let id = item.id.as_ref().ok_or_else(|| {
                    self.source
                        .at(item.offset, "gaeb.missing", "missing Item ID".into())
                })?;
                Ok(crate::ItemAmount {
                    id: id.clone(),
                    total: crate::pricing::item_total(&item.facts).map(crate::Number),
                })
            })
            .collect()
    }
}

impl Document {
    fn diagnostic(&self, issue: Issue) -> Diagnostic {
        Diagnostic {
            rule_source: Some(issue.source),
            ..self.at(issue.offset, issue.code, issue.message)
        }
    }

    fn report(&self, issues: Vec<Issue>) -> Vec<Diagnostic> {
        issues
            .into_iter()
            .map(|issue| self.diagnostic(issue))
            .collect()
    }

    /// Apply registered business rules to the original document.
    ///
    /// # Errors
    /// Invalid or conflicting identities prevent selection of a rule set.
    pub fn check_rules(&self) -> Result<Vec<Diagnostic>, crate::Error> {
        let identity = self.identified()?;
        let profile = identity.rules();
        let mut issues = self
            .content
            .observations
            .check(profile, self.content.positions());
        issues.extend(Observations::check_totals(profile, &self.content.totals));
        Ok(self.report(issues))
    }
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
    let mut facts = item_facts(node, ns);
    // GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3: a position inside a bill or category
    // marked with CONo is a supplement position.
    let supplement = node.ancestors().skip(1).any(|scope| {
        let marked = |n: Node<'_, '_>| n.children().any(|c| c.has_tag_name((ns, "CONo")));
        scope.has_tag_name((ns, "BoQCtgy")) && marked(scope)
            || scope.has_tag_name((ns, "BoQ"))
                && scope
                    .children()
                    .find(|c| c.has_tag_name((ns, "BoQInfo")))
                    .is_some_and(marked)
    });
    if supplement {
        facts.content.scope = crate::rules::contents::Scope::Supplement;
    }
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
        facts,
        total: None,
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
            "CONo" => {
                content.supplement = scalar(child)
                    .and_then(|s| s.trim().parse().ok())
                    .and_then(crate::bill::SupplementNumber::new);
            }
            "COStatus" => content.change_status = scalar(child),
            "AlterBidStatus" => {
                facts.status.full_alternative =
                    matches!(scalar(child).as_deref(), Some("New" | "Modified"));
            }
            _ => {}
        }
        match child.tag_name().name() {
            "Qty" => facts.observe_quantity(number()),
            "BillQty" => facts.observe_billing(number()),
            "LumpSumItem" => facts.lump_sum.declared = scalar(child).as_deref() == Some("Yes"),
            "QU" => facts.lump_sum.unit = scalar(child),
            "Provis" => {
                facts.lump_sum.without_total = scalar(child).as_deref() == Some("WithoutTotal");
            }
            "QtyTBD" => facts.free_quantity = scalar(child).as_deref() == Some("Yes"),
            "QtySplit" => facts.allocations.push(allocation(child, ns)),
            "NotOffered" => facts.status.not_offered = scalar(child).as_deref() == Some("Yes"),
            "NotAppl" => facts.status.cancelled = scalar(child).as_deref() == Some("Yes"),
            "DiscountPcnt" => facts.observe_discount(number()),
            "UP" => facts.unit_price = number(),
            name if name.starts_with("UPComp") => {
                if let Some(index) = COMPONENTS.iter().position(|&tag| tag == name) {
                    facts.components.resize_with(COMPONENTS.len(), || None);
                    if let Some(slot) = facts.components.get_mut(index) {
                        *slot = number();
                    }
                }
            }
            _ => {}
        }
    }
    facts
}
mod answer;
mod award;
pub(crate) mod conversion;
mod costs;
mod decimals;
mod declaration;
mod difference;
mod edits;
mod family;
mod fields;
mod invoice;
mod issue;
mod limits;
mod structure;
mod sustainability;
mod text;
mod utf16;
mod version;
pub use edits::{
    BillEdit, BillEntry,
    editor::{Editor, Element},
};
mod measurements;
mod numbering;
mod order;
mod parallel;
mod reconcile;
mod shapes;
pub(crate) mod transition;
pub(crate) mod tree;

#[cfg(test)]
mod tests {
    #[test]
    fn syntax_messages_omit_the_uncorrected_position() {
        let doc = super::Document::read(b"<a>\r\r<b></a>");
        let error = doc.diagnostics().first().unwrap();
        assert_eq!(error.code, "xml.syntax");
        assert!(!error.message.contains(" at "), "{}", error.message);
    }
}
