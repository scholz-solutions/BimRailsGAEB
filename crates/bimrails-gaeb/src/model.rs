//! The hand-written parts of the central model: content kept as written,
//! the losses of writing into an XSD, and the fields whose XSD types differ
//! so that the generator cannot convert them.

use std::fmt::Write as _;

use crate::Decimal;
use crate::generated::central;
use crate::generated::open::Open;
use crate::generated::schemas::Xsd;
use crate::shape::{Shape, Slot, Step, bit};
use crate::xml::{Content, Writer, Xml};

/// Where an element was read from: the start of its tag in the decoded
/// source, which [`crate::Document`] turns into a path and an OZ. Elements
/// the library creates have none. Where an element was read from does not
/// change what it is, so all origins compare equal.
#[derive(Clone, Copy, Debug, Default)]
pub struct Origin(pub(crate) Option<usize>);

impl Origin {
    pub(crate) fn of(node: roxmltree::Node<'_, '_>) -> Self {
        Self(Some(node.range().start))
    }

    /// The start of the tag in the decoded source.
    pub(crate) const fn offset(self) -> Option<usize> {
        self.0
    }

    /// The start of the tag, or 0 for an element the library created.
    pub(crate) const fn start(self) -> usize {
        match self.0 {
            Some(offset) => offset,
            None => 0,
        }
    }
}

impl PartialEq for Origin {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Origin {}

/// An element that did not fit its XSD, as it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The XSD it was read with. Only this XSD can take it unchanged.
    pub schema: Xsd,
    /// The element.
    pub xml: Xml,
}

/// Content that the target XSD cannot hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Lost {
    /// Where it is in the central model, such as `/GAEB/Award/BoQ/BoQInfo/Name`.
    pub path: String,
    /// The nearest element read from a document that holds it, and the rest
    /// of the path below that element, such as `/Name`.
    pub within: Option<(Origin, String)>,
    /// What is lost.
    pub reason: String,
}

/// Writing the central model into one XSD.
pub(crate) struct To {
    schema: Xsd,
    // The elements entered, each with its position among equally named
    // siblings from 1; 0 leaves the position out.
    path: Vec<(&'static str, usize)>,
    // The elements read from a document on the path: depth and origin.
    read: Vec<(usize, Origin)>,
    /// What the XSD cannot hold, in the order it is found while writing.
    pub(crate) lost: Vec<Lost>,
    /// The elements the XSD requires and the model lacks.
    pub(crate) missing: Vec<Lost>,
    /// The values the XSD's length and digit facets do not admit.
    pub(crate) invalid: Vec<Lost>,
}

/// A length or digit facet of an XSD simple type.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Facet {
    MaxLength(usize),
    TotalDigits(usize),
    FractionDigits(usize),
}

/// A simple value an XSD facet can restrict.
pub(crate) trait Restricted {
    /// Why the value does not meet the facet, if it does not.
    fn violates(&self, facet: Facet) -> Option<String>;
}

impl Restricted for str {
    fn violates(&self, facet: Facet) -> Option<String> {
        match facet {
            Facet::MaxLength(max) if self.chars().count() > max => Some(format!(
                "longer than the {max} characters of the target XSD"
            )),
            _ => None,
        }
    }
}

impl Restricted for crate::Decimal {
    fn violates(&self, facet: Facet) -> Option<String> {
        let token = self.lexical().trim().trim_start_matches(['+', '-']);
        let (integer, fraction) = token.split_once('.').unwrap_or((token, ""));
        let fraction = fraction.trim_end_matches('0');
        let integer = integer.trim_start_matches('0');
        let digits = integer.len().saturating_add(fraction.len());
        match facet {
            Facet::TotalDigits(max) if digits > max => {
                Some(format!("more than the {max} digits of the target XSD"))
            }
            Facet::FractionDigits(max) if fraction.len() > max => Some(format!(
                "more than the {max} fraction digits of the target XSD"
            )),
            _ => None,
        }
    }
}

/// Counts the members of a repeated group by the field that holds them.
pub(crate) struct Seen([usize; 64]);

