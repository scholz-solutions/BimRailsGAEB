//! Export of the X83 and X84 that an X86 represents, and the element conditions each route applies.
use super::{Derivation, Input, Node, Writer, member, transition};
use crate::{
    IssueData,
    transition::Condition,
    translator::{
        award::{alternative, unselected},
        fields::text,
    },
};

impl crate::Translated<'_, crate::Award> {
    /// Export the X83 invitation and X84 prices represented by this X86.
    ///
    /// # Errors
    /// Requires an identifiable contract and consistent issuer data.
    pub fn export_tender(
        &self,
        data: &IssueData<'_>,
    ) -> Result<(Derivation, Derivation), crate::Error> {
        let (request, response) = transition::tender(self.source.identified()?.phase.as_str())
            .ok_or_else(|| {
                crate::Diagnostic::unlocated("gaeb.phase", "BVBS AVA 3.3 §§3.3–3.4 require X86")
            })?;
        Ok((
            self.source.project(request, data, Input::None)?,
            self.source.project(response, data, Input::None)?,
        ))
    }
}

fn bidder(node: Node<'_, '_>) -> bool {
    node.tag_name().name() == "TextComplement" && node.attribute("Kind") == Some("Bidder")
}

impl Writer<'_> {
    pub(super) fn blank_bidder(&self, n: Node<'_, '_>) -> bool {
        self.route.transfer.tender == transition::Tender::ClearAnswers && bidder(n)
    }

    // BVBS AVA §5.6 masks the alternative; X84 tgBoQCtgy still requires Totals/Total.
    pub(super) fn omits_section(&self, n: Node<'_, '_>) -> bool {
        self.route.transfer.tender == transition::Tender::ReturnAnswers && unselected(n)
    }

    pub(super) fn retains(&self, parent: Node<'_, '_>, n: Node<'_, '_>) -> bool {
        let name = parent.tag_name().name();
        match self.route.transfer.condition(name, n.tag_name().name()) {
            Condition::Always => true,
            Condition::Never => false,
            Condition::ExceptBidder => !bidder(parent),
            // GAEB 3.1 §2.7.5.5, 3.2–3.4 §4.5.5.
            Condition::FixedQuantity => name != "Item" || member(parent, "QtyTBD").is_none(),
            Condition::RequestedQuantity => {
                !matches!(name, "Item" | "SubDescr") || member(parent, "QtyTBD").is_some()
            }
            // GAEB 3.2–3.4 §4.5, BVBS AVA §5.6.
            Condition::Priced => {
                !alternative(parent, "ALNSerNo")
                    && !unselected(parent)
                    && text(parent, "Provis").as_deref() != Some("WithoutTotal")
                    && text(parent, "NotAppl").as_deref() != Some("Yes")
            }
            Condition::HasBidder => n.descendants().any(bidder),
            Condition::Bidder => bidder(n),
        }
    }
}
