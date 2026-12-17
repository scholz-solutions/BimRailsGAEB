//! Checks of an X96 delivery or purchase against the X96 call order or X94
//! quotation it was placed on. GAEB 3.1 §§4.3, 7.1, 3.2–3.4 §§3.3, 9.1.

use crate::{
    Diagnostic, Document,
    generated::central::Order,
    order::{delivery, purchase},
};

fn single<'a>(doc: &'a Document, message: &'static str) -> Result<&'a Order, Diagnostic> {
    super::order(doc)?.ok_or_else(|| Diagnostic::unlocated("order.phase", message))
}

// GAEB 3.1 §§4.3, 7.1, 3.2–3.4 §§3.3, 9.1: an X96 placed on one X94 quotation.
pub(super) fn check_purchase(
    doc: &Document,
    reply: &Document,
) -> Result<Vec<Diagnostic>, crate::Error> {
    const ONE: &str = "expected one X94 quotation and one X96 order (GAEB 3.1 §7.1, 3.2–3.4 §9.1)";
    Ok(purchase::compare(single(doc, ONE)?, single(reply, ONE)?)
        .into_iter()
        .map(|m| reply.located(m.offset, m.code, m.message.into()))
        .collect())
}

pub(super) fn check(doc: &Document, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
    const ONE: &str = "expected one X96 call order and delivery (GAEB 3.1 §7.1, 3.2–3.4 §9.1)";
    let source = single(doc, ONE)?;
    if !delivery::eligible(source) {
        return Err(Diagnostic::unlocated("order.phase", ONE).into());
    }
    Ok(delivery::compare(source, single(reply, ONE)?)
        .into_iter()
        .map(|m| reply.located(m.offset, m.code, m.message.into()))
        .collect())
}
