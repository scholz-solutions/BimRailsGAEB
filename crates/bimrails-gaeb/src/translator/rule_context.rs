use crate::{
    Profile,
    rules::{RuleContext, RuleSet},
};

impl Profile {
    pub(crate) fn rules(self) -> RuleContext {
        RuleContext::new(
            self.phase,
            match self.version {
                crate::Version::V31 => &[
                    RuleSet::BidderOutlineFlag,
                    RuleSet::DeclaredComponents,
                    RuleSet::LotTax,
                    RuleSet::LumpSumTerms,
                    RuleSet::UniformMarkupMethod,
                    RuleSet::UniformProvisionalTotals,
                ],
                crate::Version::V32 => &[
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
                crate::Version::V33 => &[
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
                crate::Version::V34 => &[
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
            },
        )
    }
}
