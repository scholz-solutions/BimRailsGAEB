use crate::PositionNumber;
use bigdecimal::BigDecimal;
use std::collections::{HashMap, HashSet};

/// Amounts of an item identified by its complete OZ.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reconciliation {
    /// Category path, item and optional index.
    pub number: PositionNumber,
    /// Amount in the first bill. Missing or unpriced items have no amount.
    pub left: Option<BigDecimal>,
    /// Amount in the second bill.
    pub right: Option<BigDecimal>,
    /// Second amount minus first, if both are known.
    pub difference: Option<BigDecimal>,
}

pub(crate) struct Bill {
    pub currency: Option<String>,
    pub items: Vec<(PositionNumber, Option<BigDecimal>, usize)>,
}

pub(crate) enum Fault {
    Currency,
    DuplicateLeft(usize),
    DuplicateRight(usize),
}

impl Bill {
    // GAEB 3.2 §10.2, 3.3–3.4 §10.3.2 and §4.2.1. IDs are local to the
    // file; all category levels and the optional index belong to the OZ.
    pub fn reconcile(self, other: Self) -> Result<Vec<Reconciliation>, Fault> {
        if matches!((&self.currency, &other.currency), (Some(a), Some(b)) if a != b) {
            return Err(Fault::Currency);
        }
        let mut rows = Vec::with_capacity(self.items.len());
        let mut offsets = HashMap::new();
        for (number, left, at) in self.items {
            if offsets.insert(number.clone(), rows.len()).is_some() {
                return Err(Fault::DuplicateLeft(at));
            }
            rows.push(Reconciliation {
                number,
                left,
                right: None,
                difference: None,
            });
        }
        let mut visited = HashSet::new();
        for (number, right, at) in other.items {
            if !visited.insert(number.clone()) {
                return Err(Fault::DuplicateRight(at));
            }
            if let Some(&i) = offsets.get(&number) {
                let row = &mut rows[i];
                row.difference = right.as_ref().zip(row.left.as_ref()).map(|(b, a)| b - a);
                row.right = right;
            } else {
                rows.push(Reconciliation {
                    number,
                    left: None,
                    right,
                    difference: None,
                });
            }
        }
        Ok(rows)
    }
}
