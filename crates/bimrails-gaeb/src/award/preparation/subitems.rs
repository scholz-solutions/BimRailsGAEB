//! Validates bidder prices, quantities and components for numbered subdescriptions of a bid.
//! GAEB 3.1 §§2.7.4.2, 2.8.2.8, 3.2–3.4 §4.4.2 and `tgSubDescr`.
use super::{Award, BidData, Decimal, Issue, Plan, PriceTerms, RuleContext, r, slots};
use crate::Phase;
use crate::{award::SubItem, rules::digits::integer_digits};
use std::collections::HashMap;

const SOURCE: &str = "GAEB 3.1 §§2.7.4.2, 2.8.2.8, 3.2–3.4 §4.4.2 and X84/X85 tgSubDescr";

/// Bidder entries for a single numbered subdescription.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct SubBid {
    /// Unit price authorized by the client.
    pub price: Option<Decimal>,
    /// Bidder quantity requested via `QtyTBD`.
    pub quantity: Option<Decimal>,
    /// Unit price components in slots 1–6, preserving gaps.
    pub components: Vec<Option<Decimal>>,
}

impl SubBid {
    fn check(&self, part: &SubItem, profile: RuleContext) -> Result<PriceTerms<'_>, Issue> {
        let issue = |code, text| Issue::new(part.offset, code, text, SOURCE);
        if self.price.is_some() && !part.price_required
            || self.quantity.is_some() && !part.terms.free_quantity()
        {
            return Err(issue("phase.input", "subdescription field not requested"));
        }
        // GAEB §2.1.2 limits the integer part in addition to the XSD facets.
        if self
            .quantity
            .as_ref()
            .is_some_and(|q| !q.fits(11, 3) || integer_digits(q) > 8)
            || self
                .price
                .iter()
                .chain(self.components.iter().flatten())
                .any(|p| !p.fits(13, 3) || integer_digits(p) > 10)
        {
            return Err(Issue::new(
                part.offset,
                "phase.input",
                "subdescription value out of range",
                "GAEB 3.1–3.4 §2.1.2 and tgSubDescr",
            ));
        }
        let input = PriceTerms {
            quantity: self.quantity.as_ref(),
            unit_price: self.price.as_ref(),
            components: slots(&self.components),
            ..PriceTerms::default()
        };
        if self.components.len() > 6
            || part.invalid_components(&input)
            || self.price.is_none() && self.components.iter().any(Option::is_some)
        {
            return Err(issue(
                "phase.components",
                "invalid subdescription component slots or absent UP",
            ));
        }
        if !part.missing_components(&input) && PriceTerms::PRICE_COMPONENTS.rejects(profile, &input)
        {
            return Err(Issue::new(
                part.offset,
                "phase.components",
                r::ITEM_PRICE_COMPONENTS.message(),
                r::ITEM_PRICE_COMPONENTS.source(),
            ));
        }
        Ok(input)
    }
}

impl Plan {
    fn subitem(
        &mut self,
        part: &SubItem,
        value: Option<&SubBid>,
        profile: RuleContext,
    ) -> Result<(), Issue> {
        let input = value
            .map(|v| v.check(part, profile))
            .transpose()?
            .unwrap_or_default();
        let mut missing =
            |code, field| self.open.push(Issue::new(part.offset, code, field, SOURCE));
        if part.price_required && input.unit_price.is_none() {
            missing("phase.price", "missing subdescription unit price");
        }
        if part.terms.free_quantity() && input.quantity.is_none() {
            missing("phase.quantity", "missing subdescription quantity");
        }
        if part.missing_components(&input) {
            missing(
                "phase.components",
                "missing subdescription price components",
            );
        }
        if let Some(value) = value.filter(|v| v.price.is_some() || v.quantity.is_some()) {
            self.subitems.insert(part.offset, value.clone());
        }
        Ok(())
    }

    pub(super) fn subitems(
        &mut self,
        award: &Award,
        data: &BidData,
        profile: RuleContext,
        answers: &HashMap<usize, &str>,
    ) -> Result<(), Issue> {
        let mut values: HashMap<_, _> = data
            .subitems
            .iter()
            .map(|((id, n), input)| ((id.as_str(), *n), input))
            .collect();
        for row in &award.positions {
            if row.subitems.is_empty() {
                continue;
            }
            let id = row.entry.id().unwrap_or_default();
            let declined = data.not_offered.contains(id);
            for part in &row.subitems {
                let input = values.remove(&(id, part.number));
                if !declined {
                    self.subitem(part, input, profile)?;
                } else if input.is_some() {
                    return Err(Issue::new(
                        part.offset,
                        "phase.input",
                        "subdescription of a declined position",
                        r::ITEM_NOT_OFFERED.source(),
                    ));
                }
                let description = &part.description;
                if !description.labels.is_empty()
                    || profile.phase == Phase::X84 && description.id.is_some()
                {
                    let texts = self.complements(description, answers);
                    self.descriptions.insert(description.offset, texts);
                    self.subitems.entry(part.offset).or_default();
                }
            }
        }
        if let Some((id, n)) = values.keys().min() {
            return Err(Issue::new(
                award.offset,
                "phase.id",
                &format!("unknown subdescription {id}/{n}"),
                SOURCE,
            ));
        }
        Ok(())
    }
}
