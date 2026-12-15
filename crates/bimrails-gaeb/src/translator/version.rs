use super::{
    Node, Projection, fields,
    shapes::{self, Edition},
};
use crate::Profile;
use std::{collections::BTreeMap, sync::LazyLock};

// A release changes the active XSD, not the document family. The 3.1
// general and restricted X84 schemas share a namespace and a release.
#[derive(Default)]
pub(super) struct Translator {
    editions: Vec<Edition>,
}

struct Catalog {
    versions: BTreeMap<&'static str, Translator>,
    profiles: Vec<Profile>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let mut versions = BTreeMap::<_, Translator>::new();
    let mut profiles = Vec::new();
    for entry in shapes::editions() {
        profiles.push(entry.profile);
        versions
            .entry(entry.profile.version)
            .or_default()
            .editions
            .push(entry);
    }
    // The generator orders releases by version, phase and date.
    profiles.dedup();
    Catalog { versions, profiles }
});

pub(crate) fn profiles() -> &'static [Profile] {
    &CATALOG.profiles
}

impl Translator {
    pub(super) fn find(version: &str) -> Option<&'static Self> {
        CATALOG.versions.get(version)
    }

    pub(super) fn edition(&self, phase: &str, date: Option<&str>) -> Option<Edition> {
        self.editions
            .iter()
            .copied()
            .filter(|e| e.profile.phase == phase && date.is_none_or(|d| d == e.date))
            .max_by_key(|e| e.date)
    }

    pub(super) fn supports(&self, profile: Profile, month: &str) -> bool {
        // Only the 2007-06 XSD leaves tgVersDate unrestricted.
        self.editions.iter().any(|e| {
            e.profile == profile
                && (e.date == month || (profile.version == "3.1" && e.date == "2007-06"))
        })
    }

    pub(super) fn read(&self, root: Node<'_, '_>, profile: Profile) -> Projection {
        let header = fields::child(root, "GAEBInfo");
        let text = header.and_then(|n| fields::text(n, "VersDate"));
        let edition = text
            .as_deref()
            .and_then(shapes::year_month)
            .and_then(|date| self.edition(profile.phase, Some(date)))
            .or_else(|| self.edition(profile.phase, Some("2007-06")))
            .or_else(|| self.edition(profile.phase, None));
        Projection::read(root, profile, edition)
    }
}
