//! The central data model.
//!
//! The model describes what a GAEB file means, not how the XSD spells it.
//! XML wrapper elements such as `Award`, `BoQBody` or `Itemlist` have no
//! counterpart here; their content lives where it logically belongs.
//!
//! The prototype covers only a small part of a bill of quantities.

/// A GAEB DA XML document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GaebDocument {
    /// Version of the GAEB DA XML standard.
    pub version: Version,
    /// Edition of the standard as written in the file, e.g. `2009-12`.
    pub edition: Option<String>,
    /// Exchange phase of the document.
    pub phase: Phase,
    /// When and with which software the document was created.
    pub creation: Creation,
    /// The project the document belongs to.
    pub project: Project,
    /// The bill of quantities, if the document contains one.
    pub bill_of_quantities: Option<BillOfQuantities>,
}

/// Version of the GAEB DA XML standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Version {
    /// GAEB DA XML 3.1
    V3_1,
    /// GAEB DA XML 3.2
    V3_2,
    /// GAEB DA XML 3.3
    V3_3,
    /// GAEB DA XML 3.4
    V3_4,
}

impl Version {
    /// The version as written in a GAEB file, e.g. `3.2`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V3_1 => "3.1",
            Self::V3_2 => "3.2",
            Self::V3_3 => "3.3",
            Self::V3_4 => "3.4",
        }
    }

    /// Parses the version as written in a GAEB file.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "3.1" => Some(Self::V3_1),
            "3.2" => Some(Self::V3_2),
            "3.3" => Some(Self::V3_3),
            "3.4" => Some(Self::V3_4),
            _ => None,
        }
    }
}

/// Exchange phase of a bill of quantities (GAEB "Datenaustauschphase").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// 80: bill of quantities catalogue (LV-Katalog)
    Catalogue,
    /// 81: tender specification (Leistungsbeschreibung)
    TenderSpecification,
    /// 82: cost estimate (Kostenanschlag)
    CostEstimate,
    /// 83: request for bids (Angebotsaufforderung)
    RequestForBids,
    /// 84: bid (Angebotsabgabe)
    Bid,
    /// 85: alternative bid (Nebenangebot)
    AlternativeBid,
    /// 86: contract award (Auftragserteilung)
    ContractAward,
    /// 87: order confirmation (Auftragsbestätigung)
    OrderConfirmation,
}

impl Phase {
    /// The phase number as written in a GAEB file, e.g. `83`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Catalogue => "80",
            Self::TenderSpecification => "81",
            Self::CostEstimate => "82",
            Self::RequestForBids => "83",
            Self::Bid => "84",
            Self::AlternativeBid => "85",
            Self::ContractAward => "86",
            Self::OrderConfirmation => "87",
        }
    }

    /// Parses the phase number as written in a GAEB file.
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        match code.trim() {
            "80" => Some(Self::Catalogue),
            "81" => Some(Self::TenderSpecification),
            "82" => Some(Self::CostEstimate),
            "83" => Some(Self::RequestForBids),
            "84" => Some(Self::Bid),
            "85" => Some(Self::AlternativeBid),
            "86" => Some(Self::ContractAward),
            "87" => Some(Self::OrderConfirmation),
            _ => None,
        }
    }
}

/// When and with which software a document was created.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Creation {
    /// Creation date, e.g. `2009-01-05`.
    pub date: Option<String>,
    /// Creation time, e.g. `14:00:00`.
    pub time: Option<String>,
    /// The software system that created the document (Programmsystem).
    pub software: Option<String>,
    /// The program that converted the data to GAEB XML (Umsetzprogramm).
    pub converter: Option<String>,
}

/// The project a document belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Project {
    /// Short name of the project.
    pub name: Option<String>,
    /// Descriptive title of the project.
    pub title: Option<String>,
    /// Currency as ISO 4217 code, e.g. `EUR`.
    pub currency: Option<String>,
}

/// A bill of quantities (Leistungsverzeichnis).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillOfQuantities {
    /// Identifier of the bill of quantities within the file.
    pub id: Option<String>,
    /// Short name of the bill of quantities.
    pub name: Option<String>,
    /// Descriptive title of the bill of quantities.
    pub title: Option<String>,
    /// The categories or items of the top level.
    pub content: Content,
}

/// What a bill of quantities or a category contains.
///
/// A level holds either sub-categories or items, never both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Sub-categories, e.g. lots, sections or titles.
    Categories(Vec<Category>),
    /// Items (Positionen).
    Items(Vec<Item>),
}

impl Default for Content {
    fn default() -> Self {
        Self::Items(Vec::new())
    }
}

/// A category of a bill of quantities, e.g. a lot, section or title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    /// Identifier of the category within the file.
    pub id: Option<String>,
    /// This level's part of the reference number (Ordnungszahl), e.g. `01`.
    pub number: String,
    /// The sub-categories or items of this category.
    pub content: Content,
}

/// An item of a bill of quantities (Position).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Identifier of the item within the file.
    pub id: Option<String>,
    /// The item's part of the reference number (Ordnungszahl), e.g. `0010`.
    pub number: String,
    /// Quantity.
    pub quantity: Option<Decimal>,
    /// Unit of the quantity, e.g. `m2`.
    pub unit: Option<String>,
}

/// A decimal number that keeps its written form.
///
/// `100.000` stays `100.000` when written again, so that reading and writing
/// a file does not change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decimal(String);

impl Decimal {
    /// Creates a decimal from its written form.
    ///
    /// Returns `None` if the text is not a plain decimal number such as
    /// `-12.500`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let digits = text.strip_prefix('-').unwrap_or(text);
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));
        let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        (all_digits(whole) && all_digits(fraction)).then(|| Self(text.to_owned()))
    }

    /// The written form of the number.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
