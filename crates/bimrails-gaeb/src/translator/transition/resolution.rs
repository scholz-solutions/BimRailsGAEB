//! Bid checks before an award, and resolution of compact X85 entries against X83 by OZ.
use super::{Document, IssueData, contract::items, parse};
use crate::{
    Diagnostic,
    translator::{
        error,
        fields::{required, text},
    },
};
use std::{borrow::Cow, collections::HashMap};

impl Document {
    pub(in crate::translator) fn check_selected(
        &self,
        bid: &Self,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let profile = bid.identified()?;
        if profile.phase != crate::transition::ALTERNATIVE.target {
            return crate::Translated::<crate::Award>::try_from(self)?.check_bid(bid);
        }
        let mut issues =
            crate::Translated::<crate::Award>::try_from(self)?.check_alternative(bid)?;
        if issues.is_empty() && profile.version.translator().difference_bids {
            let xml = parse(bid)?;
            let reference = super::alternative::reference(xml.root_element(), profile.version);
            if let Some((at, _)) = reference.names.first() {
                issues.push(bid.at(*at, "phase.reference", "a difference bid requires its base offer (GAEB 3.1 §2.8.2.12, 3.2 §4.6.14)".into()));
            }
        }
        Ok(issues)
    }

    // GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3–3.4 §4.6.15. Only New and
    // Modified carry full specifications. Resolve compact entries by OZ,
    // never by matching XML IDs or by corresponding list indices.
    pub(in crate::translator) fn contract_terms<'a>(
        &'a self,
        bid: &Self,
    ) -> Result<Cow<'a, Self>, Diagnostic> {
        if bid.identified()?.phase != crate::transition::ALTERNATIVE.target {
            return Ok(Cow::Borrowed(self));
        }
        let source = parse(self)?;
        let offer = parse(bid)?;
        let root = source.root_element();
        let reply = offer.root_element();
        let data = IssueData::default();
        let route = self.authorize(crate::transition::CONTRACT)?;
        let mut writer = self.writer(&data, self.target(root, route.target)?, route);
        let bill = required(required(root, "Award")?, "BoQ")?;
        let offered = required(required(reply, "Award")?, "BoQ")?;
        writer.copy(bill, offered, "BoQBody");
        let originals: HashMap<_, _> = self
            .bid_model("83")?
            .positions
            .iter()
            .map(|p| &p.number)
            .zip(items(root))
            .collect();
        for (row, node) in bid
            .bid_model(crate::transition::ALTERNATIVE.target)?
            .positions
            .iter()
            .zip(items(reply))
        {
            let status = text(node, "AlterBidStatus");
            if matches!(status.as_deref(), Some("Modified" | "New")) {
                continue;
            }
            let Some(&original) = originals.get(&row.number) else {
                return Err(error(node, "alternative.unexpected", "missing original OZ"));
            };
            writer.resolved.insert(node, original);
            writer.copy(original, node, "AlterBidStatus");
            // X86 tgItem/NotAppl keeps the original OZ and cancels its contribution.
            if status.as_deref() == Some("N/A") {
                writer.replace(original, "NotAppl", Some("Yes"));
            }
        }
        writer.write(root)?;
        Ok(Cow::Owned(writer.finish()?.document))
    }
}
