//! Applies bidder discounts to bill and section totals while a bid is prepared.
//! Children close before their parents, so each adjustment acts on rounded subtotals once
//! (GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17).
use super::{Award, BidData, BigDecimal, Decimal, HashMap, Issue, Prices};
use crate::{award::bid_amounts::Section, pricing::Adjustment};
use std::collections::HashSet;

const SOURCE: &str =
    "GAEB 3.1 §§2.8.2.3, 5.4, 3.2 §§4.6.6, 4.6.16, 3.3/3.4 §§4.6.7, 4.6.17 and tgTotals";

pub(crate) struct SectionTotal {
    pub total: BigDecimal,
    pub net: BigDecimal,
    pub adjustment: Option<Adjustment>,
}

impl BidData {
    pub(crate) fn has_adjustments(&self) -> bool {
        !self.section_discounts.is_empty() || !self.section_amounts.is_empty()
    }

    fn adjustment<'a>(
        &self,
        section: &'a Section,
        used: &mut HashSet<&'a str>,
    ) -> Result<Option<Adjustment>, Issue> {
        let Some(id) = &section.id else {
            return Ok(None);
        };
        let invalid = |code, reason: &str| Issue::new(section.offset, code, reason, SOURCE);
        let change = match (self.section_discounts.get(id), self.section_amounts.get(id)) {
            (None, None) => return Ok(None),
            (Some(p), None) => Adjustment::Percent(p.clone()),
            (None, Some(a)) => Adjustment::Amount(a.clone()),
            _ => return Err(invalid("phase.input", "only one adjustment per section")),
        };
        if !used.insert(id) {
            return Err(invalid("phase.id", "ambiguous section ID"));
        }
        if !section.active {
            return Err(invalid("phase.input", "discount on an excluded section"));
        }
        Ok(Some(change))
    }
}

// GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 (3–7). Close children before
// parents so each adjustment acts on rounded subtotals exactly once.
pub(super) fn totals(
    award: &Award,
    data: &BidData,
    prices: &mut Prices,
) -> Result<HashMap<Vec<String>, SectionTotal>, Issue> {
    let mut used = HashSet::new();
    let mut rows = HashMap::new();
    let bill = Vec::new();
    let paths = award.categories.iter().rev().chain([&bill]);
    for (section, path) in award.sections.iter().rev().zip(paths) {
        let adjustment = data.adjustment(section, &mut used)?;
        let Some((total, net)) = prices.close(path.clone(), section.active, adjustment.as_ref())
        else {
            continue;
        };
        if [&total, &net]
            .into_iter()
            .any(|v| !Decimal::parse(&v.to_plain_string()).is_some_and(|d| d.fits(13, 2)))
        {
            // GAEB 3.2–3.4 §2.1.2 and tgDecimal_13_2: a section total that no
            // valid bid can state is refused like an item amount.
            return Err(Issue::new(
                section.offset,
                "phase.input",
                "section total exceeds the 11 integer digits of an amount",
                "GAEB 3.2–3.4 §2.1.2, tgDecimal_13_2",
            ));
        }
        rows.insert(
            path.clone(),
            SectionTotal {
                total,
                net,
                adjustment,
            },
        );
    }
    if used.len()
        != data
            .section_discounts
            .len()
            .saturating_add(data.section_amounts.len())
    {
        return Err(Issue::new(
            award.offset,
            "phase.id",
            "unknown bill or section ID",
            SOURCE,
        ));
    }
    Ok(rows)
}
