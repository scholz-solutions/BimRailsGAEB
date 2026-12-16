//! Supported GAEB identities: version, exchange phase, namespace and document family.
//! The table of supported profiles is [`crate::profiles`]; this module looks entries up in it.

use crate::{Version, profiles};

/// A phase declared by at least one supported GAEB schema.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Phase(pub(crate) &'static str);

impl Phase {
    /// Resolve a DP code without the X prefix.
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        profiles().iter().find(|p| p.phase == code).map(|p| p.phase)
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

impl PartialEq<&str> for Phase {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

/// Document family selected by the GAEB entry schema.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Family {
    /// See [`crate::Award`].
    Award,
    /// See [`crate::Invoice`].
    Invoice,
    /// See [`crate::Order`].
    Order,
    /// See [`crate::QtyDeterm`].
    QtyDeterm,
    /// See [`crate::ElementalCosting`].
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
