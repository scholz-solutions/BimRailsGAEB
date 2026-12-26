//! The document: information about the file, the project and the award.

use std::any::Any;
use std::fmt;
use std::str::FromStr;

use bimrails_gaeb_derive::Gaeb;

use super::{
    AdditionalText, AwardInfo, BillOfQuantities, CatalogueAssignment, ContractParty,
    CostDetermination, Currency, IndividualOrder, Invoice, NamedAddress, Order, Site, Text,
    WageChange, YesNo,
};
use crate::Error;
use crate::node::{self, Part};

/// A GAEB DA XML document.
///
/// Its phase decides what it contains: a bill of quantities (80 to 87), its
/// calculation (52) or quantity determination (31), a time contract (83Z to 86ZE), an
/// invoice (89 and 89B), the costs of a construction project (50 and 51), or an order
/// between a trade business and a wholesaler (93, 94, 96 and 97).
///
/// A method that fails leaves the document as it was.
// A new phase adds fields here and a variant to `Phase`. This way it breaks no user.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[non_exhaustive]
#[gaeb(
    root = "GAEB",
    namespace = "3.1 93 94 96 97: http://www.gaeb.de/GAEB_DA_XML/200706 | 3.1: http://www.gaeb.de/GAEB_DA_XML/200407 | http://www.gaeb.de/GAEB_DA_XML/DA{phase}/{version}",
    fields = "31: version creation project phase award client contractor bill_of_quantities | 50 51: version creation project phase cost_determination additional_texts | 93 94 96 97: version creation project phase order additional_texts white_space | Z: version creation phase award individual_order client contractor sites bill_of_quantities"
)]
pub struct Document {
    /// Version of the GAEB DA XML standard: `3.1-2007`, `3.1-2009`, `3.2`, `3.3-2021`,
    /// `3.3-2023` or `3.4`.
    #[gaeb(path = "GAEBInfo/.", required)]
    pub version: Version,
    /// Creation date, time and software.
    #[gaeb(path = "GAEBInfo/.", required)]
    pub creation: Creation,
    /// The project.
    #[gaeb(path = "31: QtyDeterm/PrjInfo | PrjInfo", forbidden = "3.2 31")]
    pub project: Option<Project>,
    /// Exchange phase.
    #[gaeb(
        path = "31: QtyDeterm/DP | 50 51: ElementalCosting/DP | 93 94 96 97: Order/DP | 89: Invoice/DP | Award/DP",
        required
    )]
    pub phase: Phase,
    /// Information about the award.
    #[gaeb(
        path = "31: QtyDeterm/. | Award/AwardInfo",
        forbidden = "3.2 31 | 89",
        required = "Z"
    )]
    pub award: Option<AwardInfo>,
    /// Information about an individual order of a master agreement.
    #[gaeb(
        path = "Award/IndivAgrInfo",
        since = "3.2",
        forbidden = "80 83 84 85 86 !86ZE | 87 89",
        required = "86ZE"
    )]
    pub individual_order: Option<IndividualOrder>,
    /// The client (Auftraggeber).
    #[gaeb(
        path = "31: QtyDeterm/OWN | 89: Invoice/OWN | Award/OWN",
        before = "31: BoQ",
        forbidden = "84 !Z | 3.2.. 85",
        required = "3.2.. 86 87 | Z"
    )]
    pub client: Option<ContractParty>,
    /// The parties for whom the work is done (Bedarfsträger).
    #[gaeb(
        path = "89: Invoice/Requester | Award/Requester",
        forbidden = "84 | 3.2.. 85"
    )]
    pub requesters: Vec<NamedAddress>,
    /// The bidder or contractor (Bieter, Auftragnehmer).
    #[gaeb(
        path = "31: QtyDeterm/CTR | 89: Invoice/CTR | Award/CTR",
        before = "31: BoQ",
        forbidden = "3.2.. 83 | 86ZE",
        required = "3.2.. 84 86 87"
    )]
    pub contractor: Option<ContractParty>,
    /// Construction sites and the places to notify about them.
    #[gaeb(
        path = "89: Invoice/. | Award/.",
        forbidden = "84 | 3.2.. 85",
        required = "86ZE"
    )]
    pub sites: Vec<Site>,
    /// Additional texts of the award or invoice.
    #[gaeb(path = "89: Invoice/AddText | Award/AddText", forbidden = "84")]
    pub award_texts: Vec<AdditionalText>,
    /// The bill of quantities. A cost determination has its own list of bills.
    #[gaeb(
        path = "31: QtyDeterm/. | 89: Invoice/BoQ | Award/BoQ",
        required = "3.1 | 31 84 Z"
    )]
    pub bill_of_quantities: Option<BillOfQuantities>,
    /// The invoice for the work.
    #[gaeb(path = "Invoice/.", only = "89", required)]
    pub invoice: Option<Invoice>,
    /// The cost determination or the construction cost catalogue.
    #[gaeb(path = "ElementalCosting/.", only = "50 51", required)]
    pub cost_determination: Option<CostDetermination>,
    /// The order between a trade business and a wholesaler.
    #[gaeb(path = "Order/.", only = "93 94 96 97")]
    pub order: Option<Order>,
    /// A change of the wages and the prices it applies to.
    #[gaeb(path = "Award/WgChange", forbidden = "89")]
    pub wage_change: Option<WageChange>,
    /// Additional texts of the document.
    #[gaeb(path = "AddText", forbidden = "84")]
    pub additional_texts: Vec<AdditionalText>,
    /// Whether white space in the texts is kept (`preserve`) or not
    /// (`default`). Exists only in 3.1, where white space is kept if this is
    /// missing.
    #[gaeb(path = "@xml:space", until = "3.1", values = "default preserve")]
    pub white_space: Option<String>,
}

