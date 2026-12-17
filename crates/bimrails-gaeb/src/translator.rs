//! Reads GAEB XML into a `Document`: the central model of the XSD the file
//! follows, the parts that do not fit it, and the facts the business rules
//! observe in the model. Only the identity and the length limits of numbers
//! come from the parse tree. Writing goes from the central model through the
//! target XSD into Canonical XML 2.0.

use crate::generated::{central, schemas::Xsd};
pub(crate) use crate::profile::catalog as profiles;
use crate::{
    Decimal, Diagnostic, Profile,
    rules::{
        Issue, Observations, ObservedItem,
        digits::{self, Width},
    },
};
use roxmltree::{Document as Xml, Node};
use std::sync::Arc;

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
    family: Option<Result<family::Family, Diagnostic>>,
    // An X86 can supply invoice terms even if it has no bill (GAEB §8).
    other: Vec<ObservedItem>,
    observations: Observations,
    // Stated takeoff totals checked against their rows (measurement.total).
    totals: Vec<(crate::At, crate::rules::takeoff::Observation)>,
    overlong: Vec<usize>,
}

impl Projection {
    fn read(model: Option<&central::Root>, src: Source<'_>, profile: Profile) -> Self {
        let family = family::Family::project(model, profile, src);
        let other = if family.as_ref().is_ok_and(|f| f.positions().is_some()) {
            Vec::new()
        } else {
            model.map_or_else(Vec::new, |m| {
                let (name, element) = m.element();
                boq::observe_all(name, element)
            })
        };
        Self {
            family: Some(family),
            other,
            overlong: Vec::new(),
            totals: model.map_or_else(Vec::new, |m| measurements::totals(m, profile, src)),
            observations: Observations {
                widths: vec![],
                costs: model.map_or_else(Vec::new, |m| costs::observe(m, profile)),
                invoice: model.map_or_else(Vec::new, |m| invoice::observe(m, profile)),
                order: model.map_or_else(Vec::new, |m| order::observe(m, profile)),
                structure: model.map_or_else(Vec::new, |m| structure::observe(m, profile)),
                sustainability: model
                    .map_or_else(Vec::new, |m| sustainability::observe(m, profile.phase)),
                takeoffs: model.map_or_else(Vec::new, |m| measurements::observe(m, profile)),
                texts: model.map_or_else(Vec::new, |m| text::observe(m, profile)),
                masks: model.map_or_else(Vec::new, |m| numbering::masks(m, profile)),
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
                .and_then(family::Family::positions)
                .into_iter()
                .flatten(),
        )
    }
}

/// A read GAEB file: its central model, written as Canonical XML 2.0 by
/// [`Document::to_bytes`]. Even malformed input can be recovered with
/// [`Document::as_bytes`]. Identity checks are separate from XSD validation.
#[derive(Clone, Debug)]
pub struct Document {
    // The input as given.
    source: Arc<[u8]>,
    // The document as Canonical XML 2.0; empty if the input is not XML.
    written: Arc<[u8]>,
    xsd: Option<Xsd>,
    root: Option<Arc<central::Root>>,
    // The prefix the file binds to its GAEB namespace, kept on writing.
    prefix: Option<Arc<str>>,
    profile: Option<Profile>,
    // The processing instructions around the document element.
    outside: Arc<crate::xml::Outside>,
    diagnostics: Vec<Diagnostic>,
    warnings: Vec<Diagnostic>,
    decimals: Vec<Field>,
    content: Arc<Projection>,
    well_formed: bool,
    // Where findings are: the elements of the input, indexed while reading.
    locations: Arc<crate::locations::Locations>,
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
        let mut doc = Self {
            source: bytes.into(),
            written: Arc::default(),
            xsd: None,
            root: None,
            prefix: None,
            profile: None,
            outside: Arc::default(),
            diagnostics: vec![],
            warnings: vec![],
            decimals: vec![],
            content: Arc::default(),
            well_formed: false,
            locations: Arc::default(),
        };
        let text = match crate::xml::decode(bytes) {
            Ok(text) => text,
            Err(error) => {
                doc.diagnostics.push(error);
                return doc;
            }
        };
        let xml = match parse_text(&text) {
            Ok(xml) => xml,
            Err(error) => {
                doc.diagnostics.push(error);
                return doc;
            }
        };
        doc.well_formed = true;
        doc.locations = Arc::new(crate::locations::Locations::of(&xml));
        let root = xml.root_element();
        match detect(root) {
            Ok(profile) => doc.profile = Some(profile),
            Err(errors) => doc.diagnostics = errors,
        }
        let name = root.tag_name().name().to_owned();
        let outside = doc.read_model(root);
        if let Some(profile) = doc.profile {
            (doc.decimals, doc.content) =
                translate(root, doc.root.as_deref(), Source(&doc.locations), profile);
        }
        doc.decimals.shrink_to_fit();
        // The parse tree is as large as everything a document keeps. Writing
        // needs a second model of the document, so the tree goes first.
        drop(xml);
        if let Some(outside) = outside {
            doc.write_model(&name, outside);
        }
        // A canonical input is kept once.
        if doc.written[..] == doc.source[..] {
            doc.written = Arc::clone(&doc.source);
        }
        doc.with_limits()
    }

