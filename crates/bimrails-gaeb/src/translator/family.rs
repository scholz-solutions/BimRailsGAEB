//! Projects each document family into its model and exposes it as `Model` and `Translated`.

use super::{Document, Node, award, costs, invoice, measurements, order};
use crate::{
    Diagnostic, Model, Profile,
    award::{Award, LotGroup},
    invoice::Statement,
    measurement::QtyDeterm,
    order::OrderDocument,
};
use std::collections::HashSet;

#[derive(Debug)]
pub(super) enum Family {
    Award(Box<Award>),
    Invoice(Statement),
    Order(OrderDocument),
    QtyDeterm(QtyDeterm),
    ElementalCosting(costs::Projection),
}

impl Family {
    pub(super) fn project(root: Node<'_, '_>, profile: Profile) -> Result<Self, Diagnostic> {
        Ok(match profile.family {
            crate::Family::Award => Self::Award(Box::new(award::project(root, profile)?)),
            crate::Family::Invoice => Self::Invoice(invoice::project(root, profile)?),
            crate::Family::Order => Self::Order(order::project(root, profile)?),
            crate::Family::QtyDeterm => Self::QtyDeterm(measurements::project(root, profile)?),
            crate::Family::ElementalCosting => {
                Self::ElementalCosting(costs::project(root, profile)?)
            }
        })
    }

    pub(super) fn bill(&self) -> Option<&Award> {
        match self {
            Self::Award(bill) => Some(bill),
            _ => None,
        }
    }
}

pub(super) fn lots(root: Node<'_, '_>, profile: Profile) -> Vec<LotGroup> {
    if profile.phase != "84" {
        return Vec::new();
    }
    let ns = profile.namespace;
    let groups = root.descendants().filter(|n| {
        n.has_tag_name((ns, "LotGrp"))
            && n.parent_element()
                .is_some_and(|p| p.has_tag_name((ns, "BoQ")))
    });
    let mut references = None;
    groups
        .filter_map(|node| {
            let key = node.attribute("ID")?.trim();
            let used = references.get_or_insert_with(|| {
                root.descendants()
                    .filter_map(|n| n.attribute("IDRef"))
                    .map(str::trim)
                    .collect::<HashSet<_>>()
            });
            Some(LotGroup {
                offset: node.range().start,
                referenced: used.contains(key),
                membership: super::fields::child(node, "RefLotNo").is_some(),
            })
        })
        .collect()
}

impl Document {
    pub(super) fn projection(&self) -> Result<&Family, Diagnostic> {
        self.content
            .family
            .as_ref()
            .ok_or_else(|| Self::family_error("an identified document"))?
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Borrow the translated family without parsing the original XML again.
    ///
    /// # Errors
    /// Returns the translation error when no unambiguous model is available.
    pub fn model(&self) -> Result<Model<'_>, crate::Error> {
        Ok(match self.projection()? {
            Family::Award(v) => Model::Award(crate::Translated {
                source: self,
                data: v,
            }),
            Family::Invoice(v) => Model::Invoice(crate::Translated {
                source: self,
                data: v,
            }),
            Family::Order(v) => Model::Order(crate::Translated {
                source: self,
                data: v,
            }),
            Family::QtyDeterm(v) => Model::QtyDeterm(crate::Translated {
                source: self,
                data: v,
            }),
            Family::ElementalCosting(v) => Model::ElementalCosting(crate::Translated {
                source: self,
                data: &v.model,
            }),
        })
    }

    fn family_error(name: &str) -> Diagnostic {
        Diagnostic::unlocated("gaeb.phase", format!("expected {name}"))
    }

    pub(super) fn invoice_model(&self) -> Result<&Statement, Diagnostic> {
        if let Some(contract) = &self.content.contract {
            return contract.as_ref().map_err(Clone::clone);
        }
        Ok(crate::Translated::<crate::Invoice>::try_from(self)?.data)
    }

    pub(super) fn elemental_projection(&self) -> Result<&costs::Projection, Diagnostic> {
        match self.projection()? {
            Family::ElementalCosting(v) => Ok(v),
            _ => Err(Self::family_error("an elemental costing")),
        }
    }
}

macro_rules! family {
    ($kind:ident) => {
        impl<'a> TryFrom<&'a Document> for crate::Translated<'a, crate::$kind> {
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
family!(Award);
family!(Order);
family!(Invoice);
family!(QtyDeterm);
family!(ElementalCosting);