impl Document {
    /// Creates an empty document.
    #[must_use]
    pub fn new(version: Version, phase: Phase) -> Self {
        Self {
            version,
            creation: Creation::default(),
            project: None,
            phase,
            award: None,
            individual_order: None,
            client: None,
            requesters: Vec::new(),
            contractor: None,
            sites: Vec::new(),
            award_texts: Vec::new(),
            bill_of_quantities: None,
            invoice: None,
            cost_determination: None,
            order: None,
            wage_change: None,
            additional_texts: Vec::new(),
            white_space: None,
        }
    }

    /// Changes every value of type `T` in the document, at any depth.
    ///
    /// `T` is the type of the closure's parameter. Inner values are changed before the
    /// values that contain them. Calculated fields are not passed to the closure.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::Document;
    /// use bimrails_gaeb::model::Item;
    ///
    /// fn remove_prices(document: &mut Document) {
    ///     document.edit(|item: &mut Item| item.price = None);
    /// }
    /// ```
    pub fn edit<T: Part>(&mut self, change: impl FnMut(&mut T)) {
        edit(self, change);
    }

    /// Returns all values of type `T` in the document, at any depth.
    ///
    /// Inner values come before the values that contain them. Calculated fields are not
    /// searched, so [`VatPart`](super::VatPart)s are only in
    /// [`Totals::vat_parts`](super::Totals::vat_parts).
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::Document;
    /// use bimrails_gaeb::model::Item;
    ///
    /// fn items_without_price(document: &Document) -> usize {
    ///     let items = document.find_all::<Item>().into_iter();
    ///     items.filter(|item| item.price.is_none()).count()
    /// }
    /// ```
    #[must_use]
    pub fn find_all<T: Part>(&self) -> Vec<&T> {
        find_all(self)
    }
}

