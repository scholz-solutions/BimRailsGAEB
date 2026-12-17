//! A central model written with an XSD, and the document it then is.
//!
//! Writing leaves the model as the XSD holds it and notes where each element
//! is in the text. The document is built from both. Only where the model
//! does not show what a reader of the text finds is the text read.

use std::sync::Arc;

use super::{Document, Field, Projection, Source};
use crate::generated::{central, schemas::Xsd};
use crate::model::{self, To};
use crate::xml::{Outside, Record, UNFIT_CHILDREN, Writer};
use crate::{Decimal, Profile};

/// A model written with an XSD.
pub(crate) struct Written {
    /// What the XSD could not hold, what it requires and what its facets
    /// do not admit.
    pub(crate) to: To,
    xsd: Xsd,
    model: central::Root,
    text: String,
    record: Option<Box<Record>>,
    prefix: Option<Arc<str>>,
    outside: Arc<Outside>,
}

// The elements the XSDs declare as decimals, by the element around them.
fn decimal(parent: &str, name: &str) -> bool {
    central::DECIMALS.binary_search(&(parent, name)).is_ok()
}

impl Written {
    /// Write the model with the XSD, under the prefix and between the
    /// processing instructions of a document.
    pub(crate) fn new(
        xsd: Xsd,
        mut model: central::Root,
        prefix: Option<&Arc<str>>,
        outside: &Arc<Outside>,
    ) -> Self {
        let mut to = To::settling(xsd);
        let mut w = Writer::around(xsd.namespace(), prefix.map(AsRef::as_ref), outside)
            .recording(Record::new(decimal));
        xsd.write(&mut model, &mut to, &mut w);
        let (text, record) = w.finish_recorded();
        Self {
            to,
            xsd,
            model,
            text,
            record,
            prefix: prefix.cloned(),
            outside: Arc::clone(outside),
        }
    }

    /// The document that was written, and what writing reported.
    pub(crate) fn document(self) -> (Document, To) {
        let Self {
            to,
            xsd,
            model,
            text,
            record,
            prefix,
            outside,
        } = self;
        let direct = record
            .filter(|record| !to.must_read && !record.must_read)
            .and_then(|record| Parts::of(xsd, &model, &text, *record, &to.unfit));
        let document = match direct {
            Some(parts) => parts.document(xsd, model, text, prefix, outside),
            None => Document::read(text.as_bytes()),
        };
        (document, to)
    }
}

// What a document holds besides its model and its text.
struct Parts {
    profile: Profile,
    locations: crate::locations::Locations,
    decimals: Vec<Field>,
    content: Projection,
    // The parts that do not fit the XSD.
    warnings: Vec<crate::Diagnostic>,
}

impl Parts {
    // None if a reader of the text would not find this model with this XSD.
    fn of(
        xsd: Xsd,
        model: &central::Root,
        text: &str,
        record: Record,
        unfit: &[usize],
    ) -> Option<Self> {
        let profile = identity(model, xsd)?;
        let (_, root) = model.element();
        let header = model::child(root, "GAEBInfo")?;
        // A reader takes the XSD of the profile that the text fits best.
        let pool = super::pool(profile, model::text(header, "VersDate"));
        if pool.first() != Some(&xsd) || (pool.len() > 1 && !unfit.is_empty()) {
            return None;
        }
        let requested = super::requested_fraction(
            model::child(root, "PrjInfo").and_then(|info| model::text(info, "UPFracDig")),
        );
        // GAEB_DA_XML_Order.xsd 3.1 leaves the type of Multiplicator open.
        let untyped = profile.version.translator().order.untyped_factor;
        let mut widths = Vec::new();
        let mut decimals = Vec::with_capacity(record.leaves.len());
        for leaf in &record.leaves {
            let lexical = text.get(leaf.text.clone())?;
            if lexical.contains('&')
                || (untyped && leaf.name == "Multiplicator")
                || Decimal::parse(lexical).is_none()
            {
                return None;
            }
            let field = Field {
                name: leaf.name,
                offset: leaf.start,
                number: Decimal::parse(lexical)?,
            };
            super::note_widths(leaf.parent, &field, requested, &mut widths);
            decimals.push(field);
        }
        let locations = record.index.finish();
        let mut content = Projection::read(Some(model), Source(&locations), profile);
        content.observations.widths = widths;
        let warnings = crate::locations::place(
            &locations,
            unfit
                .iter()
                .map(|&start| (start, "xsd.unfit", UNFIT_CHILDREN.to_owned())),
        );
        Some(Self {
            profile,
            locations,
            decimals,
            content,
            warnings,
        })
    }

    fn document(
        self,
        xsd: Xsd,
        model: central::Root,
        text: String,
        prefix: Option<Arc<str>>,
        outside: Arc<Outside>,
    ) -> Document {
        let bytes: Arc<[u8]> = text.into_bytes().into();
        let mut warnings = super::outside_warnings(&outside, "GAEB");
        warnings.extend(self.warnings);
        Document {
            source: Arc::clone(&bytes),
            written: bytes,
            xsd: Some(xsd),
            root: Some(Arc::new(model)),
            prefix,
            profile: Some(self.profile),
            warnings,
            outside,
            diagnostics: Vec::new(),
            decimals: self.decimals,
            content: Arc::new(self.content),
            well_formed: true,
            locations: Arc::new(self.locations),
        }
    }
}

// The identity `detect` finds in a parsed document, found in a model: the
// profile if namespace, header and family agree, and nothing otherwise.
fn identity(model: &central::Root, xsd: Xsd) -> Option<Profile> {
    let (_, root) = model.element();
    let candidates: Vec<&Profile> = super::profiles()
        .iter()
        .filter(|p| p.namespace == xsd.namespace())
        .collect();
    let first = candidates.first()?;
    let header = model::child(root, "GAEBInfo")?;
    if model::text(header, "Version") != Some(first.version.as_str()) {
        return None;
    }
    let mut selected = match candidates.as_slice() {
        [p] if p.version.translator().optional_phase == Some(p.phase) => Some(**p),
        _ => None,
    };
    let mut agree = true;
    root.children(&mut |name, family| {
        if !super::profiles().iter().any(|p| p.family.as_str() == name) {
            return;
        }
        let phase = model::text(family, "DP");
        let matched = candidates
            .iter()
            .find(|p| p.family.as_str() == name && Some(p.phase.as_str()) == phase);
        match matched {
            Some(p) if selected.is_none() || selected == Some(**p) => selected = Some(**p),
            _ => agree = false,
        }
    });
    let profile = selected.filter(|_| agree)?;
    let supported = model::text(header, "VersDate")
        .and_then(super::lexical::year_month)
        .is_none_or(|month| profile.supports(month));
    supported.then_some(profile)
}
