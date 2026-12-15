use crate::{
    Profile,
    rules::{RuleContext, RuleSet},
};

impl Profile {
    pub(crate) fn rules(self) -> RuleContext {
        RuleContext::new(
            self.phase,
            match self.version {
                "3.1" => &[
                    RuleSet::BidderOutlineFlag,
                    RuleSet::DeclaredComponents,
                    RuleSet::LotTax,
                    RuleSet::LumpSumTerms,
                    RuleSet::UniformMarkupMethod,
                    RuleSet::UniformProvisionalTotals,
                ],
                "3.2" => &[
                    RuleSet::AlphanumericIndex,
                    RuleSet::BaseUseItems,
                    RuleSet::ComponentSum,
                    RuleSet::Costing,
                    RuleSet::DeclaredComponents,
                    RuleSet::ExplicitOffers,
                    RuleSet::Invoicing,
                    RuleSet::IssuerOutline,
                    RuleSet::LeftAlignedIndex,
                    RuleSet::NonzeroLevels,
                    RuleSet::RequiredVariant,
                    RuleSet::Takeoffs,
                    RuleSet::UniqueComplements,
                    RuleSet::UnpaddedLevels,
                ],
                "3.3" => &[
                    RuleSet::AlphanumericIndex,
                    RuleSet::BaseUseItems,
                    RuleSet::CommentExplanations,
                    RuleSet::ComponentSum,
                    RuleSet::Costing,
                    RuleSet::EmbeddedAttachments,
                    RuleSet::ExplicitOffers,
                    RuleSet::Invoicing,
                    RuleSet::IssuerOutline,
                    RuleSet::NonzeroLevels,
                    RuleSet::RequiredVariant,
                    RuleSet::SupportingBill,
                    RuleSet::Takeoffs,
                    RuleSet::TypedComponents,
                    RuleSet::UniqueComplements,
                ],
                "3.4" => &[
                    RuleSet::AlphanumericIndex,
                    RuleSet::BaseUseItems,
                    RuleSet::CommentExplanations,
                    RuleSet::ComponentSum,
                    RuleSet::Costing,
                    RuleSet::EmbeddedAttachments,
                    RuleSet::ExplicitOffers,
                    RuleSet::Invoicing,
                    RuleSet::IssuerOutline,
                    RuleSet::NonzeroLevels,
                    RuleSet::RequiredVariant,
                    RuleSet::SupportingBill,
                    RuleSet::Sustainability,
                    RuleSet::Takeoffs,
                    RuleSet::TypedComponents,
                    RuleSet::UniqueComplements,
                ],
                _ => &[],
            },
        )
    }
}
