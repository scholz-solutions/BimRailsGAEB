//! Version change: the central model written with the XSD of the target
//! version. What that XSD cannot hold is a loss; what it requires and the
//! model lacks is left open for the caller.

use super::Document;
use crate::generated::{central, schemas::Xsd};
use crate::{Diagnostic, Version};

/// Content the target XSD cannot hold.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Loss {
    /// The element or attribute, such as `/GAEB/Award/BoQ/BoQInfo/Name` or
    /// `/GAEB/Award/BoQ/@ID`.
    pub path: String,
    /// The position number of the enclosing bill position, if any.
    pub oz: Option<String>,
    /// Why the target cannot hold it.
    pub reason: String,
}

/// A translated document may still require input to satisfy its target XSD.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Conversion {
    /// Document in the requested edition.
    pub document: Document,
    /// Content of the source the target XSD cannot hold, in document order.
    pub losses: Vec<Loss>,
    /// Elements the target XSD requires and the source lacks.
    pub open: Vec<Diagnostic>,
}

impl Document {
    // A derived document is a new file: what stands around the source's
    // document element does not belong to it.
    pub(super) fn outside_losses(&self) -> impl Iterator<Item = Loss> + '_ {
        self.outside.targets().map(|target| Loss {
            path: "/GAEB".to_owned(),
            oz: None,
            reason: format!(
                "processing instruction <?{target}?> outside the document element belongs to the source file"
            ),
        })
    }
}

impl Document {
    /// Change version, choosing the most recent release of the original phase.
    ///
    /// # Errors
    /// The input must be identifiable and the target must support this phase.
    pub fn convert(&self, version: Version) -> Result<Conversion, crate::Error> {
        self.change_edition(version, None).map_err(Into::into)
    }

    /// Select a specific target `VersDate`, e.g. for returning to an older release.
    ///
    /// # Errors
    /// The input must be identifiable and the release must support this phase.
    pub fn convert_release(
        &self,
        version: Version,
        release: &str,
    ) -> Result<Conversion, crate::Error> {
        self.change_edition(version, Some(release))
            .map_err(Into::into)
    }

    fn change_edition(
        &self,
        version: Version,
        release: Option<&str>,
    ) -> Result<Conversion, Diagnostic> {
        let profile = self.identified()?;
        let model = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        let target = target(
            profile.family.as_str(),
            profile.phase.as_str(),
            version,
            release,
        )
        .ok_or_else(|| {
            Diagnostic::unlocated(
                "gaeb.unsupported",
                format!(
                    "X{} is unavailable in GAEB {version} ({})",
                    profile.phase.as_str(),
                    release.unwrap_or("latest")
                ),
            )
        })?;
        let mut model = model.clone();
        identify(&mut model, target);
        let mut to = crate::model::To::new(target);
        let mut w =
            crate::xml::Writer::around(target.namespace(), self.prefix.as_deref(), &self.outside);
        target.write(&model, &mut to, &mut w);
        let document = Document::read(w.finish().as_bytes());
        document.identified()?;
        let root = model.element().1.at();
        // The OZ of the position at or around a path of the source.
        let at = |path: &str| {
            let below = path
                .get(1..)?
                .find('/')
                .and_then(|i| path.get(i.saturating_add(1)..))?;
            self.place_found(root, below)?.1
        };
        let losses = to
            .lost
            .into_iter()
            .map(|lost| Loss {
                oz: at(&lost.path),
                path: lost.path,
                reason: lost.reason,
            })
            .collect();
        let open = to
            .missing
            .into_iter()
            .map(|missing| {
                let path = missing.path;
                let (parent, name) = path.rsplit_once('/').unwrap_or(("", &path));
                Diagnostic::at(
                    "gaeb.required",
                    format!("the target XSD requires {name} here"),
                    parent,
                    at(parent),
                )
            })
            .collect();
        Ok(Conversion {
            document,
            losses,
            open,
        })
    }
}

// The XSD of the phase in the target version: the named release, or else the
// latest one.
fn target(family: &str, phase: &str, version: Version, release: Option<&str>) -> Option<Xsd> {
    let candidates = Xsd::ALL.into_iter().filter(|x| {
        x.version() == version.as_str() && x.phases().contains(&phase) && x.family() == family
    });
    match release {
        Some(date) => candidates
            .filter(|x| x.date().is_none_or(|d| d == date))
            .max_by_key(|x| x.date().is_some()),
        None => candidates.max_by_key(|x| x.date()),
    }
}

// GAEBInfo/Version and VersDate name the target XSD.
fn identify(model: &mut central::Root, target: Xsd) {
    let info = match model {
        central::Root::GAEB(gaeb) => &mut gaeb.gaeb_info,
        central::Root::GAEBCost(cost) => &mut cost.gaeb_info,
    };
    let info = info.get_or_insert_default();
    info.version = Some(target.version().to_owned());
    if let Some(date) = target.date() {
        info.vers_date = Some(date.to_owned());
    }
}