/// Changes every value of type `T` in a document or a part of one, at any depth.
///
/// This includes `within` itself. For a document, it does the same as
/// [`Document::edit`]. A part has no amounts and no full numbers afterwards, because only
/// a document can calculate them.
///
/// # Examples
///
/// Only the text complements of one item, inside [`Document::edit`]:
///
/// ```
/// use bimrails_gaeb::model::{Item, Text, TextComplement};
/// use bimrails_gaeb::{Document, edit};
///
/// fn answer(document: &mut Document, item_id: &str, mark: &str, answer: &Text) {
///     document.edit(|item: &mut Item| {
///         if item.id.as_deref() == Some(item_id) {
///             edit(item, |complement: &mut TextComplement| {
///                 if complement.mark.as_deref() == Some(mark) {
///                     complement.body = Some(answer.clone());
///                     complement.empty = None;
///                 }
///             });
///         }
///     });
/// }
/// ```
pub fn edit<T: Part>(within: &mut dyn Part, mut change: impl FnMut(&mut T)) {
    let any: &mut dyn Any = within;
    if let Some(document) = any.downcast_mut::<Document>() {
        node::edit(document, &mut change);
        document.calculate();
        return;
    }
    node::edit(within, &mut change);
    node::forget(within);
}

/// Returns all values of type `T` in a document or a part of one, at any depth.
///
/// This includes `within` itself. The order is that of [`Document::find_all`].
#[must_use]
pub fn find_all<T: Part>(within: &dyn Part) -> Vec<&T> {
    node::find(within)
}

/// Version and edition of the GAEB DA XML standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Gaeb)]
#[gaeb(elements = "Version VersDate")]
pub enum Version {
    /// 3.1, edition 2007-11; also read for unknown editions of 3.1.
    #[gaeb(texts = "3.1 2007-11")]
    V3_1_2007,
    /// 3.1, edition 2009-12; also read for version 3.0.
    #[gaeb(texts = "3.1 2009-12", alias = "3.0")]
    V3_1_2009,
    /// 3.2, edition 2013-10; the files of a time contract name the edition 2014-03.
    #[gaeb(texts = "Z: 3.2 2014-03 | 3.2 2013-10")]
    V3_2,
    /// 3.3, edition 2021-05; also read for unknown editions of 3.3.
    #[gaeb(texts = "3.3 2021-05")]
    V3_3_2021,
    /// 3.3, edition 2023-01, which has only phase 31.
    #[gaeb(texts = "3.3 2023-01")]
    V3_3_2023,
    /// 3.4, edition 2026-09.
    #[gaeb(texts = "3.4 2026-09")]
    V3_4,
}

impl Version {
    const NAMES: [(Self, &str); 6] = [
        (Self::V3_1_2007, "3.1-2007"),
        (Self::V3_1_2009, "3.1-2009"),
        (Self::V3_2, "3.2"),
        (Self::V3_3_2021, "3.3-2021"),
        (Self::V3_3_2023, "3.3-2023"),
        (Self::V3_4, "3.4"),
    ];

    /// The version number without the edition, e.g. `3.1`.
    pub(crate) fn number(self) -> &'static str {
        self.code().split(' ').next().unwrap_or_default()
    }
}

/// Formats the number, with the year of the edition if there are several, e.g. `3.2`
/// or `3.3-2021`.
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names = Self::NAMES.iter();
        let (_, name) = names.find(|(own, _)| own == self).ok_or(fmt::Error)?;
        f.pad(name)
    }
}

/// Reads what [`Display`](fmt::Display) writes.
impl FromStr for Version {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let found = Self::NAMES.iter().find(|(_, name)| *name == text);
        found.map(|(own, _)| *own).ok_or_else(|| {
            let known = Self::NAMES.map(|(_, name)| name).join(", ");
            Error::new("Version", format!("{text:?} is none of {known}"))
        })
    }
}

