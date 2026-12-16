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

/// `BoQText/Text`: formatted text, with text complements in some XSDs.
#[derive(Clone, Debug, PartialEq)]
pub enum BoQTextText {
    /// Without text complements.
    FText(central::FText),
    /// With text complements.
    FTextTc(central::FTextTC),
}

/// `GAEBQD/GAEBInfo`: the information about the creating software.
#[derive(Clone, Debug, PartialEq)]
pub enum GAEBQDGAEBInfo {
    /// As in all other documents.
    GaebInfo(central::GAEBInfo),
    /// As in the quantity determination documents.
    GaebInfoQd(central::GAEBInfoQD),
}

/// `MastAgrInfo/MastAgrLbl`: the label of a master agreement.
#[derive(Clone, Debug, PartialEq)]
pub enum MastAgrInfoMastAgrLbl {
    /// Plain text.
    Text(String),
    /// Text in several languages.
    MlText(central::MLText),
}

/// `PerfDescr/Description`: the description of a performance description.
#[derive(Clone, Debug, PartialEq)]
pub enum PerfDescrDescription {
    /// The description of an item.
    Description(central::Description),
    /// The description type of performance descriptions.
    PerfDescription(central::PerfDescription),
}

/// `PriceModification/Multiplicator`: a decimal, or any content in GAEB 3.1.
#[derive(Clone, Debug, PartialEq)]
pub enum PriceModificationMultiplicator {
    /// A decimal.
    Number(Decimal),
    /// Any content.
    Xml(Xml),
}

/// The text of an element without child elements.
fn plain_text(xml: &Xml) -> Option<&str> {
    match xml.content.as_slice() {
        [] => Some(""),
        [Content::Text(t)] if xml.attributes.is_empty() => Some(t),
        _ => None,
    }
}

/// The implementations of [`Open`].
pub(crate) struct Hand;

macro_rules! alternative {
    ($in:ident, $out:ident, $hand:ident :: $variant:ident, $ty:ty) => {
        fn $in(value: $ty) -> $hand {
            $hand::$variant(value)
        }
        fn $out(value: &$hand, to: &mut To) -> Option<$ty> {
            if let $hand::$variant(x) = value {
                Some(x.clone())
            } else {
                to.lose_here();
                None
            }
        }
    };
}

impl Open for Hand {
    alternative!(
        boq_text_text_f_text_in,
        boq_text_text_f_text_out,
        BoQTextText::FText,
        central::FText
    );
    alternative!(
        boq_text_text_f_text_tc_in,
        boq_text_text_f_text_tc_out,
        BoQTextText::FTextTc,
        central::FTextTC
    );
    alternative!(
        gaebqd_gaeb_info_gaeb_info_in,
        gaebqd_gaeb_info_gaeb_info_out,
        GAEBQDGAEBInfo::GaebInfo,
        central::GAEBInfo
    );
    alternative!(
        gaebqd_gaeb_info_gaeb_info_qd_in,
        gaebqd_gaeb_info_gaeb_info_qd_out,
        GAEBQDGAEBInfo::GaebInfoQd,
        central::GAEBInfoQD
    );
    alternative!(
        mast_agr_info_mast_agr_lbl_ml_text_in,
        mast_agr_info_mast_agr_lbl_ml_text_out,
        MastAgrInfoMastAgrLbl::MlText,
        central::MLText
    );
    alternative!(
        mast_agr_info_mast_agr_lbl_text_in,
        mast_agr_info_mast_agr_lbl_text_out,
        MastAgrInfoMastAgrLbl::Text,
        String
    );
    alternative!(
        perf_descr_description_description_in,
        perf_descr_description_description_out,
        PerfDescrDescription::Description,
        central::Description
    );
    alternative!(
        perf_descr_description_perf_description_in,
        perf_descr_description_perf_description_out,
        PerfDescrDescription::PerfDescription,
        central::PerfDescription
    );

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
        PriceModificationMultiplicator::Xml(value)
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
