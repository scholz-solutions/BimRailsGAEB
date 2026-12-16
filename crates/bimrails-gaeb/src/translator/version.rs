//! Per-version `Translator` settings for what GAEB 3.1 to 3.4 express differently.
//! Element membership comes from `shapes.tsv`, and `Version` looks up its editions there.

use super::{
    Node, Projection, fields,
    shapes::{self, Edition},
};
use crate::{Profile, Version, rules::RuleContext};
use std::sync::LazyLock;

impl AsRef<str> for Version {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Version {
    type Err = crate::Error;

    /// Parse the exact GAEBInfo/Version spelling, such as `3.3`.
    ///
    /// # Errors
    /// Rejects any other text with `gaeb.unsupported`, without a location.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::parse(name).ok_or_else(|| {
            crate::Diagnostic::unlocated(
                "gaeb.unsupported",
                format!(
                    "unsupported GAEB version {name:?}, expected one of {}",
                    Self::ALL.map(Self::as_str).join(", ")
                ),
            )
            .into()
        })
    }
}

struct Catalog {
    editions: Vec<Edition>,
    profiles: Vec<Profile>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let editions: Vec<_> = shapes::editions().collect();
    let mut profiles: Vec<_> = editions.iter().map(|e| e.profile).collect();
    profiles.dedup();
    Catalog { editions, profiles }
});

pub(crate) fn profiles() -> &'static [Profile] {
    &CATALOG.profiles
}

impl Version {
    pub(super) const fn translator(self) -> &'static Translator {
        match self {
            Self::V31 => &XML31,
            Self::V32 => &XML32,
            Self::V33 => &XML33,
            Self::V34 => &XML34,
        }
    }

    /// Version as written in GAEBInfo/Version.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.translator().code
    }

    /// Identify a supported version by its exact GAEB spelling.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == name)
    }

    pub(super) fn edition(self, phase: &str, date: Option<&str>) -> Option<Edition> {
        CATALOG
            .editions
            .iter()
            .copied()
            .filter(|e| {
                e.profile.version == self
                    && e.profile.phase == phase
                    && date.is_none_or(|d| d == e.date)
            })
            .max_by_key(|e| e.date)
    }
}

impl Profile {
    pub(crate) fn rules(self) -> RuleContext {
        RuleContext::new(self.phase.as_str(), self.version)
    }

    pub(super) fn supports(self, month: &str) -> bool {
        // Only the 2007-06 XSD leaves tgVersDate unrestricted.
        CATALOG.editions.iter().any(|e| {
            e.profile == self
                && (e.date == month || (Some(e.date) == self.version.translator().unrestricted))
        })
    }
}

// Each release family has one reader/writer. The entry schemas supply the
// layout. These are the differences not expressed by element membership.
pub(super) struct Translator {
    code: &'static str,
    pub(super) order: OrderNames,
    pub(super) bill: BillFormat,
    pub(super) discount: (usize, usize),
    pub(super) difference_bids: bool,
    // GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2: an export names its own
    // program and must not copy GAEBInfo from the imported document.
    pub(super) own_header: bool,
    unrestricted: Option<&'static str>,
    pub(super) optional_phase: Option<&'static str>,
    release_change: Option<(&'static str, &'static str, &'static str, &'static str)>,
}

