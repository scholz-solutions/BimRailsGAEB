//! Projects each document family into its model and exposes it as `Model` and `Translated`.

use super::{Document, award, invoice, measurements, order};
use crate::{Diagnostic, Model, Profile, award::Award, generated::central, invoice::Statement};

#[derive(Debug)]
pub(super) enum Family {
    // The model is the generated Award of the central model; the facts of
    // its positions, for the rules.
    Award(Vec<crate::rules::ObservedItem>),
    // The model is the generated Invoice of the central model; its lines
    // were read once to reject a document they cannot be read from.
    Invoice,
    // The model is the generated Order of the central model; its orders
    // were read once to reject a document they cannot be read from.
    Order,
    // The model is the generated QtyDeterm of the central model; its
    // takeoffs were read once to reject a document they cannot be read from.
    QtyDeterm,
    // The model is the generated ElementalCosting of the central model.
    ElementalCosting,
}

impl Family {
    pub(super) fn project(
        model: Option<&crate::generated::central::Root>,
        profile: Profile,
        src: super::Source<'_>,
    ) -> Result<Self, Diagnostic> {
        let gaeb = || {
            model
                .and_then(crate::generated::central::Root::gaeb)
                .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))
        };
        Ok(match profile.family {
            crate::Family::Award => Self::Award(
                award::project(gaeb()?, profile, src)?
                    .positions
                    .into_iter()
                    .map(|p| p.item)
                    .collect(),
            ),
            crate::Family::Invoice => {
                invoice::project(
                    model.ok_or_else(|| {
                        Diagnostic::unlocated("gaeb.identity", "no central model")
                    })?,
                    profile,
                    src,
                )?;
                Self::Invoice
            }
            crate::Family::Order => {
                order::read(
                    model.ok_or_else(|| {
                        Diagnostic::unlocated("gaeb.identity", "no central model")
                    })?,
                    src,
                )?;
                Self::Order
            }
            crate::Family::QtyDeterm => {
                measurements::project(
                    model.ok_or_else(|| {
                        Diagnostic::unlocated("gaeb.identity", "no central model")
                    })?,
                    profile,
                    src,
                )?;
                Self::QtyDeterm
            }
            crate::Family::ElementalCosting => {
                let root = model
                    .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
                elemental(root).ok_or_else(|| {
                    let (_, top) = root.element();
                    src.error(
                        crate::At::of(top.at()),
                        "gaeb.missing",
                        "missing ElementalCosting",
                    )
                })?;
                Self::ElementalCosting
            }
        })
    }

    /// The facts of the positions of an award document.
    pub(super) fn positions(&self) -> Option<&[crate::rules::ObservedItem]> {
        match self {
            Self::Award(items) => Some(items),
            _ => None,
        }
    }
}

// The QtyDeterm element of an X31.
fn takeoff(root: &central::Root) -> Option<&central::QtyDetermination> {
    match super::invoice::family(root, "QtyDeterm")? {
        central::Element::QtyDetermination(x) => Some(x),
        _ => None,
    }
}

// The ElementalCosting element of a GAEB_Cost document.
fn elemental(root: &central::Root) -> Option<&central::ElementalCosting> {
    match super::invoice::family(root, "ElementalCosting")? {
        central::Element::ElementalCosting(x) => Some(x),
        _ => None,
    }
}

impl Document {
    pub(super) fn projection(&self) -> Result<&Family, Diagnostic> {
        // Without a profile the reason is the first diagnostic: the file
        // is not well-formed XML or its identity is contradictory.
        let Some(family) = self.content.family.as_ref() else {
            self.identified()?;
            return Err(Self::family_error("an identified document"));
        };
        family.as_ref().map_err(Clone::clone)
    }

    /// Borrow the translated family without parsing the original XML again.
    ///
    /// # Errors
    /// Returns the translation error when no unambiguous model is available.
    pub fn model(&self) -> Result<Model<'_>, crate::Error> {
        Ok(match self.projection()? {
            Family::Award(_) => Model::Award(crate::Translated {
                source: self,
                data: self
                    .central()
                    .and_then(central::Root::gaeb)
                    .and_then(|g| g.award.as_deref())
                    .ok_or_else(|| Self::family_error("Award"))?,
            }),
            Family::Invoice => Model::Invoice(crate::Translated {
                source: self,
                data: self
                    .central()
                    .and_then(central::Root::gaeb)
                    .and_then(|g| g.invoice.as_deref())
                    .ok_or_else(|| Self::family_error("Invoice"))?,
            }),
            Family::Order => Model::Order(crate::Translated {
                source: self,
                data: self
                    .central()
                    .and_then(central::Root::gaeb)
                    .and_then(|g| g.order.as_deref())
                    .ok_or_else(|| Self::family_error("Order"))?,
            }),
            Family::QtyDeterm => Model::QtyDeterm(crate::Translated {
                source: self,
                data: self
                    .central()
                    .and_then(takeoff)
                    .ok_or_else(|| Self::family_error("QtyDeterm"))?,
            }),
            Family::ElementalCosting => Model::ElementalCosting(crate::Translated {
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
        match self.projection()? {
            Family::Award(_) => {
                let gaeb = self
                    .central()
                    .and_then(central::Root::gaeb)
                    .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
                award::project(gaeb, self.identified()?, self.source())
            }
            _ => Err(Self::family_error("Award")),
        }
    }

    // The lines of an X86 contract or an X89/X89B invoice.
    pub(super) fn invoice_model(&self) -> Result<Statement<'_>, Diagnostic> {
        let profile = self.identified()?;
        let root = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        invoice::project(root, profile, self.source())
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
