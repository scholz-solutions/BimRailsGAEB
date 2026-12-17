//! Gives typed access to the family of a document as `Model` and `Translated`,
//! borrowed from its central model.

use super::{Document, measurements};
use crate::{
    Diagnostic, Model, Profile,
    award::Award,
    generated::central,
    invoice::{self, Statement},
};

// What the family of a document needs to be read: its bill with numbered
// positions, the lines of an invoice, the terms of an order or the takeoffs.
// A document this refuses has no typed model.
fn readable(
    root: &central::Root,
    profile: Profile,
    src: super::Source<'_>,
) -> Result<(), Diagnostic> {
    match profile.family {
        crate::Family::Award => {
            let gaeb = root
                .gaeb()
                .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
            crate::award::read::bill(gaeb, profile, src).map(drop)
        }
        crate::Family::Invoice => invoice::read(root, profile, src).map(drop),
        crate::Family::Order => crate::order::validate(root, src),
        crate::Family::QtyDeterm => measurements::project(root, profile, src).map(drop),
        crate::Family::ElementalCosting => elemental(root).map(drop).ok_or_else(|| {
            let (_, top) = root.element();
            src.error(
                crate::At::of(top.at()),
                "gaeb.missing",
                "missing ElementalCosting",
            )
        }),
    }
}

// The QtyDeterm element of an X31.
fn takeoff(root: &central::Root) -> Option<&central::QtyDetermination> {
    match root.family(crate::Family::QtyDeterm)? {
        central::Element::QtyDetermination(x) => Some(x),
        _ => None,
    }
}

// The ElementalCosting element of a GAEB_Cost document.
fn elemental(root: &central::Root) -> Option<&central::ElementalCosting> {
    match root.family(crate::Family::ElementalCosting)? {
        central::Element::ElementalCosting(x) => Some(x),
        _ => None,
    }
}

impl Document {
    fn root(&self) -> Result<&central::Root, Diagnostic> {
        self.central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))
    }

    // The family of the document, if what the family needs can be read.
    fn family(&self) -> Result<crate::Family, Diagnostic> {
        // Without a profile the reason is the first diagnostic: the file
        // is not well-formed XML or its identity is contradictory.
        let Some(profile) = self.profile() else {
            self.identified()?;
            return Err(Self::family_error("an identified document"));
        };
        readable(self.root()?, profile, self.source())?;
        Ok(profile.family)
    }

    /// Borrow the family of the central model.
    ///
    /// # Errors
    /// Returns the translation error when no unambiguous model is available.
    pub fn model(&self) -> Result<Model<'_>, crate::Error> {
        let gaeb = || self.central().and_then(central::Root::gaeb);
        Ok(match self.family()? {
            crate::Family::Award => Model::Award(crate::Translated {
                source: self,
                data: gaeb()
                    .and_then(|g| g.award.as_deref())
                    .ok_or_else(|| Self::family_error("Award"))?,
            }),
            crate::Family::Invoice => Model::Invoice(crate::Translated {
                source: self,
                data: gaeb()
                    .and_then(|g| g.invoice.as_deref())
                    .ok_or_else(|| Self::family_error("Invoice"))?,
            }),
            crate::Family::Order => Model::Order(crate::Translated {
                source: self,
                data: gaeb()
                    .and_then(|g| g.order.as_deref())
                    .ok_or_else(|| Self::family_error("Order"))?,
            }),
            crate::Family::QtyDeterm => Model::QtyDeterm(crate::Translated {
                source: self,
                data: self
                    .central()
                    .and_then(takeoff)
                    .ok_or_else(|| Self::family_error("QtyDeterm"))?,
            }),
            crate::Family::ElementalCosting => Model::ElementalCosting(crate::Translated {
                source: self,
                data: self
                    .central()
                    .and_then(elemental)
                    .ok_or_else(|| Self::family_error("ElementalCosting"))?,
            }),
        })
    }

    fn family_error(name: &str) -> Diagnostic {
        Diagnostic::unlocated("gaeb.phase", format!("expected {name}"))
    }

    // The bill of an award document as its calculations read it.
    pub(super) fn award_model(&self) -> Result<Award<'_>, Diagnostic> {
        let profile = self.identified()?;
        if profile.family != crate::Family::Award {
            self.family()?;
            return Err(Self::family_error("Award"));
        }
        let gaeb = self
            .root()?
            .gaeb()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        crate::award::read::bill(gaeb, profile, self.source())
    }

    // The lines of an X86 contract or an X89/X89B invoice.
    pub(super) fn invoice_model(&self) -> Result<Statement<'_>, Diagnostic> {
        invoice::read(self.root()?, self.identified()?, self.source())
    }
}

macro_rules! family {
    ($kind:ident) => {
        family!($kind, crate::$kind);
    };
    ($kind:ident, $model:ty) => {
        impl<'a> TryFrom<&'a Document> for crate::Translated<'a, $model> {
            type Error = crate::Error;
            fn try_from(doc: &'a Document) -> Result<Self, Self::Error> {
                match doc.model()? {
                    Model::$kind(view) => Ok(view),
                    _ => Err(Document::family_error(stringify!($kind)).into()),
                }
            }
        }
    };
}
family!(Award, central::Award);
family!(Order, central::Order);
family!(Invoice, central::Invoice);
family!(QtyDeterm, central::QtyDetermination);
family!(ElementalCosting, central::ElementalCosting);
