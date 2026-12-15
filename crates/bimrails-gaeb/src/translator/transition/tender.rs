use super::{Derivation, Inputs, Node, Strategy, Writer, member, transition};
use crate::{
    Diagnostic, Document, IssueData,
    translator::award::{alternative, text},
};

impl Document {
    /// Export the X83 invitation and X84 prices represented by this X86.
    ///
    /// # Errors
    /// Requires an identifiable contract and consistent issuer data.
    pub fn export_tender(
        &self,
        data: &IssueData<'_>,
    ) -> Result<(Derivation, Derivation), Diagnostic> {
        let (request, response) = transition::tender(self.identified()?.phase)
            .ok_or_else(|| self.at(0, "gaeb.phase", "BVBS AVA 3.3 §§3.3–3.4 require X86".into()))?;
        Ok((
            self.project(request, data, Inputs::default())?,
            self.project(response, data, Inputs::default())?,
        ))
    }
}

fn bidder(node: Node<'_, '_>) -> bool {
    node.tag_name().name() == "TextComplement" && node.attribute("Kind") == Some("Bidder")
}

fn unselected(node: Node<'_, '_>) -> bool {
    node.ancestors().any(|a| {
        a.has_tag_name((node.tag_name().namespace().unwrap_or_default(), "BoQCtgy"))
            && (alternative(a, "ALNBSerNo") || text(a, "NotApplBoQ").as_deref() == Some("Yes"))
    })
}

impl Writer<'_> {
    fn replay(&self) -> bool {
        matches!(self.route.strategy, Strategy::Invitation { .. })
            && self.source.profile().is_some_and(|p| p.phase == "86")
    }

    pub(super) fn blank_bidder(&self, n: Node<'_, '_>) -> bool {
        self.replay() && bidder(n)
    }

    // BVBS AVA §5.6 masks the alternative; X84 tgBoQCtgy still requires Totals/Total.
    pub(super) fn omits_section(&self, n: Node<'_, '_>) -> bool {
        matches!(self.route.strategy, Strategy::ContractBid) && unselected(n)
    }

    pub(super) fn tender_field(&self, parent: Node<'_, '_>, n: Node<'_, '_>) -> bool {
        let tag = n.tag_name().name();
        if self.replay() {
            return !(matches!(tag, "ContrNo" | "ContrDate" | "NotApplBoQ")
                || bidder(parent) && matches!(tag, "ComplBodyDec" | "ComplBodyInt"));
        }
        if !matches!(self.route.strategy, Strategy::ContractBid) {
            return true;
        }
        // GAEB 3.1 §2.7.5.5, 3.2–3.4 §4.5.5. Only bidder-specified quantities travel back.
        match tag {
            "Qty" if matches!(parent.tag_name().name(), "Item" | "SubDescr") => {
                member(parent, "QtyTBD").is_some()
            }
            // GAEB 3.2–3.4 §4.5, BVBS AVA §5.6.
            "IT" | "ITMarkup" => {
                !alternative(parent, "ALNSerNo")
                    && !unselected(parent)
                    && text(parent, "Provis").as_deref() != Some("WithoutTotal")
                    && text(parent, "NotAppl").as_deref() != Some("Yes")
            }
            "Remark" | "PerfDescr" | "Description" => n.descendants().any(bidder),
            "TextComplement" => bidder(n),
            _ => true,
        }
    }
}