impl Default for Seen {
    fn default() -> Self {
        Self([0; 64])
    }
}

impl Seen {
    /// The position of the next member of this field among its kind, from 1.
    pub(crate) fn next(&mut self, field: u32) -> usize {
        let Some(count) = usize::try_from(field)
            .ok()
            .and_then(|field| self.0.get_mut(field))
        else {
            return 0;
        };
        *count = count.saturating_add(1);
        *count
    }
}

fn steps(out: &mut String, path: &[(&'static str, usize)]) {
    for &(name, index) in path {
        out.push('/');
        out.push_str(name);
        if index > 0 {
            let _ = write!(out, "[{index}]");
        }
    }
}

impl To {
    pub(crate) fn new(schema: Xsd) -> Self {
        Self {
            schema,
            path: vec![("GAEB", 0)],
            read: Vec::new(),
            lost: Vec::new(),
            missing: Vec::new(),
            invalid: Vec::new(),
        }
    }

    fn here(&self) -> String {
        let mut out = String::new();
        steps(&mut out, &self.path);
        out
    }

    fn lose(&mut self, path: String, reason: &str) {
        let lost = self.place(path, reason);
        self.lost.push(lost);
    }

    fn place(&self, path: String, reason: &str) -> Lost {
        let within = self.read.last().map(|&(depth, at)| {
            let mut below = String::new();
            steps(&mut below, self.path.get(depth..).unwrap_or_default());
            let here = self.here();
            below.push_str(path.get(here.len()..).unwrap_or_default());
            (at, below)
        });
        Lost {
            path,
            within,
            reason: reason.to_owned(),
        }
    }

    /// Enter a child element; `index` counts equally named siblings from 1,
    /// and 0 leaves the position out.
    pub(crate) fn enter(&mut self, name: &'static str, index: usize) {
        self.path.push((name, index));
    }

    pub(crate) fn leave(&mut self) {
        self.path.pop();
        let depth = self.path.len();
        while self.read.last().is_some_and(|&(d, _)| d > depth) {
            self.read.pop();
        }
    }

    /// The element as written, if the target XSD is the one it was read with.
    /// Every element passes here first, with where it was read from.
    pub(crate) fn kept<'a>(&mut self, kept: Option<&'a Kept>, at: Origin) -> Option<&'a Xml> {
        if at.0.is_some() {
            let depth = self.path.len();
            while self.read.last().is_some_and(|&(d, _)| d >= depth) {
                self.read.pop();
            }
            self.read.push((depth, at));
        }
        let kept = kept?;
        if kept.schema == self.schema {
            return Some(&kept.xml);
        }
        let here = self.here();
        self.lose(
            here,
            "the element does not fit its XSD and is written from what could be read",
        );
        None
    }

    // Note each facet of the target XSD that the value does not meet.
    fn check<T: Restricted + ?Sized>(&mut self, value: &T, slot: &Slot) {
        for facet in slot.facets() {
            if let Some(reason) = value.violates(facet) {
                let here = self.here();
                let invalid = self.place(here, &reason);
                self.invalid.push(invalid);
            }
        }
    }

    /// Write a child element that holds text.
    pub(crate) fn text(&mut self, w: &mut Writer, slot: &Slot, value: &str) {
        self.check(value, slot);
        w.text_element(slot.name, value);
    }

    /// Write a child element that holds a decimal.
    pub(crate) fn number(&mut self, w: &mut Writer, slot: &Slot, value: &Decimal) {
        self.check(value, slot);
        w.decimal_element(slot.name, value);
    }

    /// Write the text of an element, or note that the target XSD has none.
    pub(crate) fn value(&mut self, w: &mut Writer, shape: &Shape, value: Option<&str>) {
        match value {
            Some(text) if shape.text() => w.text(text),
            Some(_) => {
                let here = self.here();
                self.lose(here, "the target XSD has no text here");
            }
            None => {}
        }
    }

    /// Note the required elements of the target XSD that have no value.
    /// `have` holds the fields that have one.
    pub(crate) fn require(&mut self, shape: &Shape, have: u64) {
        for step in shape.steps() {
            if let Step::Element(slot) = step
                && slot.required
                && have & bit(slot.field) == 0
            {
                self.miss(slot.name);
            }
        }
        for choice in shape.choices {
            if choice.open(have) {
                self.miss(choice.name);
            }
        }
    }

    fn miss(&mut self, name: &str) {
        let path = format!("{}/{name}", self.here());
        let missing = self.place(path, "required by the target XSD");
        self.missing.push(missing);
    }

    pub(crate) fn lose_attribute(&mut self, present: bool, name: &str) {
        if present {
            let path = format!("{}/@{name}", self.here());
            self.lose(path, "the target XSD has no such attribute");
        }
    }

    pub(crate) fn lose_all(&mut self, count: usize, name: &str) {
        for i in 1..=count {
            let path = if count == 1 {
                format!("{}/{name}", self.here())
            } else {
                format!("{}/{name}[{i}]", self.here())
            };
            self.lose(path, "the target XSD has no such element here");
        }
    }

    /// Note an attribute that the target XSD has no place for.
    pub(crate) fn absent_attribute(
        &mut self,
        shape: &Shape,
        field: u32,
        present: bool,
        name: &str,
    ) {
        if !shape.has(field) {
            self.lose_attribute(present, name);
        }
    }

    /// Note the child elements that the target XSD has no place for.
    pub(crate) fn absent(&mut self, shape: &Shape, field: u32, count: usize, name: &str) {
        if !shape.has(field) {
            self.lose_all(count, name);
        }
    }

    /// The text fits, its formatting does not.
    pub(crate) fn lose_formatting(&mut self) {
        let here = self.here();
        self.lose(
            here,
            "the target XSD holds plain text, so the formatting is lost",
        );
    }

    pub(crate) fn lose_here(&mut self) {
        let here = self.here();
        self.lose(here, "the target XSD has no such element here");
    }

    pub(crate) fn lose_root(&mut self) {
        self.lose(
            "/GAEB".to_owned(),
            "the target XSD is for another kind of document",
        );
    }

    /// Write a child element that the central model holds at most once.
    pub(crate) fn one<T: ?Sized>(
        &mut self,
        slot: &'static Slot,
        value: Option<&T>,
        f: impl FnOnce(&T, &mut Self),
    ) {
        if let Some(value) = value {
            self.enter(slot.name, 0);
            f(value, self);
            self.leave();
        }
    }

    /// Write the child elements of one name: all of them, or the first one
    /// where the target XSD allows only one.
    pub(crate) fn all<T>(
        &mut self,
        slot: &'static Slot,
        values: &[T],
        mut f: impl FnMut(&T, &mut Self),
    ) {
        let numbered = values.len() > 1;
        if slot.many {
            for (i, value) in values.iter().enumerate() {
                self.enter(slot.name, if numbered { i.saturating_add(1) } else { 0 });
                f(value, self);
                self.leave();
            }
            return;
        }
        let Some((first, rest)) = values.split_first() else {
            return;
        };
        for i in 0..rest.len() {
            self.enter(slot.name, i.saturating_add(2));
            self.lose_here();
            self.leave();
        }
        self.enter(slot.name, usize::from(numbered));
        f(first, self);
        self.leave();
    }
}

