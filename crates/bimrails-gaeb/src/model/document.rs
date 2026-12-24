//! The document: exchange information, the project and the award frame.

use bimrails_gaeb_derive::Gaeb;

use super::{
    AdditionalText, AwardInfo, BillOfQuantities, CatalogueAssignment, ContractParty, Currency,
    IndividualOrder, NamedAddress, Site, Text, WageChange, YesNo,
};
use crate::node::{self, Part};

/// A GAEB DA XML document of an exchange phase of a bill of quantities.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
#[gaeb(
    root = "GAEB",
    namespace = "3.1: http://www.gaeb.de/GAEB_DA_XML/200407 | http://www.gaeb.de/GAEB_DA_XML/DA{phase}/{version}"
)]
pub struct Document {
    /// Version of the GAEB DA XML standard.
    #[gaeb(path = "GAEBInfo/.")]
    pub version: Version,
    /// Creation date, time and software.
    #[gaeb(path = "GAEBInfo/.")]
    pub creation: Creation,
    /// The project.
    #[gaeb(path = "PrjInfo")]
    pub project: Option<Project>,
    /// Exchange phase.
    #[gaeb(path = "Award/DP")]
    pub phase: Phase,
    /// Information about the award.
    #[gaeb(path = "Award/AwardInfo")]
    pub award: Option<AwardInfo>,
    /// Information about an individual order of a master agreement.
    #[gaeb(
        path = "Award/IndivAgrInfo",
        since = "3.2",
        forbidden = "80 83 84 85 86 87"
    )]
    pub individual_order: Option<IndividualOrder>,
    /// The client (Auftraggeber).
    #[gaeb(path = "Award/OWN", forbidden = "84 | 3.2.. 85")]
    pub owner: Option<ContractParty>,
    /// The parties that need the work (Bedarfsträger).
    #[gaeb(path = "Award/Requester", forbidden = "84 | 3.2.. 85")]
    pub requesters: Vec<NamedAddress>,
    /// The bidder or contractor (Bieter, Auftragnehmer).
    #[gaeb(path = "Award/CTR", forbidden = "3.2.. 83")]
    pub contractor: Option<ContractParty>,
    /// Construction sites and the places to notify about them.
    #[gaeb(path = "Award/.", forbidden = "84 | 3.2.. 85")]
    pub sites: Vec<Site>,
    /// Additional texts of the award.
    #[gaeb(path = "Award/AddText", forbidden = "84")]
    pub award_texts: Vec<AdditionalText>,
    /// The bill of quantities.
    #[gaeb(path = "Award/BoQ")]
    pub bill_of_quantities: Option<BillOfQuantities>,
    /// A change of the wages and the prices it applies to.
    #[gaeb(path = "Award/WgChange")]
    pub wage_change: Option<WageChange>,
    /// Additional texts of the document.
    #[gaeb(path = "AddText", forbidden = "84")]
    pub additional_texts: Vec<AdditionalText>,
    /// Whether white space in the document's texts is kept (`preserve`) or
    /// not (`default`); without it, it is kept in 3.1.
    #[gaeb(path = "@xml:space", until = "3.1", values = "default preserve")]
    pub white_space: Option<String>,
}

impl Document {
    /// Changes every value of one type, wherever it is in the document: the
    /// type of the parameter says which. Values within others come first.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::{Document, Item};
    ///
    /// fn remove_prices(document: &mut Document) {
    ///     document.edit(|item: &mut Item| item.price = None);
    /// }
    /// ```
    pub fn edit<T: Part>(&mut self, mut change: impl FnMut(&mut T)) {
        node::edit(self, &mut change);
    }

    /// All values of one type, wherever they are in the document.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::{Document, Item};
    ///
    /// fn items_without_price(document: &Document) -> usize {
    ///     let items = document.find::<Item>().into_iter();
    ///     items.filter(|item| item.price.is_none()).count()
    /// }
    /// ```
    #[must_use]
    pub fn find<T: Part>(&self) -> Vec<&T> {
        node::find(self)
    }
}