    // Read the central model with the XSD the file follows. Returns the
    // instructions around the document element, unless the document is
    // already written here because no XSD describes it.
    fn read_model(&mut self, root: Node<'_, '_>) -> Option<crate::xml::Outside> {
        let outside = crate::xml::Outside::of(root);
        // Without a GAEB model no XSD describes the file: all of it is kept
        // as written, and the identity diagnostics say why.
        let Some((xsd, model, unfit)) = self.profile.and_then(|p| central_model(root, p)) else {
            let mut w = crate::xml::Writer::around("", None, &outside);
            w.xml(&crate::xml::Xml::of(root));
            self.written = w.finish().into_bytes().into();
            return None;
        };
        self.prefix = root.lookup_prefix(xsd.namespace()).map(Into::into);
        for part in unfit {
            let oz = oz(root.document(), &part.path);
            let diagnostic = Diagnostic::at(
                if part.error { "gaeb.type" } else { "xsd.unfit" },
                part.message,
                part.path,
                oz,
            );
            if part.error {
                self.diagnostics.push(diagnostic);
            } else {
                self.warnings.push(diagnostic);
            }
        }
        self.xsd = Some(xsd);
        self.root = Some(Arc::new(model));
        Some(outside)
    }

    // Write the central model as Canonical XML 2.0 with the XSD it was read
    // with. `name` is the name of the document element.
    fn write_model(&mut self, name: &str, outside: crate::xml::Outside) {
        // Nothing else holds the model yet.
        let (Some(xsd), Some(model)) = (self.xsd, self.root.as_mut().and_then(Arc::get_mut)) else {
            return;
        };
        let mut to = crate::model::To::new(xsd);
        let mut w = crate::xml::Writer::around(xsd.namespace(), self.prefix.as_deref(), &outside);
        w.reserve(self.source.len());
        xsd.write(model, &mut to, &mut w);
        self.written = w.finish().into_bytes().into();
        // They come before the parts inside the document element.
        self.warnings.splice(0..0, outside_warnings(&outside, name));
        self.outside = Arc::new(outside);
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
        &self.source
    }

    /// The document as Canonical XML 2.0 for an external validator.
    /// On parse failure use [`Self::diagnostics`] instead.
    #[must_use]
    pub fn validation_source(&self) -> Option<Arc<[u8]>> {
        self.well_formed.then(|| Arc::clone(&self.written))
    }