/// `MastAgrInfo/MastAgrLbl`, the label of a master agreement: plain text of
/// at most 60 characters in GAEB 3.1, formatted text in several languages
/// from 3.2 on. The central model holds the formatted text; plain text is one
/// unformatted span.
pub type MastAgrInfoMastAgrLbl = central::MLText;

/// `PriceModification/Multiplicator`: a decimal from GAEB 3.2 on. The 3.1
/// order XSD leaves its type open, so it may hold any content there.
#[derive(Clone, Debug, PartialEq)]
pub enum PriceModificationMultiplicator {
    /// A decimal.
    Number(Decimal),
    /// Content that is not a decimal, from a GAEB 3.1 order document.
    Xml(Xml),
}

/// The text of an element without attributes or child elements.
fn plain_text(xml: &Xml) -> Option<&str> {
    if !xml.attributes.is_empty() {
        return None;
    }
    match xml.content.as_slice() {
        [] => Some(""),
        [Content::Text(t)] => Some(t),
        _ => None,
    }
}

/// The text of a span, and whether it carries no formatting.
fn span_text(span: &central::Span, out: &mut String) -> bool {
    out.push_str(span.value.as_deref().unwrap_or_default());
    span.class.is_none() && span.style.is_none() && span.kept.is_none()
}

