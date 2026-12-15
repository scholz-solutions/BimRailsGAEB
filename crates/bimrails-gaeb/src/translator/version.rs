use super::{
    Node, Projection, fields,
    shapes::{self, Edition},
};
use crate::Profile;
use std::sync::LazyLock;

/// A GAEB DA XML version. The release date and exchange phase select its XSD.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[non_exhaustive]
pub enum Version {
    /// DA XML 3.1.
    V31,
    /// DA XML 3.2.
    V32,
    /// DA XML 3.3.
    V33,
    /// DA XML 3.4.
    V34,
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
    /// Version as written in GAEBInfo/Version.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V31 => "3.1",
            Self::V32 => "3.2",
            Self::V33 => "3.3",
            Self::V34 => "3.4",
        }
    }

    /// Identify a supported version by its exact GAEB spelling.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::V31, Self::V32, Self::V33, Self::V34]
            .into_iter()
            .find(|v| v.as_str() == name)
    }

    // GAEB 3.1 §2.8.2.12 and 3.2 §4.6.14 permit difference bids.
    pub(super) fn permits_difference(self) -> bool {
        matches!(self, Self::V31 | Self::V32)
    }

    // GAEB 3.1 Order and 3.2 X86ZE use different releases from their source LVs.
    pub(super) fn target_date<'a>(self, from: &str, to: &str, date: &'a str) -> &'a str {
        match (self, from, to, date) {
            (Self::V31, "83", "93", "2009-12") => "2007-06",
            (Self::V32, "86", "86ZE", "2013-10") => "2014-03",
            _ => date,
        }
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
    pub(super) fn supports(self, month: &str) -> bool {
        // Only the 2007-06 XSD leaves tgVersDate unrestricted.
        CATALOG.editions.iter().any(|e| {
            e.profile == self
                && (e.date == month || (self.version == Version::V31 && e.date == "2007-06"))
        })
    }

    pub(super) fn read(self, root: Node<'_, '_>) -> Projection {
        let header = fields::child(root, "GAEBInfo");
        let text = header.and_then(|n| fields::text(n, "VersDate"));
        let edition = text
            .as_deref()
            .and_then(shapes::year_month)
            .and_then(|date| self.version.edition(self.phase, Some(date)))
            .or_else(|| self.version.edition(self.phase, Some("2007-06")))
            .or_else(|| self.version.edition(self.phase, None));
        Projection::read(root, self, edition)
    }
}