    /// The index of the source, to locate findings of the central model.
    pub(super) fn source(&self) -> Source<'_> {
        Source(&self.locations)
    }

    /// The document as it is written, to compare two documents cheaply.
    pub(super) fn written(&self) -> &[u8] {
        &self.written
    }

    /// The document as Canonical XML 2.0 with the default settings of the
    /// specification, written from its central model, in an owned immutable
    /// buffer. A well-formed file that is not a GAEB document is written as
    /// Canonical XML 2.0 too, all of it kept as read. Cloning the handle
    /// shares the bytes and leaves them valid after the document drops.
    ///
    /// # Errors
    /// A file that is not well-formed XML has no document to write: the
    /// error is its single diagnostic. [`Self::as_bytes`] returns the input.
    pub fn to_bytes(&self) -> Result<Arc<[u8]>, crate::Error> {
        if self.well_formed {
            return Ok(Arc::clone(&self.written));
        }
        Err(self
            .diagnostics
            .first()
            .cloned()
            .unwrap_or_else(|| Diagnostic::unlocated("xml.syntax", "not well-formed XML"))
            .into())
    }

    /// The central model, if the document is a known GAEB document.
    pub(crate) fn central(&self) -> Option<&central::Root> {
        self.root.as_deref()
    }

    /// The parts of the file that do not fit its XSD. Each is kept as written
    /// and comes out unchanged when the document is written in the same XSD.
    #[must_use]
    pub fn warnings(&self) -> &[Diagnostic] {
        &self.warnings
    }

    /// Resolve a span obtained from this document to the path of its element.
    #[must_use]
    pub fn locate(&self, source: crate::Span) -> Option<String> {
        self.locate_all([source]).pop().flatten()
    }

    /// Resolve spans obtained from this document to the paths of their
    /// elements.
    #[must_use]
    pub fn locate_all(
        &self,
        sources: impl IntoIterator<Item = crate::Span>,
    ) -> Vec<Option<String>> {
        sources
            .into_iter()
            .map(|span| {
                let node = self.locations.element(span.0)?;
                Some(self.locations.path(node))
            })
            .collect()
    }

    fn at(&self, at: impl Into<crate::At>, code: &'static str, message: String) -> Diagnostic {
        self.at_all([(at.into(), code, message)].into_iter())
            .pop()
            .unwrap_or_else(|| Diagnostic::unlocated(code, String::new()))
    }

    // Locate many findings.
    fn at_all<A: Into<crate::At>>(
        &self,
        findings: impl Iterator<Item = (A, &'static str, String)>,
    ) -> Vec<Diagnostic> {
        crate::locations::place(&self.locations, findings)
    }

    /// The path and OZ of a place below an element read from this document.
    pub(crate) fn place(
        &self,
        at: crate::model::Origin,
        below: &str,
    ) -> Option<(String, Option<String>)> {
        let index = &self.locations;
        let node = index.element(crate::At::from(at.offset()?))?;
        // The source's own path where it reaches, such as `Remark` for the
        // only `Remark[1]`.
        let (found, rest) = index.descend(node, below);
        let mut path = index.path(found);
        path.push_str(rest);
        Some((path, index.oz(node)))
    }

    /// The path and OZ of the deepest source element on a path below a read
    /// one.
    pub(crate) fn place_found(
        &self,
        at: crate::model::Origin,
        below: &str,
    ) -> Option<(String, Option<String>)> {
        let index = &self.locations;
        let node = index.element(crate::At::from(at.offset()?))?;
        let (found, _) = index.descend(node, below);
        Some((index.path(found), index.oz(found)))
    }

    /// Where an element below the document element starts in the source.
    pub(crate) fn start_at(&self, below: &str) -> Option<usize> {
        self.locations.start_below(0, below)
    }

    /// The nearest element with an ID at or above a finding and the steps
    /// below it, which insertions and removals elsewhere leave unchanged.
    pub(super) fn anchor(&self, at: crate::At) -> Anchor {
        self.locations
            .element(at)
            .map_or_else(Anchor::default, |node| self.anchor_at(node, ""))
    }

    /// The same for a path of this document, such as a schema finding's.
    pub(super) fn anchor_of(&self, path: &str) -> Anchor {
        let below = path
            .strip_prefix('/')
            .and_then(|rest| rest.find('/').and_then(|at| rest.get(at..)))
            .unwrap_or_default();
        let (node, rest) = self.locations.descend(0, below);
        self.anchor_at(node, rest)
    }

    // `rest` is what the index does not reach below the element.
    fn anchor_at(&self, node: u32, rest: &str) -> Anchor {
        let (id, steps) = self.locations.anchor(node);
        let mut below: Vec<(String, u32)> = steps
            .into_iter()
            .rev()
            .map(|(name, position)| (name.to_owned(), position))
            .collect();
        for step in rest.split('/').filter(|s| !s.is_empty()) {
            let (name, position) = step.split_once('[').map_or((step, 0), |(name, n)| {
                let n: u32 = n.trim_end_matches(']').parse().unwrap_or(1);
                (name, n.saturating_sub(1))
            });
            below.push((name.to_owned(), position));
        }
        Anchor {
            id: id.map(str::to_owned),
            below,
        }
    }

    /// Where an element below a read one starts in the source.
    pub(crate) fn start_below(&self, at: crate::model::Origin, below: &str) -> Option<usize> {
        let index = &self.locations;
        let node = index.element(crate::At::from(at.offset()?))?;
        index.start_below(node, below)
    }

    fn located(
        &self,
        offset: Option<impl Into<crate::At>>,
        code: &'static str,
        message: String,
    ) -> Diagnostic {
        match offset {
            Some(offset) => self.at(offset, code, message),
            None => Diagnostic::unlocated(code, message),
        }
    }

    // A mismatch of the order exchange, with the reference of its rule.
    fn mismatch(&self, found: crate::order::Mismatch) -> Diagnostic {
        let mut diagnostic = self.located(found.offset, found.code, found.message.into());
        diagnostic.rule_source = found.source;
        diagnostic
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

// No XSD describes an instruction outside the document element: it is kept
// and written, and reported like every part that does not fit. `name` is
// the name of the document element.
fn outside_warnings(outside: &crate::xml::Outside, name: &str) -> Vec<Diagnostic> {
    outside
        .targets()
        .map(|target| {
            Diagnostic::at(
                "xsd.unfit",
                format!("processing instruction <?{target}?> outside the document element"),
                format!("/{name}"),
                None,
            )
        })
        .collect()
}

/// Parse the document as written from its central model.
pub(super) fn parse_written(doc: &Document) -> Result<Xml<'_>, Diagnostic> {
    let text = std::str::from_utf8(&doc.written)
        .map_err(|e| Diagnostic::unlocated("xml.encoding", e.to_string()))?;
    parse_text(text)
}

// A file that is not well-formed XML is not a GAEB problem: one diagnostic,
// with the parser's message and position, and nothing else runs.
pub(super) fn parse_text(text: &str) -> Result<Xml<'_>, Diagnostic> {
    // K13: the nesting limit applies before the parser builds a tree.
    if let Some(offset) = limits::too_deep(text) {
        return Err(limits::depth_error(text, offset));
    }
    Xml::parse(text).map_err(|e| {
        let pos = e.pos();
        let message = e.to_string().replacen(&format!(" at {pos}"), "", 1);
        Diagnostic::new(
            "xml.syntax",
            format!("not well-formed XML, not a GAEB error: {message}"),
            pos.row,
            pos.col,
        )
    })
}

