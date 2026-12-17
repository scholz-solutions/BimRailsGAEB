//! Reads X86 and X87 contract terms for the order confirmation check.
//! It also derives the total of a `MarkupItem` from its surcharge operands.

use crate::Phase;
use crate::bill::entry::{self};
use crate::{
    At, Decimal, Diagnostic, Document,
    award::{
        Term, Terms,
        confirmation::{self, Contract, Line},
    },
    generated::central::{self, Element},
    locations::Source,
    model::{Trail, walk},
};
use bigdecimal::BigDecimal;

/// The total of a markup item from its surcharge operands.
pub(in crate::translator) fn surcharge(item: &central::MarkupItem) -> Option<BigDecimal> {
    Some(crate::pricing::surcharge(
        item.it_markup.as_ref()?.value(),
        item.markup.as_ref()?,
        item.discount_pcnt.as_ref(),
    ))
}

// The child elements with simple content of an element, by name.
fn add(terms: &mut Terms, element: Element<'_>, keys: Option<&str>) {
    let at = element.at();
    element.values(&mut |name, text| {
        if !name.is_empty() && keys.is_none_or(|k| k.split_whitespace().any(|n| n == name)) {
            terms.insert(
                name.to_owned(),
                (At::child(at, name), super::term(name, text.to_owned())),
            );
        }
    });
}

fn line(
    trail: &Trail<'_>,
    entry: entry::Entry<'_>,
    amended: bool,
    src: Source<'_>,
) -> Result<Line, Diagnostic> {
    let number = entry::position_number(trail, entry, src)?;
    let at = entry.at();
    let (element, name) = match entry {
        entry::Entry::Item(x) => (Element::Item(x), "Item"),
        entry::Entry::Markup(x) => (Element::MarkupItem(x), "MarkupItem"),
    };
    let mut terms = Terms::new();
    terms.insert("kind".into(), (At::of(at), Term::Text(name.to_owned())));
    add(&mut terms, element, None);
    if let Some(item) = entry.markup()
        && item.it.is_none()
        && let Some(total) = surcharge(item)
    {
        terms.insert(
            "IT".into(),
            (At::of(at), Term::Number(Decimal::calculated(total))),
        );
    }
    let supplement = amended
        && trail
            .iter()
            .rev()
            .find_map(|(_, e)| match e {
                Element::Item(x) => x.co_no.as_ref(),
                Element::MarkupItem(x) => x.co_no.as_ref(),
                Element::BoQCtgy(x) => x.co_no.as_ref(),
                _ => None,
            })
            .and_then(|n| entry::whole::<u16>(Some(n)))
            .and_then(crate::bill::SupplementNumber::new)
            .is_some();
    Ok(Line {
        number,
        offset: at.start(),
        supplement,
        terms,
    })
}

fn terms(doc: &Document) -> Result<Contract, Diagnostic> {
    let profile = doc.identified()?;
    let src = doc.source();
    let root = doc
        .central()
        .and_then(central::Root::gaeb)
        .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
    let award = root
        .award
        .as_deref()
        .ok_or_else(|| src.error(At::of(root.at), "gaeb.missing", "missing Award"))?;
    let mut header = Terms::new();
    if let Some(p) = &root.prj_info {
        add(&mut header, Element::PrjInfo(p), Some("NamePrj PrjID"));
    }
    if let Some(i) = &award.award_info {
        add(&mut header, Element::AwardInfo(i), Some("BoQID Cur"));
    }
    if let Some(i) = award.boq.as_ref().and_then(|b| b.boq_info.as_deref()) {
        add(&mut header, Element::BoQInfo(i), Some("Name"));
    }
    let amended = profile.version.translator().bill.supplements;
    let mut lines = Vec::new();
    let mut failure = None;
    walk("Award", Element::Award(award), &mut |trail| {
        if failure.is_none()
            && let Some(entry) = entry::Entry::of(trail)
        {
            match line(trail, entry, amended, src) {
                Ok(l) => lines.push(l),
                Err(e) => failure = Some(e),
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    Ok(Contract {
        offset: award.at.start(),
        header,
        lines,
    })
}

impl crate::Translated<'_, crate::central::Award> {
    /// Check X87 project and main-contract positions against this X86.
    ///
    /// # Errors
    /// Requires an identifiable X86/X87 pair and complete position numbers.
    pub fn check_confirmation(&self, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = reply.identified()?;
        if source.phase != Phase::X86 || target.phase != Phase::X87 {
            return Err(Diagnostic::unlocated("gaeb.phase", "expected X86 and X87").into());
        }
        let issues = reply.report(confirmation::check(&terms(self.source)?, &terms(reply)?));
        Ok(Document::with_header(issues, reply, &[self.source]))
    }
}
