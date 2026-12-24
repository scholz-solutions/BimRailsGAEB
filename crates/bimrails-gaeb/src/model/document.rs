//! The document: exchange information and the award frame.

use bimrails_gaeb_derive::Gaeb;

use super::{
    AdditionalText, AwardInfo, BillOfQuantities, ContractParty, IndividualOrder, NamedAddress,
    Project, Site, WageChange,
};
use crate::Error;
use crate::fields::{Read, Write};
use crate::parts::Node;
use crate::rules::Cx;
use crate::xml::{Element, trim};

/// A GAEB DA XML document of an exchange phase of a bill of quantities.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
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
    #[gaeb(
        path = "Award/OWN",
        required = "3.2.. 86 87",
        forbidden = "84 | 3.2.. 85"
    )]
    pub owner: Option<ContractParty>,
    /// The parties that need the work (Bedarfsträger).
    #[gaeb(path = "Award/Requester", forbidden = "84 | 3.2.. 85")]
    pub requesters: Vec<NamedAddress>,
    /// The bidder or contractor (Bieter, Auftragnehmer).
    #[gaeb(
        path = "Award/CTR",
        required = "3.2.. 84 86 87",
        forbidden = "3.2.. 83"
    )]
    pub contractor: Option<ContractParty>,
    /// Construction sites and the places to notify about them.
    #[gaeb(path = "Award/.", forbidden = "84 | 3.2.. 85")]
    pub sites: Vec<Site>,
    /// Additional texts of the award.
    #[gaeb(path = "Award/AddText", forbidden = "84")]
    pub award_texts: Vec<AdditionalText>,
    /// The bill of quantities.
    #[gaeb(path = "Award/BoQ", required = "3.1 | 84")]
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

/// Version and edition of the GAEB DA XML standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Version {
    /// 3.1, edition 2007-11 (any `VersDate` other than 2009-12).
    V3_1_2007,
    /// 3.1, edition 2009-12; also read for version 3.0.
    V3_1_2009,
    /// 3.2, edition 2013-10.
    V3_2,
    /// 3.3, edition 2021-05.
    V3_3,
    /// 3.4, edition 2026-09.
    V3_4,
}

impl Version {
    /// The version number as written, e.g. `3.1`.
    #[must_use]
    pub fn number(self) -> &'static str {
        match self {
            Self::V3_1_2007 | Self::V3_1_2009 => "3.1",
            Self::V3_2 => "3.2",
            Self::V3_3 => "3.3",
            Self::V3_4 => "3.4",
        }
    }

    /// The edition written as `VersDate`.
    #[must_use]
    pub fn edition(self) -> &'static str {
        match self {
            Self::V3_1_2007 => "2007-11",
            Self::V3_1_2009 => "2009-12",
            Self::V3_2 => "2013-10",
            Self::V3_3 => "2021-05",
            Self::V3_4 => "2026-09",
        }
    }

    /// The namespace of a document of this version and phase.
    pub(crate) fn namespace(self, phase: &str) -> String {
        match self {
            Self::V3_1_2007 | Self::V3_1_2009 => "http://www.gaeb.de/GAEB_DA_XML/200407".to_owned(),
            _ => format!("http://www.gaeb.de/GAEB_DA_XML/DA{phase}/{}", self.number()),
        }
    }

    /// The version of the document with this root element. The edition of 3.1
    /// follows from `Version` and `VersDate` together.
    pub(crate) fn of(root: &Element) -> Result<Self, Error> {
        let info = root.elements().find(|e| e.name == "GAEBInfo");
        let text = |name| {
            let found = info.and_then(|info| info.elements().find(|e| e.name == name));
            found.map_or_else(String::new, |e| trim(&e.text).to_owned())
        };
        match (&*text("Version"), &*text("VersDate")) {
            ("3.0", _) | ("3.1", "2009-12") => Ok(Self::V3_1_2009),
            ("3.1", _) => Ok(Self::V3_1_2007),
            ("3.2", _) => Ok(Self::V3_2),
            ("3.3", _) => Ok(Self::V3_3),
            ("3.4", _) => Ok(Self::V3_4),
            ("", _) => Err(Error::Missing("GAEBInfo/Version".to_owned())),
            (other, _) => Err(Error::InvalidValue(other.to_owned())),
        }
    }
}

/// The version is known before the fields are read, for they depend on it.
impl Read for Version {
    fn read(_: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        Ok(cx.version)
    }
}

impl Write for Version {
    fn write(&self, element: &mut Element, _: &Cx<'_>) -> Result<(), Error> {
        for (name, text) in [("Version", self.number()), ("VersDate", self.edition())] {
            let mut child = Element::new(name);
            text.clone_into(&mut child.text);
            element.children.push(child);
        }
        Ok(())
    }
}

/// The version of a document may be any.
impl Node for Version {}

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

/// When and with which software a document was created.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct Creation {
    /// Date, e.g. `2009-01-05`.
    #[gaeb(path = "Date", required, format = "date")]
    pub date: Option<String>,
    /// Time, e.g. `14:00:00`.
    #[gaeb(path = "Time", format = "time")]
    pub time: Option<String>,
    /// Programmsystem.
    #[gaeb(path = "ProgSystem", max_len = "60")]
    pub software: Option<String>,
    /// Umsetzprogramm.
    #[gaeb(path = "ProgName", max_len = "60")]
    pub converter: Option<String>,
    /// `Available` if there is a certificate for the used GAEB version.
    #[gaeb(path = "Certific", values = "Available")]
    pub certificate: Option<String>,
}