/// Exchange phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Gaeb)]
#[non_exhaustive]
pub enum Phase {
    /// 31, quantity determination (Mengenermittlung); not in 3.1. The only phase of
    /// 3.3 edition 2023-01.
    #[gaeb(value = "31", since = "3.2")]
    QuantityDetermination,
    /// 50.1, construction cost catalogue (Baukostenkatalog) whose sections and
    /// elements have only the part of the number for their level.
    #[gaeb(value = "50.1", only = "3.3-2021 3.4")]
    CostCatalogue1,
    /// 50.2, construction cost catalogue whose sections and elements have the
    /// full number.
    #[gaeb(value = "50.2", only = "3.3-2021 3.4")]
    CostCatalogue2,
    /// 51.1, cost determination (Kostenermittlung) with numbers as in 50.1.
    #[gaeb(value = "51.1", only = "3.3-2021 3.4")]
    CostDetermination1,
    /// 51.2, cost determination with numbers as in 50.2.
    #[gaeb(value = "51.2", only = "3.3-2021 3.4")]
    CostDetermination2,
    /// 52, calculation of a bill of quantities (Kalkulationsdaten); not in 3.1.
    #[gaeb(value = "52", only = "3.2..3.3-2021 3.4")]
    Calculation,
    /// 80, bill data for any purpose (Universelle LV-Daten), e.g. a catalogue of items
    /// (LV-Katalog); not in 3.1.
    #[gaeb(value = "80", only = "3.2..3.3-2021 3.4")]
    Catalogue,
    /// 81, description of works (Leistungsbeschreibung).
    #[gaeb(value = "81", only = "..3.3-2021 3.4")]
    TenderSpecification,
    /// 82, cost estimate (Kostenanschlag).
    #[gaeb(value = "82", only = "..3.3-2021 3.4")]
    CostEstimate,
    /// 83, request for bids, also called tender (Angebotsaufforderung).
    #[gaeb(value = "83", only = "..3.3-2021 3.4")]
    RequestForBids,
    /// 84, bid (Angebotsabgabe).
    #[gaeb(value = "84", only = "..3.3-2021 3.4")]
    Bid,
    /// 85, alternative bid (Nebenangebot).
    #[gaeb(value = "85", only = "..3.3-2021 3.4")]
    AlternativeBid,
    /// 86, contract award, also called order (Auftragserteilung).
    #[gaeb(value = "86", only = "..3.3-2021 3.4")]
    ContractAward,
    /// 83Z, request for bids on a time contract with given prices (Zeitvertragsarbeiten,
    /// Auf- und Abgebotsverfahren); not in 3.1.
    #[gaeb(value = "83Z", only = "3.2..3.3-2021 3.4")]
    TimeContractRequest,
    /// 84Z, bid on a time contract: a markup or markdown on the given prices; not in
    /// 3.1.
    #[gaeb(value = "84Z", only = "3.2..3.3-2021 3.4")]
    TimeContractBid,
    /// 86ZR, award of a time contract (Rahmenauftrag); not in 3.1.
    #[gaeb(value = "86ZR", only = "3.2..3.3-2021 3.4")]
    TimeContractAward,
    /// 86ZE, individual order under a time contract (Einzelauftrag); not in 3.1.
    #[gaeb(value = "86ZE", only = "3.2..3.3-2021 3.4")]
    TimeContractOrder,
    /// 87, order confirmation (Auftragsbestätigung); not in 3.1 edition
    /// 2007-11.
    #[gaeb(value = "87", only = "3.1-2009..3.3-2021 3.4")]
    OrderConfirmation,
    /// 89, invoice (Rechnung); not in 3.1.
    #[gaeb(value = "89", only = "3.2..3.3-2021 3.4")]
    Invoice,
    /// 89B, information that supplements an electronic invoice of another format,
    /// e.g. `XRechnung` (Rechnungsbegründende Unterlage); only since 3.3.
    #[gaeb(value = "89B", only = "3.3-2021 3.4")]
    InvoiceSupplement,
    /// 93, price inquiry of a trade business (Handel-Preisanfrage); not in 3.1
    /// edition 2009-12.
    #[gaeb(value = "93", only = "3.1-2007 3.2..3.3-2021 3.4")]
    PriceInquiry,
    /// 94, quotation of a wholesaler (Handel-Preisangebot); not in 3.1 edition
    /// 2009-12.
    #[gaeb(value = "94", only = "3.1-2007 3.2..3.3-2021 3.4")]
    PriceQuotation,
    /// 96, purchase order (Handel-Bestellung); not in 3.1 edition 2009-12.
    #[gaeb(value = "96", only = "3.1-2007 3.2..3.3-2021 3.4")]
    PurchaseOrder,
    /// 97, confirmation of a purchase order (Handel-Auftragsbestätigung); not in
    /// 3.1 edition 2009-12.
    #[gaeb(value = "97", only = "3.1-2007 3.2..3.3-2021 3.4")]
    PurchaseOrderConfirmation,
}