/// An element independently of the indexes in its path, which shift with
/// every insertion and removal: the nearest element with an ID and the steps
/// below it, by name and position among equally named siblings.
#[derive(Debug, Default, Eq, Hash, PartialEq)]
pub(super) struct Anchor {
    id: Option<String>,
    below: Vec<(String, u32)>,
}

/// The index of the source a central model was read from, to locate findings.
#[derive(Clone, Copy)]
pub(super) struct Source<'a>(&'a crate::locations::Locations);

impl Source<'_> {
    /// A finding at an element of the source, by its path and OZ.
    pub(super) fn error(
        self,
        at: impl Into<crate::At>,
        code: &'static str,
        message: &str,
    ) -> Diagnostic {
        crate::locations::place(
            self.0,
            std::iter::once((at.into(), code, message.to_owned())),
        )
        .pop()
        .unwrap_or_else(|| Diagnostic::unlocated(code, message))
    }
}

// GAEB tgItem and tgBoQCtgy: the OZ joins the RNoPart of the categories and
// the position, and the position's RNoIndex.
pub(super) fn oz_of(node: Node<'_, '_>) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    let mut position = false;
    for n in node.ancestors().filter(Node::is_element) {
        match n.tag_name().name() {
            "Item" | "MarkupItem" => {
                position = true;
                if let Some(index) = n.attribute("RNoIndex") {
                    parts.push(index);
                }
                parts.extend(n.attribute("RNoPart"));
            }
            "BoQCtgy" => parts.extend(n.attribute("RNoPart")),
            _ => {}
        }
    }
    (position || !parts.is_empty()).then_some(())?;
    parts.reverse();
    Some(parts.join("."))
}

