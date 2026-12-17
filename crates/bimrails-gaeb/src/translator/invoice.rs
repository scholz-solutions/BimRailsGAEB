//! Checks an X89 or X89B invoice against the X86 contract it bills, and lists
//! the lines of an invoice.

use crate::{
    At, Diagnostic, Document, Phase,
    bill::entry::{self, Entry, position_number},
    generated::central::{self, Element},
    rules::{self, Findings},
};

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
