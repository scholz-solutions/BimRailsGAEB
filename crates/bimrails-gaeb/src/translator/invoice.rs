//! Reads X89 and X89B invoices and the X86 contract they bill against from
//! the central model, and checks an invoice against its contract.

use super::Source;
use crate::Phase;
use crate::award::read::references;
use crate::bill::entry::{self, Entry, position_number, yes};
use crate::{
    At, Diagnostic, Document, Profile,
    generated::central::{self, Element},
    invoice::{Line, Statement},
    model::walk,
    rules::{self, Findings},
};

/// The family element of a document, such as Award or Invoice.
pub(super) fn family<'a>(root: &'a central::Root, name: &str) -> Option<Element<'a>> {
    let (root_name, element) = root.element();
    let mut found = None;
    walk(root_name, element, &mut |trail| {
        if let [_, (n, e)] = trail
            && *n == name
            && found.is_none()
        {
            found = Some(*e);
        }
    });
    found
}

/// The positions of an X86 contract or an X89/X89B invoice.
pub(super) fn project<'a>(
    root: &'a central::Root,
    profile: Profile,
    src: Source<'_>,
) -> Result<Statement<'a>, Diagnostic> {
    let name = profile.family.as_str();
    let family = family(root, name).ok_or_else(|| {
        let (_, element) = root.element();
        src.error(
            At::of(element.at()),
            "gaeb.missing",
            &format!("missing {name}"),
        )
    })?;
    let contract = profile.phase == Phase::X86;
    let mut lines = vec![];
    for (trail, entry) in entry::entries("family", family) {
        let cancelled = match entry {
            Entry::Item(x) => yes(x.not_appl.as_ref()),
            Entry::Markup(x) => yes(x.not_appl.as_ref()),
        } || trail
            .iter()
            .any(|(_, e)| matches!(e, Element::BoQCtgy(c) if yes(c.not_appl_boq.as_ref())));
        lines.push(Line {
            number: position_number(&trail, entry, src)?,
            cancelled,
            references: match entry {
                Entry::Markup(x) if contract => references(x, src)?,
                _ => Vec::new(),
            },
            entry,
        });
    }
    let has_bill = match family {
        Element::Award(a) => a.boq.is_some(),
        Element::Invoice(i) => i.boq.is_some(),
        _ => false,
    };
    Ok(Statement {
        at: At::of(family.at()),
        bill: has_bill,
        lines,
    })
}

impl crate::Translated<'_, crate::central::Award> {
    /// Check billed amounts, position numbers, cancellations and approvals against this X86.
    /// A line without UP uses the matching contract unit price and discount for its `BillQty`.
    ///
    /// # Errors
    /// Requires X86 and X89 or X89B with identifiable position numbers.
    pub fn check_invoice(&self, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = reply.identified()?;
        if source.phase != Phase::X86 || !matches!(target.phase, Phase::X89 | Phase::X89B) {
            return Err(Diagnostic::unlocated("gaeb.phase", "expected X86 and X89 or X89B").into());
        }
        let mut found = Findings::new(target.rules());
        self.source
            .invoice_model()?
            .compare(&reply.invoice_model()?, &mut found);
        if let Some(root) = reply.central() {
            rules::invoice::check(root, target, &mut found);
        }
        Ok(Document::with_header(
            reply.report(found.into_issues()),
            reply,
            &[self.source],
        ))
    }
}

impl<'a> crate::Translated<'a, central::Invoice> {
    /// Billed quantities and amounts including markups, in bill order.
    #[must_use]
    pub fn lines(&self) -> Vec<crate::Line<'a>> {
        let src = self.source.source();
        entry::entries("Invoice", Element::Invoice(self.data))
            .into_iter()
            .map(|(trail, entry)| crate::Line {
                id: entry.id(),
                number: position_number(&trail, entry, src).ok(),
                quantity: entry.item().and_then(|x| x.bill_qty.as_ref()),
                unit_price: entry.item().and_then(|x| x.up.as_ref()),
                total: match entry {
                    Entry::Item(x) => x.it.as_ref(),
                    Entry::Markup(x) => x.it.as_ref(),
                },
                source: crate::Span(At::of(entry.at())),
            })
            .collect()
    }
}