// The OZ at a path the reader reported, in the parsed document.
pub(super) fn oz(xml: &Xml<'_>, path: &str) -> Option<String> {
    let mut node = xml.root();
    for step in path.split('/').filter(|s| !s.is_empty()) {
        let (name, index) = match step.split_once('[') {
            Some((name, rest)) => (name, rest.trim_end_matches(']').parse().ok()?),
            None => (step, 1_usize),
        };
        node = node
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == name)
            .nth(index.checked_sub(1)?)?;
    }
    oz_of(node)
}

// The XSDs of a profile to read a file with: the one its GAEBInfo/VersDate
// names, else those without a date, else the latest.
fn pool(profile: Profile, vers_date: Option<&str>) -> Vec<Xsd> {
    let date = vers_date.and_then(lexical::year_month);
    let candidates: Vec<Xsd> = Xsd::ALL
        .into_iter()
        .filter(|x| {
            x.namespace() == profile.namespace
                && x.version() == profile.version.as_str()
                && profile.phase.of(*x)
        })
        .collect();
    let dated = candidates
        .iter()
        .filter(|x| x.date().is_some() && x.date() == date)
        .copied()
        .collect::<Vec<_>>();
    let open = candidates
        .iter()
        .filter(|x| x.date().is_none())
        .copied()
        .collect::<Vec<_>>();
    let latest = candidates.iter().map(|x| x.date()).max().flatten();
    if !dated.is_empty() {
        dated
    } else if !open.is_empty() {
        open
    } else {
        candidates
            .into_iter()
            .filter(|x| x.date() == latest)
            .collect()
    }
}

// The XSD among those of a profile that the file fits best.
fn central_model(
    root: Node<'_, '_>,
    profile: Profile,
) -> Option<(Xsd, central::Root, Vec<crate::xml::Unfit>)> {
    let date = fields::child(root, "GAEBInfo").and_then(|n| fields::text(n, "VersDate"));
    // GAEB 3.1 §5.1 permits two XSDs for X84: read with the one that fits.
    pool(profile, date.as_deref())
        .into_iter()
        .map(|xsd| {
            let mut r = crate::xml::Reader::new(xsd);
            let model = xsd.read(&mut r, root);
            (xsd, model, r.unfit)
        })
        .min_by_key(|(_, _, unfit)| unfit.len())
}