/// The characters of formatted text without its formatting. A line break
/// becomes a space: GAEB 3.1 holds the label as a normalized string.
/// Returns whether nothing but the characters was there.
fn ml_text_plain(text: &central::MLText, out: &mut String) -> bool {
    let mut plain = text.style.is_none() && text.text_width.is_none() && text.kept.is_none();
    let mut spans = 0_usize;
    for member in &text.items {
        match member {
            central::MLTextMember::Span(span) => {
                spans = spans.saturating_add(1);
                plain &= span_text(span, out);
            }
            central::MLTextMember::Br(_) => {
                out.push(' ');
                plain = false;
            }
            central::MLTextMember::P(p) => {
                plain = false;
                for m in &p.items {
                    match m {
                        central::PMLTextMember::Span(span) => {
                            span_text(span, out);
                        }
                        central::PMLTextMember::Br(_) => out.push(' '),
                    }
                }
            }
            central::MLTextMember::Div(div) => {
                plain = false;
                for m in &div.items {
                    match m {
                        central::DivMember::Span(span) => {
                            span_text(span, out);
                        }
                        central::DivMember::Br(_) => out.push(' '),
                        central::DivMember::TextComplement(_) => {}
                    }
                }
            }
        }
    }
    plain && spans <= 1
}

/// The implementations of [`Open`].
pub(crate) struct Hand;

impl Open for Hand {
    fn mast_agr_info_mast_agr_lbl_ml_text_in(value: central::MLText) -> MastAgrInfoMastAgrLbl {
        value
    }

    fn mast_agr_info_mast_agr_lbl_ml_text_out(
        value: &MastAgrInfoMastAgrLbl,
        _to: &mut To,
    ) -> Option<central::MLText> {
        Some(value.clone())
    }

    fn mast_agr_info_mast_agr_lbl_text_in(value: String) -> MastAgrInfoMastAgrLbl {
        central::MLText {
            items: vec![central::MLTextMember::Span(Box::new(central::Span {
                value: Some(value),
                ..central::Span::default()
            }))],
            ..central::MLText::default()
        }
    }

    fn mast_agr_info_mast_agr_lbl_text_out(
        value: &MastAgrInfoMastAgrLbl,
        to: &mut To,
    ) -> Option<String> {
        let mut text = String::new();
        if !ml_text_plain(value, &mut text) {
            to.lose_formatting();
        }
        Some(text)
    }

    fn price_modification_multiplicator_number_in(
        value: Decimal,
    ) -> PriceModificationMultiplicator {
        PriceModificationMultiplicator::Number(value)
    }

    fn price_modification_multiplicator_number_out(
        value: &PriceModificationMultiplicator,
        to: &mut To,
    ) -> Option<Decimal> {
        match value {
            PriceModificationMultiplicator::Number(x) => Some(x.clone()),
            PriceModificationMultiplicator::Xml(x) => {
                let number = plain_text(x).and_then(Decimal::parse);
                if number.is_none() {
                    to.lose_here();
                }
                number
            }
        }
    }

    fn price_modification_multiplicator_xml_in(value: Xml) -> PriceModificationMultiplicator {
        match plain_text(&value).and_then(Decimal::parse) {
            Some(number) => PriceModificationMultiplicator::Number(number),
            None => PriceModificationMultiplicator::Xml(value),
        }
    }

