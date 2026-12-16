//! Reads X86 and X87 contract terms for the order confirmation check.
//! It also derives the total of a `MarkupItem` from its surcharge operands.

use super::{child, position_number, required, text};
use crate::{
    Decimal, Diagnostic, Document,
    award::{
        Term, Terms,
        confirmation::{self, Contract, Line},
    },
    translator::{Node, fields::change_number, parse, scalar},
};
use bigdecimal::BigDecimal;

pub(in crate::translator) fn surcharge(node: Node<'_, '_>) -> Option<BigDecimal> {
    let number = |name| text(node, name).as_deref().and_then(Decimal::parse);
    let discount = if child(node, "DiscountPcnt").is_some() {
        Some(number("DiscountPcnt")?)
    } else {
        None
    };
    Some(crate::pricing::surcharge(
        number("ITMarkup")?.value(),
        &number("Markup")?,
        discount.as_ref(),
    ))
}

fn add(terms: &mut Terms, node: Node<'_, '_>) {
    let name = node.tag_name().name();
    let Some(text) = scalar(node) else { return };
    let value = super::term(name, text);
    terms.insert(name.to_owned(), (node.range().start, value));
}

fn line(node: Node<'_, '_>, ns: &str, amended: bool) -> Result<Line, Diagnostic> {
    let number = position_number(node, ns)?;
    let offset = node.range().start;
    let mut terms = Terms::new();
    terms.insert(
        "kind".into(),
        (offset, Term::Text(node.tag_name().name().to_owned())),
    );
    for field in node
        .children()
        .filter(|n| n.is_element() && n.tag_name().namespace() == Some(ns))
    {
        if !field.children().any(|n| n.is_element()) {
            add(&mut terms, field);
        }
    }
    if node.has_tag_name((ns, "MarkupItem"))
        && child(node, "IT").is_none()
        && let Some(total) = surcharge(node)
    {
        terms.insert(
            "IT".into(),
            (offset, Term::Number(Decimal::calculated(total))),
        );
    }
    let supplement = amended
        && node
            .ancestors()
            .filter(|n| matches!(n.tag_name().name(), "Item" | "MarkupItem" | "BoQCtgy"))
            .find_map(change_number)
            .and_then(crate::bill::SupplementNumber::new)
            .is_some();
    Ok(Line {
        number,
        offset,
        supplement,
        terms,
    })
}

fn terms(doc: &Document) -> Result<Contract, Diagnostic> {
    let profile = doc.identified()?;
    let ns = profile.namespace;
    let xml = parse(doc)?;
    let root = xml.root_element();
    let award = required(root, "Award")?;
    let mut header = Terms::new();
    for (parent, keys) in [
        (child(root, "PrjInfo"), "NamePrj PrjID"),
        (child(award, "AwardInfo"), "BoQID Cur"),
        (
            child(award, "BoQ").and_then(|n| child(n, "BoQInfo")),
            "Name",
        ),
    ] {
        if let Some(node) = parent {
            for key in keys.split_whitespace() {
                if let Some(field) = child(node, key) {
                    add(&mut header, field);
                }
            }
        }
    }
    let lines = award
        .descendants()
        .filter(|n| {
            (n.has_tag_name((ns, "Item")) || n.has_tag_name((ns, "MarkupItem")))
                && n.parent_element()
                    .is_some_and(|p| p.has_tag_name((ns, "Itemlist")))
        })
        .map(|node| line(node, ns, profile.version.translator().bill.supplements))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Contract {
        offset: award.range().start,
        header,
        lines,
    })
}

impl crate::Translated<'_, crate::Award> {
    /// Check X87 project and main-contract positions against this X86.
    ///
    /// # Errors
    /// Requires an identifiable X86/X87 pair and complete position numbers.
    pub fn check_confirmation(&self, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = reply.identified()?;
        if source.phase != "86" || target.phase != "87" {
            return Err(Diagnostic::unlocated("gaeb.phase", "expected X86 and X87").into());
        }
        let issues = reply.report(confirmation::check(&terms(self.source)?, &terms(reply)?));
        Ok(Document::with_header(issues, reply, &[self.source]))
    }
}
