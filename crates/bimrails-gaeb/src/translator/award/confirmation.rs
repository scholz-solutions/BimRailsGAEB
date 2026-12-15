use super::{child, position_number, required, text};
use crate::{
    Decimal, Diagnostic, Document,
    award::confirmation::{self, Contract, Line, Terms},
    profiles::decimal_name,
    translator::{Node, parse, scalar},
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
    let n = decimal_name(name).and_then(|_| Decimal::parse(&text));
    let value = n.map_or(text, |v| v.value().normalized().to_plain_string());
    terms.insert(name.to_owned(), (node.range().start, value));
}

fn line(node: Node<'_, '_>, ns: &str, amended: bool) -> Result<Line, Diagnostic> {
    let number = position_number(node, ns)?;
    let offset = node.range().start;
    let mut terms = Terms::new();
    terms.insert("kind".into(), (offset, node.tag_name().name().to_owned()));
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
        terms.insert("IT".into(), (offset, total.normalized().to_plain_string()));
    }
    let supplement = amended
        && node
            .ancestors()
            .filter(|n| matches!(n.tag_name().name(), "Item" | "MarkupItem" | "BoQCtgy"))
            .find_map(|n| text(n, "CONo").and_then(|s| s.trim().parse::<u16>().ok()))
            .is_some_and(|v| (1..999).contains(&v));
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
    let xml = parse(doc.as_bytes())?;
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
        .map(|node| line(node, ns, profile.version != "3.1"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Contract {
        offset: award.range().start,
        header,
        lines,
    })
}

impl Document {
    /// Check X87 project and main-contract positions against this X86.
    ///
    /// # Errors
    /// Requires an identifiable X86/X87 pair and complete position numbers.
    pub fn check_confirmation(&self, reply: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let source = self.identified()?;
        let target = reply.identified()?;
        if source.phase != "86" || target.phase != "87" {
            return Err(reply.at(0, "gaeb.phase", "expected X86 and X87".into()));
        }
        Ok(confirmation::check(&terms(self)?, &terms(reply)?)
            .into_iter()
            .map(|e| reply.at(e.offset, e.code, e.message))
            .collect())
    }
}
