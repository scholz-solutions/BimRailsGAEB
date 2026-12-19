//! The central model. It follows the meaning of the data; the `gaeb`
//! annotations say where each field lives in the XML of each version.
//! Field order is the order in which elements are written.

use bimrails_gaeb_derive::Gaeb;

use crate::xml::XmlText;

/// A GAEB DA XML document.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct GaebDocument {
    /// Version of the GAEB DA XML standard.
    #[gaeb(path = "GAEBInfo/Version")]
    pub version: Version,
    /// Edition of the standard, e.g. `2009-12`.
    #[gaeb(path = "GAEBInfo/VersDate")]
    pub edition: Option<String>,
    /// Creation date, time and software.
    #[gaeb(path = "GAEBInfo")]
    pub creation: Creation,
    /// The project.
    #[gaeb(path = "PrjInfo")]
    pub project: Project,
    /// Exchange phase.
    #[gaeb(path = "Award/DP")]
    pub phase: Phase,
    /// The bill of quantities.
    #[gaeb(path = "Award/BoQ")]
    pub bill_of_quantities: Option<BillOfQuantities>,
}

/// Version of the GAEB DA XML standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(missing_docs)]
pub enum Version {
    V3_1,
    V3_2,
    V3_3,
    V3_4,
}

impl XmlText for Version {
    fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "3.1" => Some(Self::V3_1),
            "3.2" => Some(Self::V3_2),
            "3.3" => Some(Self::V3_3),
            "3.4" => Some(Self::V3_4),
            _ => None,
        }
    }

    fn text(&self) -> String {
        match self {
            Self::V3_1 => "3.1",
            Self::V3_2 => "3.2",
            Self::V3_3 => "3.3",
            Self::V3_4 => "3.4",
        }
        .to_owned()
    }
}

/// Exchange phase of a bill of quantities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// 80 LV-Katalog
    Catalogue,
    /// 81 Leistungsbeschreibung
    TenderSpecification,
    /// 82 Kostenanschlag
    CostEstimate,
    /// 83 Angebotsaufforderung
    RequestForBids,
    /// 84 Angebotsabgabe
    Bid,
    /// 85 Nebenangebot
    AlternativeBid,
    /// 86 Auftragserteilung
    ContractAward,
    /// 87 Auftragsbestätigung
    OrderConfirmation,
}

const PHASES: [(Phase, &str); 8] = [
    (Phase::Catalogue, "80"),
    (Phase::TenderSpecification, "81"),
    (Phase::CostEstimate, "82"),
    (Phase::RequestForBids, "83"),
    (Phase::Bid, "84"),
    (Phase::AlternativeBid, "85"),
    (Phase::ContractAward, "86"),
    (Phase::OrderConfirmation, "87"),
];

impl XmlText for Phase {
    fn parse(text: &str) -> Option<Self> {
        PHASES
            .iter()
            .find(|(_, code)| *code == text.trim())
            .map(|(p, _)| *p)
    }

    fn text(&self) -> String {
        PHASES
            .iter()
            .find(|(p, _)| p == self)
            .map_or_default(|(_, code)| (*code).to_owned())
    }
}

/// When and with which software a document was created.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Creation {
    /// Date, e.g. `2009-01-05`.
    #[gaeb(path = "Date")]
    pub date: Option<String>,
    /// Time, e.g. `14:00:00`.
    #[gaeb(path = "Time")]
    pub time: Option<String>,
    /// Programmsystem.
    #[gaeb(path = "ProgSystem")]
    pub software: Option<String>,
    /// Umsetzprogramm.
    #[gaeb(path = "ProgName")]
    pub converter: Option<String>,
}

/// A project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Project {
    /// Short name.
    #[gaeb(path = "NamePrj")]
    pub name: Option<String>,
    /// Identifier, since 3.3.
    #[gaeb(path = "PrjID", since = "3.3")]
    pub id: Option<String>,
    /// Title.
    #[gaeb(path = "LblPrj")]
    pub title: Option<String>,
    /// ISO 4217 currency code.
    #[gaeb(path = "Cur")]
    pub currency: Option<String>,
}

/// A bill of quantities (Leistungsverzeichnis).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct BillOfQuantities {
    /// Identifier within the file.
    #[gaeb(attr = "ID")]
    pub id: Option<String>,
    /// Short name.
    #[gaeb(path = "BoQInfo/Name")]
    pub name: Option<String>,
    /// Title.
    #[gaeb(path = "BoQInfo/LblBoQ")]
    pub title: Option<String>,
    /// Top level content.
    #[gaeb(path = "BoQBody")]
    pub content: Content,
}

/// The content of one level: either categories or items.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Content {
    /// Sub-categories.
    #[gaeb(path = "BoQCtgy")]
    Categories(Vec<Category>),
    /// Items.
    #[gaeb(path = "Itemlist/Item")]
    Items(Vec<Item>),
}

impl Default for Content {
    fn default() -> Self {
        Self::Items(Vec::new())
    }
}

/// A category, e.g. a lot, section or title.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct Category {
    /// Identifier within the file.
    #[gaeb(attr = "ID")]
    pub id: Option<String>,
    /// This level's part of the reference number.
    #[gaeb(attr = "RNoPart")]
    pub number: String,
    /// Sub-categories or items.
    #[gaeb(path = "BoQBody")]
    pub content: Content,
}

/// An item (Position).
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub struct Item {
    /// Identifier within the file.
    #[gaeb(attr = "ID")]
    pub id: Option<String>,
    /// The item's part of the reference number.
    #[gaeb(attr = "RNoPart")]
    pub number: String,
    /// Quantity.
    #[gaeb(path = "Qty")]
    pub quantity: Option<Decimal>,
    /// Unit, e.g. `m2`.
    #[gaeb(path = "QU")]
    pub unit: Option<String>,
}

/// A decimal number that keeps its written form, so `100.000` stays `100.000`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decimal(String);

impl Decimal {
    /// The written form.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl XmlText for Decimal {
    fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('-').unwrap_or(text);
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));
        let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        (all_digits(whole) && all_digits(fraction)).then(|| Self(text.to_owned()))
    }

    fn text(&self) -> String {
        self.0.clone()
    }
}

impl XmlText for String {
    fn parse(text: &str) -> Option<Self> {
        Some(text.to_owned())
    }

    fn text(&self) -> String {
        self.clone()
    }
}
