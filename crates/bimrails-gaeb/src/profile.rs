//! Supported GAEB identities: version, exchange phase, namespace and document family.
//! The table of supported profiles is [`crate::profiles`], read from the
//! generated XSD catalog; this module looks entries up in it.

use crate::{Version, generated::schemas::Xsd, profiles, rules::RuleContext};
use std::sync::LazyLock;

/// A phase declared by at least one supported GAEB schema.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Phase(pub(crate) &'static str);

impl Phase {
    pub(crate) const X31: Self = Self("31");
    pub(crate) const X50_2: Self = Self("50.2");
    pub(crate) const X51_2: Self = Self("51.2");
    pub(crate) const X52: Self = Self("52");
    pub(crate) const X80: Self = Self("80");
    pub(crate) const X81: Self = Self("81");
    pub(crate) const X82: Self = Self("82");
    pub(crate) const X83: Self = Self("83");
    pub(crate) const X84: Self = Self("84");
    pub(crate) const X85: Self = Self("85");
    pub(crate) const X86: Self = Self("86");
    pub(crate) const X87: Self = Self("87");
    pub(crate) const X89: Self = Self("89");
    pub(crate) const X89B: Self = Self("89B");
    pub(crate) const X83Z: Self = Self("83Z");
    pub(crate) const X84Z: Self = Self("84Z");
    pub(crate) const X86ZR: Self = Self("86ZR");
    pub(crate) const X86ZE: Self = Self("86ZE");
    pub(crate) const X93: Self = Self("93");
    pub(crate) const X94: Self = Self("94");
    pub(crate) const X96: Self = Self("96");
    pub(crate) const X97: Self = Self("97");

    /// Resolve a DP code without the X prefix.
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        profiles()
            .iter()
            .find(|p| p.phase.0 == code)
            .map(|p| p.phase)
    }

    /// Whether the XSD declares this phase.
    pub(crate) fn of(self, xsd: Xsd) -> bool {
        xsd.phases().contains(&self.0)
    }

    /// The DP code in the schema.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl std::fmt::Display for Phase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::str::FromStr for Phase {
    type Err = crate::Error;

    /// Parse a DP code without the X prefix, such as `83` or `86ZR`.
    ///
    /// # Errors
    /// Rejects a code that no supported schema declares with
    /// `gaeb.unsupported`, without a location.
    fn from_str(code: &str) -> Result<Self, Self::Err> {
        Self::parse(code).ok_or_else(|| {
            crate::Diagnostic::unlocated(
                "gaeb.unsupported",
                format!("unsupported exchange phase {code:?}"),
            )
            .into()
        })
    }
}

/// Document family selected by the GAEB entry schema.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Family {
    /// See [`crate::central::Award`].
    Award,
    /// See [`crate::central::Invoice`].
    Invoice,
    /// See [`crate::central::Order`].
    Order,
    /// See [`crate::central::QtyDetermination`].
    QtyDeterm,
    /// See [`crate::central::ElementalCosting`].
    ElementalCosting,
}

impl Family {
    /// Direct child of the GAEB root.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Award => "Award",
            Self::Invoice => "Invoice",
            Self::Order => "Order",
            Self::QtyDeterm => "QtyDeterm",
            Self::ElementalCosting => "ElementalCosting",
        }
    }

    pub(crate) fn parse(tag: &str) -> Option<Self> {
        [
            Self::Award,
            Self::Invoice,
            Self::Order,
            Self::QtyDeterm,
            Self::ElementalCosting,
        ]
        .into_iter()
        .find(|f| f.as_str() == tag)
    }
}

/// An identity from the GAEB entry schemas (targetNamespace, tgGAEB and DP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Profile {
    /// DA XML version, such as "3.3".
    pub version: Version,
    /// Exchange phase without the X prefix, e.g. "86ZR".
    pub phase: Phase,
    /// Exact namespace URI, including legacy shared namespaces.
    pub namespace: &'static str,
    /// Direct child of GAEB containing the phase.
    pub family: Family,
}

impl Profile {
    /// The supported profile for a version and phase. Each pair has at most one.
    #[must_use]
    pub fn find(version: Version, phase: Phase) -> Option<Self> {
        profiles()
            .iter()
            .find(|p| p.version == version && p.phase == phase)
            .copied()
    }
}

