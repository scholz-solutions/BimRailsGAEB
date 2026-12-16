//! The hand-written parts of the central model: content kept as written,
//! the losses of writing into an XSD, and the fields whose XSD types differ
//! so that the generator cannot convert them.

use crate::Decimal;
use crate::generated::central;
use crate::generated::open::Open;
use crate::generated::schemas::Xsd;
use crate::xml::{Content, Xml};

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
pub struct Lost {
    /// Where it is in the central model, such as `/GAEB/Award/BoQ/BoQInfo/Name`.
    pub path: String,
    /// What is lost.
    pub reason: String,
}

/// Writing the central model into one XSD.
pub(crate) struct To {
    schema: Xsd,
    path: Vec<String>,
    /// What the XSD cannot hold, in document order.
    pub(crate) lost: Vec<Lost>,
}

impl To {
    pub(crate) fn new(schema: Xsd) -> Self {
        Self {
            schema,
            path: vec!["GAEB".to_owned()],
            lost: Vec::new(),
        }
    }

    fn here(&self) -> String {
        let mut out = String::new();
        for step in &self.path {
            out.push('/');
            out.push_str(step);
        }
        out
    }

    fn lose(&mut self, path: String, reason: &str) {
        self.lost.push(Lost {
            path,
            reason: reason.to_owned(),
        });
    }

    /// Enter a child element; `index` counts equally named siblings from 1,
    /// and 0 leaves the position out.
    pub(crate) fn enter(&mut self, name: &str, index: usize) {
        if index == 0 {
            self.path.push(name.to_owned());
        } else {
            self.path.push(format!("{name}[{index}]"));
        }
    }

    pub(crate) fn leave(&mut self) {
        self.path.pop();
    }

    /// The element as written, if the target XSD is the one it was read with.
    pub(crate) fn kept(&mut self, kept: Option<&Kept>) -> Option<Xml> {
        let kept = kept?;
        if kept.schema == self.schema {
            return Some(kept.xml.clone());
        }
        let here = self.here();
        self.lose(
            here,
            "the element does not fit its XSD and is written from what could be read",
        );
        None
    }

    pub(crate) fn lose_text(&mut self, present: bool, _name: &str) {
        if present {
            let here = self.here();
            self.lose(here, "the target XSD has no text here");
        }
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

    pub(crate) fn one<T, U>(
        &mut self,
        name: &str,
        value: Option<&T>,
        f: impl FnOnce(&T, &mut Self) -> Option<U>,
    ) -> Option<U> {
        let value = value?;
        self.enter(name, 0);
        let out = f(value, self);
        self.leave();
        out
    }

    pub(crate) fn many<T, U>(
        &mut self,
        name: &str,
        values: &[T],
        mut f: impl FnMut(&T, &mut Self) -> Option<U>,
    ) -> Vec<U> {
        let numbered = values.len() > 1;
        let mut out = Vec::with_capacity(values.len());
        for (i, value) in values.iter().enumerate() {
            self.enter(name, if numbered { i.saturating_add(1) } else { 0 });
            out.extend(f(value, self));
            self.leave();
        }
        out
    }

    /// The first value; the target XSD allows only one.
    pub(crate) fn first<T, U>(
        &mut self,
        name: &str,
        values: &[T],
        f: impl FnOnce(&T, &mut Self) -> Option<U>,
    ) -> Option<U> {
        let (first, rest) = values.split_first()?;
        for i in 0..rest.len() {
            self.enter(name, i.saturating_add(2));
            self.lose_here();
            self.leave();
        }
        self.enter(name, usize::from(!rest.is_empty()));
        let out = f(first, self);
        self.leave();
        out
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
