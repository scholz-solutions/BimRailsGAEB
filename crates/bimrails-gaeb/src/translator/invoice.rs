use super::{
    Node,
    award::{child, position_number, required, text},
    parse,
};
use crate::{
    Decimal, Diagnostic, Document, Profile,
    invoice::{Line, Statement},
    rules::invoice::{Observation, RULES},
};

fn positions<'a>(parent: Node<'a, 'a>, ns: &'static str) -> impl Iterator<Item = Node<'a, 'a>> {
    parent.descendants().filter(move |n| {
        (n.has_tag_name((ns, "Item")) || n.has_tag_name((ns, "MarkupItem")))
            && n.parent_element()
                .is_some_and(|p| p.has_tag_name((ns, "Itemlist")))
    })
}

fn change(n: Node<'_, '_>) -> Option<u16> {
    text(n, "CONo")?.trim().parse().ok()
}

fn approved(n: Node<'_, '_>) -> bool {
    text(n, "COStatus").as_deref() == Some("Approved")
}

fn amount(node: Node<'_, '_>) -> Option<(usize, Observation)> {
    let markup = node.tag_name().name() == "MarkupItem";
    let (base, rate) = if markup {
        ("ITMarkup", "Markup")
    } else {
        ("BillQty", "UP")
    };
    let number = |name| Decimal::parse(&text(node, name)?);
    let total = child(node, "IT")?;
    let discount = match child(node, "DiscountPcnt") {
        Some(_) => Some(number("DiscountPcnt")?),
        None => None,
    };
    Some((
        total.range().start,
        Observation::amount(
            markup,
            &number(base)?,
            &number(rate)?,
            discount.as_ref(),
            &number("IT")?,
        ),
    ))
}

pub(super) fn observe(root: Node<'_, '_>, profile: Profile) -> Vec<(usize, Observation)> {
    if profile.family != "Invoice" {
        return Vec::new();
    }
    positions(root, profile.namespace)
        .flat_map(|node| {
            let at = child(node, "COStatus").unwrap_or(node).range().start;
            let status = Observation::status(change(node), approved(node));
            std::iter::once((at, status)).chain(amount(node))
        })
        .collect()
}

fn project(doc: &Document, profile: Profile) -> Result<Statement, Diagnostic> {
    let xml = parse(doc.as_bytes())?;
    let family = required(xml.root_element(), profile.family)?;
    let ns = profile.namespace;
    let mut lines = vec![];
    for node in positions(family, ns) {
        let cancelled = text(node, "NotAppl").as_deref() == Some("Yes")
            || node.ancestors().any(|a| {
                a.has_tag_name((ns, "BoQCtgy")) && text(a, "NotApplBoQ").as_deref() == Some("Yes")
            });
        lines.push(Line {
            offset: node.range().start,
            number: position_number(node, ns)?,
            change: change(node),
            approved: approved(node),
            cancelled,
            markup: node.has_tag_name((ns, "MarkupItem")),
        });
    }
    Ok(Statement {
        offset: family.range().start,
        bill: child(family, "BoQ").is_some(),
        lines,
    })
}

impl Document {
    /// Check billed amounts, position numbers, cancellations and approvals against this X86.
    ///
    /// # Errors
    /// Requires X86 and X89 or X89B with identifiable position numbers.
    pub fn check_invoice(&self, reply: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let source = self.identified()?;
        let target = reply.identified()?;
        if source.phase != "86" || !matches!(target.phase, "89" | "89B") {
            return Err(reply.at(0, "gaeb.phase", "expected X86 and X89 or X89B".into()));
        }
        let findings = project(self, source)?.compare(&project(reply, target)?);
        let mut errors = vec![];
        crate::rules::check(
            target,
            RULES,
            super::located(&findings).chain(super::located(&reply.content.invoice)),
            |offset, code, message| errors.push(reply.at(offset, code, message)),
        );
        Ok(errors)
    }
}
