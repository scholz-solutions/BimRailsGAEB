use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct Structure {
    base: HashMap<(Scope, u16), bool>,
    descriptions: HashSet<u32>,
}

#[derive(Debug, Eq, PartialEq, Hash)]
pub(crate) enum Scope {
    Position(usize),
    Category(usize),
}

pub(crate) struct Fault(pub &'static str, pub &'static str);

const ALTERNATIVE: Fault = Fault(
    "oz.alternative",
    "base and alternatives require the same scope, with the base first (GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2)",
);
const REFERENCE: Fault = Fault(
    "edit.reference",
    "a repetition requires a preceding base with the same unit (GAEB 3.1 §2.7.4.4, 3.2–3.4 §4.4.4)",
);
const DESCRIPTION: Fault = Fault(
    "edit.performance",
    "a performance description must precede its uses and have a unique number (GAEB 3.1 §2.7.4.3, 3.2–3.4 §4.4.3)",
);

impl Structure {
    pub fn alternative(
        &mut self,
        scope: Scope,
        group: Option<u16>,
        series: Option<u8>,
    ) -> Result<(), Fault> {
        match (group, series) {
            (None, None) => Ok(()),
            (Some(n), Some(0)) => {
                if *self.base.entry((scope, n)).or_default() {
                    Err(ALTERNATIVE)
                } else {
                    Ok(())
                }
            }
            (Some(n), Some(1..=9)) => {
                let has_alternative = self.base.get_mut(&(scope, n)).ok_or(ALTERNATIVE)?;
                *has_alternative = true;
                Ok(())
            }
            _ => Err(ALTERNATIVE),
        }
    }

    pub fn complete(self) -> Result<(), Fault> {
        if self.base.values().all(|v| *v) {
            Ok(())
        } else {
            Err(ALTERNATIVE)
        }
    }

    pub fn description(&mut self, number: u32) -> Result<(), Fault> {
        if number <= 9999 && self.descriptions.insert(number) {
            Ok(())
        } else {
            Err(DESCRIPTION)
        }
    }
}

pub(crate) fn repetition(
    is_base: bool,
    before: bool,
    unit: Option<&str>,
    base_unit: Option<&str>,
) -> Result<(), Fault> {
    if is_base && before && unit == base_unit {
        Ok(())
    } else {
        Err(REFERENCE)
    }
}

pub(crate) fn performance(is_description: bool, before: bool) -> Result<(), Fault> {
    if is_description && before {
        Ok(())
    } else {
        Err(DESCRIPTION)
    }
}
