use super::{Document, Node, award, costs, invoice, measurements, order};
use crate::{
    Diagnostic, Profile,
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
            "Award" => Self::Award(Box::new(award::project(root, profile)?)),
            "Invoice" => Self::Invoice(invoice::project(root, profile)?),
            "Order" => Self::Order(order::project(root, profile)?),
            "QtyDeterm" => Self::QtyDeterm(measurements::project(root, profile)?),
            "ElementalCosting" => Self::ElementalCosting(costs::project(root, profile)?),
            _ => return Err(super::error(root, "gaeb.phase", "unknown document family")),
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
    pub(super) fn model(&self) -> Result<&Family, Diagnostic> {
        self.content
            .family
            .as_ref()
            .ok_or_else(|| self.family_error("an identified document"))?
            .as_ref()
            .map_err(Clone::clone)
    }

    fn family_error(&self, name: &str) -> Diagnostic {
        self.at(0, "gaeb.phase", format!("expected {name}"))
    }

    pub(super) fn invoice_model(&self) -> Result<&Statement, Diagnostic> {
        if let Some(contract) = &self.content.contract {
            return contract.as_ref().map_err(Clone::clone);
        }
        match self.model()? {
            Family::Invoice(v) => Ok(v),
            _ => Err(self.family_error("an invoice or contract")),
        }
    }

    pub(super) fn order_model(&self) -> Result<&OrderDocument, Diagnostic> {
        match self.model()? {
            Family::Order(v) => Ok(v),
            _ => Err(self.family_error("an order")),
        }
    }

    pub(super) fn qty_determ(&self) -> Result<&QtyDeterm, Diagnostic> {
        match self.model()? {
            Family::QtyDeterm(v) => Ok(v),
            _ => Err(self.family_error("a quantity determination")),
        }
    }

    pub(super) fn elemental_costing(&self) -> Result<&costs::Projection, Diagnostic> {
        match self.model()? {
            Family::ElementalCosting(v) => Ok(v),
            _ => Err(self.family_error("an elemental costing")),
        }
    }
}