    fn price_modification_multiplicator_xml_out(
        value: &PriceModificationMultiplicator,
        _to: &mut To,
    ) -> Option<Xml> {
        match value {
            PriceModificationMultiplicator::Xml(x) => Some(x.clone()),
            PriceModificationMultiplicator::Number(x) => Some(Xml {
                name: crate::xml::Name {
                    namespace: None,
                    prefix: None,
                    local: "Multiplicator".to_owned(),
                },
                attributes: Vec::new(),
                content: vec![Content::Text(x.lexical().to_owned())],
            }),
        }
    }
}

/// An element with the elements around it, outermost first.
pub(crate) type Trail<'a> = [(&'static str, central::Element<'a>)];

/// Visit `root` and every element below it in the order of the XSD, each
/// with its trail: the root first, the element itself last.
pub(crate) fn walk<'a>(
    name: &'static str,
    root: central::Element<'a>,
    f: &mut dyn FnMut(&Trail<'a>),
) {
    fn visit<'a>(
        trail: &mut Vec<(&'static str, central::Element<'a>)>,
        f: &mut dyn FnMut(&Trail<'a>),
    ) {
        f(trail);
        let Some(&(_, element)) = trail.last() else {
            return;
        };
        element.children(&mut |name, child| {
            trail.push((name, child));
            visit(trail, f);
            trail.pop();
        });
    }
    visit(&mut vec![(name, root)], f);
}

/// Visit `root` and every element below it in the order of the XSD, each
/// with the names of the elements around it, the element's own name last.
pub(crate) fn walk_mut(
    name: &'static str,
    root: central::ElementMut<'_>,
    f: &mut dyn FnMut(&[&'static str], &mut central::ElementMut<'_>),
) {
    fn visit(
        trail: &mut Vec<&'static str>,
        name: &'static str,
        mut element: central::ElementMut<'_>,
        f: &mut dyn FnMut(&[&'static str], &mut central::ElementMut<'_>),
    ) {
        trail.push(name);
        f(trail, &mut element);
        element.children_mut(&mut |child, inner| visit(trail, child, inner, f));
        trail.pop();
    }
    visit(&mut Vec::new(), name, root, f);
}

/// The text of a child element with simple content.
pub(crate) fn text<'a>(element: central::Element<'a>, name: &str) -> Option<&'a str> {
    let mut found = None;
    element.values(&mut |child, value| {
        if found.is_none() && child == name {
            found = Some(value);
        }
    });
    found
}

/// The value of an attribute.
pub(crate) fn attribute<'a>(element: central::Element<'a>, name: &str) -> Option<&'a str> {
    let mut found = None;
    element.attributes(&mut |attribute, value| {
        if found.is_none() && attribute == name {
            found = Some(value);
        }
    });
    found
}

/// The characters of an element and of every element below it, in the order
/// of the XSD.
pub(crate) fn characters(name: &'static str, element: central::Element<'_>) -> String {
    let mut out = String::new();
    walk(name, element, &mut |trail| {
        if let Some(&(_, element)) = trail.last() {
            element.values(&mut |name, value| {
                if name.is_empty() {
                    out.push_str(value);
                }
            });
        }
    });
    out
}

/// Whether the element has a child element of this name.
pub(crate) fn has(element: central::Element<'_>, name: &str) -> bool {
    let mut found = text(element, name).is_some();
    element.children(&mut |child, _| found |= child == name);
    found
}

impl central::Root {
    /// The entry element, to change.
    pub(crate) fn element_mut(&mut self) -> (&'static str, central::ElementMut<'_>) {
        match self {
            Self::GAEB(x) => ("GAEB", central::ElementMut::GAEB(x)),
            Self::GAEBCost(x) => ("GAEB", central::ElementMut::GAEBCost(x)),
        }
    }

    /// The entry element.
    pub(crate) fn element(&self) -> (&'static str, central::Element<'_>) {
        match self {
            Self::GAEB(x) => ("GAEB", central::Element::GAEB(x)),
            Self::GAEBCost(x) => ("GAEB", central::Element::GAEBCost(x)),
        }
    }

    /// The GAEB document, unless it is an elemental costing.
    pub(crate) fn gaeb(&self) -> Option<&central::GAEB> {
        match self {
            Self::GAEB(x) => Some(x),
            Self::GAEBCost(_) => None,
        }
    }
}