impl Phase {
    pub(crate) fn is_time_contract(self) -> bool {
        self.code().contains('Z')
    }

    /// Whether the client says with it what is ordered, or the contractor confirms it.
    pub(crate) fn is_order(self) -> bool {
        matches!(
            self,
            Self::ContractAward
                | Self::OrderConfirmation
                | Self::TimeContractAward
                | Self::TimeContractOrder
        )
    }

    pub(crate) fn is_invoice(self) -> bool {
        matches!(self, Self::Invoice | Self::InvoiceSupplement)
    }
}

/// A project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
#[gaeb(fields = "31: name id | 84: name id title communication")]
pub struct Project {
    /// Short name.
    #[gaeb(
        path = "31: RefPrjName | NamePrj",
        format = "3.1-2007 93 94 96 97: text 8 | 3.1-2007: text 20 | text 60",
        required = "3.1 | 84"
    )]
    pub name: Option<String>,
    /// Identifier.
    #[gaeb(path = "31: RefPrjID | PrjID", since = "3.3")]
    pub id: Option<String>,
    /// Title.
    #[gaeb(path = "LblPrj", format = "3.1-2007: text 60 | text 100")]
    pub title: Option<String>,
    /// Short description.
    #[gaeb(path = "Descrip", role = "formatted")]
    pub description: Option<Text>,
    /// Currency.
    #[gaeb(path = ".")]
    pub currency: Option<Currency>,
    /// Bidders may comment.
    #[gaeb(path = "BidCommPerm", forbidden = "89")]
    pub bid_comments_allowed: Option<YesNo>,
    /// Alternative bids are allowed.
    #[gaeb(path = "AlterBidPerm", forbidden = "3.2.. 85 89", values = "Yes")]
    pub alternative_bids_allowed: Option<YesNo>,
    /// Questions and answers of the parties.
    #[gaeb(path = "Communication", until = "3.1")]
    pub communication: Vec<Communication>,
    /// Additional texts.
    #[gaeb(path = "AddText")]
    pub additional_texts: Vec<AdditionalText>,
    /// Number of decimals of the unit prices, 2 or 3.
    #[gaeb(path = "UPFracDig", forbidden = "3.2.. 85", format = "range 2 3")]
    pub unit_price_decimals: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A question of one party and the answer of the other.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Communication {
    /// The question.
    #[gaeb(path = "Question", format = "text 80", required)]
    pub question: Option<String>,
    /// The answer.
    #[gaeb(path = "Response", format = "text 80")]
    pub response: Option<String>,
}

/// When and with which software a document was created.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Creation {
    /// Date, e.g. `2009-01-05`.
    #[gaeb(path = "Date", format = "date", required)]
    pub date: Option<String>,
    /// Time, e.g. `14:00:00`.
    #[gaeb(path = "Time", format = "time", required = "Z")]
    pub time: Option<String>,
    /// The program that created the document (Programmsystem).
    #[gaeb(path = "ProgSystem", format = "text 60", required = "Z")]
    pub software: Option<String>,
    /// The program that converted it to GAEB (Umsetzprogramm).
    #[gaeb(path = "ProgName", format = "text 60", required = "Z")]
    pub converter: Option<String>,
    /// `Available` if the program has a certificate for this GAEB version.
    #[gaeb(path = "Certific", values = "Available")]
    pub certificate: Option<String>,
}