fn error(node: Node<'_, '_>, code: &'static str, message: &str) -> Diagnostic {
    Diagnostic::at(code, message, crate::xml::path(node), oz_of(node))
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
        && let Some(month) = lexical::year_month(&value)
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
        [p] if p.version.translator().optional_phase == Some(p.phase) => Some(**p),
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

fn translate(
    root: Node<'_, '_>,
    model: Option<&central::Root>,
    src: Source<'_>,
    profile: Profile,
) -> (Vec<Field>, Arc<Projection>) {
    let decimals = || {
        let mut widths = Vec::new();
        let fields = fields(root, profile, &mut widths);
        (fields, widths, overlong_decimals(root, profile))
    };
    let content = || Projection::read(model, src, profile);
    let ((fields, widths, overlong), mut model) = if root.range().len() < 256 * 1024 {
        (decimals(), content())
    } else {
        parallel::both(decimals, content)
    };
    model.observations.widths = widths;
    model.overlong = overlong;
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
            // GAEB Lib: tgDimension/Length vs tgBoQBkdn and tgECBkdn;
            // tgCostApproach/Value vs the string in tgUserValue.
            let parent = node.parent_element()?;
            let key = (parent.tag_name().name(), node.tag_name().name());
            let index = central::DECIMALS.binary_search(&key).ok()?;
            let &(_, name) = central::DECIMALS.get(index)?;
            if name == "Multiplicator"
                && profile.version.translator().order.untyped_factor
                && !decimal_factor(node, profile.namespace)
            {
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

// The widths of a decimal that GAEB limits. `requested` is
// tgPrjInfo/UPFracDig (GAEB §2.1.2): a requested number of price decimals.
// Without the request the XSD admits three decimals, as in the BVBS files.
fn note_widths(
    parent: &str,
    field: &Field,
    requested: Option<usize>,
    widths: &mut Vec<(usize, Width)>,
) {
    let Some(width) = width(parent, field.name, &field.number) else {
        return;
    };
    if let (Width::UnitPrice(_), Some(allowed)) = (&width, requested) {
        let digits = digits::fraction_digits(&field.number);
        widths.push((field.offset, Width::PriceFraction { digits, allowed }));
    }
    widths.push((field.offset, width));
}

fn requested_fraction(digits: Option<&str>) -> Option<usize> {
    digits?.trim().parse().ok()
}

fn fields(root: Node<'_, '_>, profile: Profile, widths: &mut Vec<(usize, Width)>) -> Vec<Field> {
    let requested = requested_fraction(
        fields::child(root, "PrjInfo")
            .and_then(|info| fields::text(info, "UPFracDig"))
            .as_deref(),
    );
    decimal_elements(root, profile)
        .filter_map(|(name, node, parent)| {
            let field = Field {
                name,
                offset: node.range().start,
                number: Decimal::parse(&scalar(node)?)?,
            };
            if parent.tag_name().namespace() == Some(profile.namespace) {
                note_widths(parent.tag_name().name(), &field, requested, widths);
            }
            Some(field)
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
            severity: issue.severity,
            ..self.at(issue.offset, issue.code, issue.message)
        }
    }

    // Locate many issues with one parse of the document.
    fn report(&self, issues: Vec<Issue>) -> Vec<Diagnostic> {
        let sources: Vec<_> = issues
            .iter()
            .map(|issue| (issue.source, issue.severity))
            .collect();
        let located = self.at_all(
            issues
                .into_iter()
                .map(|issue| (issue.offset, issue.code, issue.message)),
        );
        located
            .into_iter()
            .zip(sources)
            .map(|(diagnostic, (source, severity))| Diagnostic {
                rule_source: Some(source),
                severity,
                ..diagnostic
            })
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

const COMPONENTS: [&str; 6] = [
    "UPComp1", "UPComp2", "UPComp3", "UPComp4", "UPComp5", "UPComp6",
];

mod answer;
mod award;
pub(crate) mod boq;
pub(crate) mod conversion;
mod costs;
mod difference;
mod edits;
mod family;
mod fields;
mod invoice;
mod issue;
mod limits;
pub(crate) use limits::MAX_DEPTH;
mod structure;
mod sustainability;
mod text;
pub use edits::{
    BillEdit, BillEntry,
    editor::{Editor, Element},
};
mod lexical;
mod measurements;
mod numbering;
pub(crate) mod order;
mod parallel;
mod reconcile;
pub(crate) mod transition;
mod written;
pub(crate) use written::Written;

#[cfg(test)]
mod tests {
    #[test]
    fn malformed_xml_is_one_diagnostic_with_the_parser_position() {
        let doc = super::Document::read(b"<a>\n<b></a>");
        let [error] = doc.diagnostics() else {
            panic!("{:?}", doc.diagnostics());
        };
        assert_eq!(error.code, "xml.syntax");
        assert!(
            error
                .message
                .starts_with("not well-formed XML, not a GAEB error")
        );
        assert!(!error.message.contains(" at "), "{}", error.message);
        // The mismatched end tag `</a>` starts in line 2, column 4.
        assert_eq!(
            (error.line.map(u32::from), error.column.map(u32::from)),
            (Some(2), Some(4))
        );
    }
}
