use super::{Document, Node, award, costs, invoice, measurements, order};
use crate::{
    Diagnostic, Profile,
    award::{Award, AwardDocument, LotGroup},
    invoice::Statement,
    measurement::QtyDeterm,
    order::OrderDocument,
};
use std::collections::HashSet;

// Projection failures belong to the translator. They never replace the source
// or stop independent checks on the parts that could be read.
#[derive(Debug)]
pub(super) enum Family {
    Award {
        document: Result<AwardDocument, Diagnostic>,
        lots: Vec<LotGroup>,
    },
    Invoice(Result<Statement, Diagnostic>),
    Order(Result<OrderDocument, Diagnostic>),
    QtyDeterm(Result<QtyDeterm, Diagnostic>),
    ElementalCosting(Result<costs::Projection, Diagnostic>),
}

impl Family {
    pub(super) fn project(root: Node<'_, '_>, profile: Profile) -> Option<Self> {
        Some(match profile.family {
            "Award" => Self::Award {
                document: if profile.phase == "86" {
                    invoice::project(root, profile).map(AwardDocument::Contract)
                } else {
                    award::project(root, profile).map(|bill| AwardDocument::Bill(Box::new(bill)))
                },
                lots: lots(root, profile),
            },
            "Invoice" => Self::Invoice(invoice::project(root, profile)),
            "Order" => Self::Order(order::project(root, profile)),
            "QtyDeterm" => Self::QtyDeterm(measurements::project(root, profile)),
            "ElementalCosting" => Self::ElementalCosting(costs::project(root, profile)),
            _ => return None,
        })
    }

    pub(super) fn issue(&self) -> Option<&Diagnostic> {
        match self {
            Self::Award { document, .. } => document.as_ref().err(),
            Self::Invoice(v) => v.as_ref().err(),
            Self::Order(v) => v.as_ref().err(),
            Self::QtyDeterm(v) => v.as_ref().err(),
            Self::ElementalCosting(v) => v.as_ref().err(),
        }
    }

    pub(super) fn bill(&self) -> Option<&Award> {
        match self {
            Self::Award {
                document: Ok(AwardDocument::Bill(bill)),
                ..
            } => Some(bill),
            _ => None,
        }
    }
}

fn lots(root: Node<'_, '_>, profile: Profile) -> Vec<LotGroup> {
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
                membership: award::child(node, "RefLotNo").is_some(),
            })
        })
        .collect()
}

impl Document {
    fn family_error(&self, name: &str) -> Diagnostic {
        self.at(0, "gaeb.phase", format!("expected {name}"))
    }

    pub(super) fn invoice_model(&self) -> Result<&Statement, Diagnostic> {
        match &self.content.family {
            Some(Family::Invoice(v)) => v.as_ref().map_err(Clone::clone),
            Some(Family::Award {
                document: Ok(AwardDocument::Contract(v)),
                ..
            }) => Ok(v),
            Some(Family::Award {
                document: Err(e), ..
            }) => Err(e.clone()),
            _ => Err(self.family_error("an invoice or contract")),
        }
    }

    pub(super) fn order_model(&self) -> Result<&OrderDocument, Diagnostic> {
        match &self.content.family {
            Some(Family::Order(v)) => v.as_ref().map_err(Clone::clone),
            _ => Err(self.family_error("an order")),
        }
    }

    pub(super) fn qty_determ(&self) -> Result<&QtyDeterm, Diagnostic> {
        match &self.content.family {
            Some(Family::QtyDeterm(v)) => v.as_ref().map_err(Clone::clone),
            _ => Err(self.family_error("a quantity determination")),
        }
    }

    pub(super) fn elemental_costing(&self) -> Result<&costs::Projection, Diagnostic> {
        match &self.content.family {
            Some(Family::ElementalCosting(v)) => v.as_ref().map_err(Clone::clone),
            _ => Err(self.family_error("an elemental costing")),
        }
    }
}