// Each phase of each XSD, once, by version and phase.
static PROFILES: LazyLock<Vec<Profile>> = LazyLock::new(|| {
    let mut profiles: Vec<Profile> = Xsd::ALL
        .into_iter()
        .flat_map(|x| {
            x.phases().iter().filter_map(move |&phase| {
                Some(Profile {
                    version: Version::parse(x.version())?,
                    phase: Phase(phase),
                    namespace: x.namespace(),
                    family: Family::parse(x.family())?,
                })
            })
        })
        .collect();
    profiles.sort_by_key(|p| (p.version, p.phase));
    profiles.dedup();
    profiles
});

pub(crate) fn catalog() -> &'static [Profile] {
    &PROFILES
}

impl Profile {
    pub(crate) fn rules(self) -> RuleContext {
        RuleContext::new(self.phase, self.version)
    }

    // Whether an XSD of this profile names the release month; an XSD
    // without a date (only GAEB 3.1 2007-06) leaves tgVersDate open.
    pub(crate) fn supports(self, month: &str) -> bool {
        Xsd::ALL.into_iter().any(|x| {
            x.version() == self.version.as_str()
                && x.namespace() == self.namespace
                && x.family() == self.family.as_str()
                && self.phase.of(x)
                && x.date().is_none_or(|d| d == month)
        })
    }
}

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

impl Version {
    pub(crate) const fn translator(self) -> &'static Translator {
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
}

// What GAEB 3.1 to 3.4 express differently beyond their XSDs.
pub(crate) struct Translator {
    code: &'static str,
    pub(crate) order: OrderNames,
    pub(crate) bill: BillFormat,
    pub(crate) discount: (usize, usize),
    pub(crate) difference_bids: bool,
    // GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2: an export names its own
    // program and must not copy GAEBInfo from the imported document.
    pub(crate) own_header: bool,
    pub(crate) optional_phase: Option<Phase>,
}

pub(crate) struct BillFormat {
    pub(crate) bid: BidFormat,
    pub(crate) supplements: bool,
}

pub(crate) struct BidFormat {
    pub(crate) optional_remarks: bool,
    pub(crate) general_markup: bool,
}

// Order tgOrder, tgOrderItem, tgRefItems. The 3.1 spellings are intentional.
pub(crate) struct OrderNames {
    pub(crate) untyped_factor: bool,
}

const XML31: Translator = Translator {
    code: "3.1",
    order: OrderNames {
        untyped_factor: true,
    },
    bill: BillFormat {
        bid: BidFormat {
            optional_remarks: true,
            general_markup: true,
        },
        supplements: false,
    },
    discount: (5, 2),
    // GAEB 3.1 §2.8.2.12 and 3.2 §4.6.14.
    difference_bids: true,
    own_header: false,
    optional_phase: None,
};

const XML32: Translator = Translator {
    code: "3.2",
    order: OrderNames {
        untyped_factor: false,
    },
    bill: BillFormat {
        bid: BidFormat {
            optional_remarks: false,
            general_markup: false,
        },
        supplements: true,
    },
    discount: (9, 6),
    difference_bids: true,
    own_header: true,
    // GAEB_DA_XML_89_3.2_2013-10.xsd, tgGAEB/Invoice minOccurs=0.
    optional_phase: Some(Phase::X89),
};

const XML33: Translator = Translator {
    code: "3.3",
    difference_bids: false,
    optional_phase: None,
    ..XML32
};
const XML34: Translator = Translator {
    code: "3.4",
    bill: BillFormat { ..XML33.bill },
    ..XML33
};

#[cfg(test)]
mod tests {
    use super::Phase;

    #[test]
    fn constants_name_phases_of_the_schemas() {
        for phase in [
            Phase::X31,
            Phase::X50_2,
            Phase::X51_2,
            Phase::X52,
            Phase::X80,
            Phase::X81,
            Phase::X82,
            Phase::X83,
            Phase::X84,
            Phase::X85,
            Phase::X86,
            Phase::X87,
            Phase::X89,
            Phase::X89B,
            Phase::X83Z,
            Phase::X84Z,
            Phase::X86ZR,
            Phase::X86ZE,
            Phase::X93,
            Phase::X94,
            Phase::X96,
            Phase::X97,
        ] {
            assert_eq!(Phase::parse(phase.as_str()), Some(phase));
        }
    }
}
