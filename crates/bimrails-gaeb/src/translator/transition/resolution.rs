//! Bid checks before an award, and resolution of compact X85 entries against X83 by OZ.
use super::{
    Document, IssueData,
    derive::{Derive, Row, rows, rows_mut},
};
use crate::{Diagnostic, generated::central as c};
use std::{borrow::Cow, collections::HashMap};

// The original entry of a compact X85 entry, with the status of the offer.
// X86 tgItem/NotAppl keeps the original OZ and cancels its contribution.
// A row of the bid as it resolves: a new or modified one stays, any other
// takes its original back.
fn resolve(
    row: &mut c::ItemlistMember,
    original: Option<&Row<'_>>,
    bid: &Document,
) -> Result<(), Diagnostic> {
    let (status, at) = match row {
        c::ItemlistMember::Item(x) => (x.alter_bid_status.clone(), x.at),
        c::ItemlistMember::MarkupItem(x) => (x.alter_bid_status.clone(), x.at),
        _ => return Ok(()),
    };
    if matches!(status.as_deref(), Some("Modified" | "New")) {
        return Ok(());
    }
    let original = original.ok_or_else(|| {
        bid.at(
            crate::At::of(at),
            "alternative.unexpected",
            "missing original OZ".into(),
        )
    })?;
    *row = resolved(original, status);
    Ok(())
}

fn resolved(original: &Row<'_>, status: Option<String>) -> c::ItemlistMember {
    let cancelled = (status.as_deref() == Some("N/A")).then(|| "Yes".to_owned());
    match *original {
        Row::Item(x) => {
            let mut x = x.clone();
            x.alter_bid_status = status;
            if cancelled.is_some() {
                x.not_appl = cancelled;
            }
            c::ItemlistMember::Item(Box::new(x))
        }
        Row::Markup(x) => {
            let mut x = x.clone();
            x.alter_bid_status = status;
            if cancelled.is_some() {
                x.not_appl = cancelled;
            }
            c::ItemlistMember::MarkupItem(Box::new(x))
        }
    }
}

impl Document {
    pub(in crate::translator) fn check_selected(
        &self,
        bid: &Self,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let profile = bid.identified()?;
        if profile.phase != crate::transition::ALTERNATIVE.target {
            return crate::Translated::<crate::central::Award>::try_from(self)?.check_bid(bid);
        }
        let mut issues =
            crate::Translated::<crate::central::Award>::try_from(self)?.check_alternative(bid)?;
        if issues.is_empty() && profile.version.translator().difference_bids {
            let reference =
                super::alternative::reference(super::time::award_of(bid)?, profile.version);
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
        let data = IssueData::default();
        let route = self.authorize(crate::transition::CONTRACT)?;
        let mut derive = Derive::new(self, route, &data)?;
        let missing = |doc: &Self| doc.at(crate::At::from(0), "gaeb.missing", "missing BoQ".into());
        let offered = bid
            .central()
            .and_then(c::Root::gaeb)
            .and_then(|g| g.award.as_deref())
            .and_then(|a| a.boq.as_deref())
            .ok_or_else(|| missing(bid))?;
        let original = self
            .central()
            .and_then(c::Root::gaeb)
            .and_then(|g| g.award.as_deref())
            .and_then(|a| a.boq.as_deref())
            .ok_or_else(|| missing(self))?;
        let originals: HashMap<_, _> = rows(original.boq_body.as_deref()).into_iter().collect();
        let Some(boq) = derive.award().and_then(|a| a.boq.as_deref_mut()) else {
            return Err(missing(self));
        };
        boq.boq_body.clone_from(&offered.boq_body);
        let mut failure = None;
        if let Some(body) = boq.boq_body.as_deref_mut() {
            rows_mut(body, &mut |number, row| {
                if let Err(e) = resolve(row, originals.get(&number), bid) {
                    failure.get_or_insert(e);
                }
            });
        }
        if let Some(e) = failure {
            return Err(e);
        }
        derive.transfer();
        derive.header(None, None)?;
        derive.award_phase()?;
        Ok(Cow::Owned(derive.finish()?.document))
    }
}