/// Version and edition of the GAEB DA XML standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Gaeb)]
#[gaeb(elements = "Version VersDate")]
pub enum Version {
    /// 3.1, edition 2007-11 (any other than 2009-12).
    #[gaeb(texts = "3.1 2007-11")]
    V3_1_2007,
    /// 3.1, edition 2009-12; also read for version 3.0.
    #[gaeb(texts = "3.1 2009-12", alias = "3.0")]
    V3_1_2009,
    /// 3.2, edition 2013-10.
    #[gaeb(texts = "3.2 2013-10")]
    V3_2,
    /// 3.3, edition 2021-05.
    #[gaeb(texts = "3.3 2021-05")]
    V3_3,
    /// 3.4, edition 2026-09.
    #[gaeb(texts = "3.4 2026-09")]
    V3_4,
}

impl Version {
    /// The version number, e.g. `3.1`.
    #[must_use]
    pub fn number(self) -> &'static str {
        self.parts().0
    }

    /// The edition, e.g. `2009-12`.
    #[must_use]
    pub fn edition(self) -> &'static str {
        self.parts().1
    }

    fn parts(self) -> (&'static str, &'static str) {
        self.code().split_once(' ').unwrap_or_default()
    }
}

/// Exchange phase of a bill of quantities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Gaeb)]
pub enum Phase {
    /// 80 LV-Katalog; not in 3.1.
    #[gaeb(value = "80", since = "3.2")]
    Catalogue,
    /// 81 Leistungsbeschreibung
    #[gaeb(value = "81")]
    TenderSpecification,
    /// 82 Kostenanschlag
    #[gaeb(value = "82")]
    CostEstimate,
    /// 83 Angebotsaufforderung
    #[gaeb(value = "83")]
    RequestForBids,
    /// 84 Angebotsabgabe
    #[gaeb(value = "84")]
    Bid,
    /// 85 Nebenangebot
    #[gaeb(value = "85")]
    AlternativeBid,
    /// 86 Auftragserteilung
    #[gaeb(value = "86")]
    ContractAward,
    /// 87 Auftragsbestätigung; not in 3.1 edition 2007-11.
    #[gaeb(value = "87", since = "3.1-2009")]
    OrderConfirmation,
}

/// A project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Project {
    /// Short name.
    #[gaeb(path = "NamePrj")]
    pub name: Option<String>,
    /// Identifier.
    #[gaeb(path = "PrjID", since = "3.3")]
    pub id: Option<String>,
    /// Title.
    #[gaeb(path = "LblPrj")]
    pub title: Option<String>,
    /// Short description.
    #[gaeb(path = "Descrip", forbidden = "84", role = "formatted")]
    pub description: Option<Text>,
    /// Currency.
    #[gaeb(path = ".", forbidden = "84")]
    pub currency: Option<Currency>,
    /// Bidders may comment.
    #[gaeb(path = "BidCommPerm", forbidden = "84")]
    pub bid_comments_allowed: Option<YesNo>,
    /// Alternative bids are allowed.
    #[gaeb(path = "AlterBidPerm", forbidden = "84 | 3.2.. 85", values = "Yes")]
    pub alternative_bids_allowed: Option<YesNo>,
    /// Questions and answers of the parties.
    #[gaeb(path = "Communication", until = "3.1")]
    pub communication: Vec<Communication>,
    /// Additional texts.
    #[gaeb(path = "AddText", forbidden = "84")]
    pub additional_texts: Vec<AdditionalText>,
    /// Unit prices are given with 2 or 3 decimals.
    #[gaeb(path = "UPFracDig", forbidden = "84 | 3.2.. 85")]
    pub unit_price_decimals: Option<String>,
    /// Assignments to catalogues.
    #[gaeb(path = "CtlgAssign", since = "3.3", forbidden = "84")]
    pub catalogue_assignments: Vec<CatalogueAssignment>,
}

/// A question of one party and the answer of the other.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Communication {
    /// The question.
    #[gaeb(path = "Question")]
    pub question: Option<String>,
    /// The answer.
    #[gaeb(path = "Response")]
    pub response: Option<String>,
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
    /// `Available` if there is a certificate for the used GAEB version.
    #[gaeb(path = "Certific", values = "Available")]
    pub certificate: Option<String>,
}