pub(super) struct BillFormat {
    pub(super) bid: BidFormat,
    pub(super) quantity: FreeQuantity,
    pub(super) supplements: bool,
    pub(super) indicators: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FreeQuantity {
    // GAEB 3.1 tgSubDescr: QtySpec or QtyTBD.
    Choice,
    // GAEB 3.2–3.4 tgSubDescr: separate QtySpec and QtyTBD.
    Separate,
}

pub(super) struct BidFormat {
    pub(super) optional_remarks: bool,
    pub(super) general_markup: bool,
    pub(super) empty_groups: bool,
}

// Order tgOrder, tgOrderItem, tgRefItems. The 3.1 spellings are intentional.
pub(super) struct OrderNames {
    pub(super) currency: CurrencyFormat,
    pub(super) untyped_factor: bool,
    pub(super) info: &'static str,
    pub(super) article: &'static str,
    pub(super) number: &'static str,
    pub(super) sub_number: &'static str,
}

const XML31: Translator = Translator {
    code: "3.1",
    order: OrderNames {
        currency: CurrencyFormat::IsoOnly,
        untyped_factor: true,
        info: "CostumerInfo",
        article: "CustumerArtNo",
        number: "Costumer",
        sub_number: "CostumerSubNo",
    },
    bill: BillFormat {
        bid: BidFormat {
            optional_remarks: true,
            general_markup: true,
            empty_groups: false,
        },
        quantity: FreeQuantity::Choice,
        supplements: false,
        indicators: false,
    },
    discount: (5, 2),
    // GAEB 3.1 §2.8.2.12 and 3.2 §4.6.14.
    difference_bids: true,
    own_header: false,
    unrestricted: Some("2007-06"),
    optional_phase: None,
    release_change: Some(("83", "93", "2009-12", "2007-06")),
};

const XML32: Translator = Translator {
    code: "3.2",
    order: OrderNames {
        currency: CurrencyFormat::WithLabel,
        untyped_factor: false,
        info: "CustomerInfo",
        article: "CustomerArtNo",
        number: "Customer",
        sub_number: "CustomerSubNo",
    },
    bill: BillFormat {
        bid: BidFormat {
            optional_remarks: false,
            general_markup: false,
            empty_groups: true,
        },
        quantity: FreeQuantity::Separate,
        supplements: true,
        indicators: false,
    },
    discount: (9, 6),
    difference_bids: true,
    own_header: true,
    unrestricted: None,
    // GAEB_DA_XML_89_3.2_2013-10.xsd, tgGAEB/Invoice minOccurs=0.
    optional_phase: Some("89"),
    release_change: Some(("86", "86ZE", "2013-10", "2014-03")),
};

const XML33: Translator = Translator {
    code: "3.3",
    difference_bids: false,
    optional_phase: None,
    release_change: None,
    ..XML32
};
const XML34: Translator = Translator {
    code: "3.4",
    bill: BillFormat {
        indicators: true,
        ..XML33.bill
    },
    ..XML33
};

impl Translator {
    pub(super) fn target_date<'a>(&self, from: &str, to: &str, date: &'a str) -> &'a str {
        self.release_change
            .filter(|&(a, b, d, _)| (a, b, d) == (from, to, date))
            .map_or(date, |(_, _, _, d)| d)
    }

    pub(super) fn read(&self, root: Node<'_, '_>, profile: Profile) -> Projection {
        let header = fields::child(root, "GAEBInfo");
        let text = header.and_then(|n| fields::text(n, "VersDate"));
        let find = |date| profile.version.edition(profile.phase.as_str(), date);
        let edition = text
            .as_deref()
            .and_then(shapes::year_month)
            .and_then(|date| find(Some(date)))
            .or_else(|| find(self.unrestricted))
            .or_else(|| find(None));
        Projection::read(root, profile, edition)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CurrencyFormat {
    IsoOnly,
    WithLabel,
}

impl OrderNames {
    pub(super) fn identify(&self, name: &str) -> Option<crate::order::CustomerField> {
        use crate::order::CustomerField::{Article, Info, Number, SubNumber};
        [Info, Article, Number, SubNumber]
            .into_iter()
            .find(|&field| self.tag(field) == name)
    }
    pub(super) fn tag(&self, field: crate::order::CustomerField) -> &'static str {
        use crate::order::CustomerField::{Article, Info, Number, SubNumber};
        match field {
            Info => self.info,
            Article => self.article,
            Number => self.number,
            SubNumber => self.sub_number,
        }
    }
}
