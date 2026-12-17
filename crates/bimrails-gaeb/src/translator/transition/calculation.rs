//! Import of X52 calculation data into an existing X80 (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).
use super::{
    Derivation,
    derive::{Derive, Row, rows, rows_mut},
};
use crate::{
    Diagnostic, Document, IssueData,
    generated::central as c,
    model,
    translator::{costs::cost_key, text::label},
};
use std::collections::{HashMap, HashSet};

pub(super) fn missing_bill() -> Diagnostic {
    Diagnostic::unlocated(
        "phase.bill",
        "expected existing X80 of same version (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2)",
    )
}

impl crate::Translated<'_, crate::central::Award> {
    /// Import X52 calculation data into this existing X80 (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).
    /// Replace approaches per position and cost key, retaining unmentioned costs.
    ///
    /// # Errors
    /// Rejects inconsistent calculations, conflicting cost types and invalid headers.
    pub fn import_calculation(
        &self,
        data: &IssueData<'_>,
        calculation: &Document,
    ) -> Result<Derivation, crate::Error> {
        let route = calculation.authorize(crate::transition::CALCULATION)?;
        let bill = self.source.identified()?;
        let costs = calculation.identified()?;
        if bill.phase != route.target || bill.version != costs.version {
            return Err(missing_bill().into());
        }
        if let Some(issue) = self.check_calculation(calculation)?.into_iter().next() {
            return Err(issue.into());
        }
        let mut derive = Derive::new(self.source, route, data)?;
        derive.keep_key()?;
        derive.header(None, None)?;
        let missing = |doc: &Document, name: &str| {
            doc.at(
                crate::At::from(0),
                "gaeb.missing",
                format!("missing {name}"),
            )
        };
        let other = calculation
            .central()
            .and_then(c::Root::gaeb)
            .and_then(|g| g.award.as_deref())
            .and_then(|a| a.boq.as_deref())
            .ok_or_else(|| missing(calculation, "Award/BoQ"))?;
        let Some(boq) = derive.award().and_then(|a| a.boq.as_deref_mut()) else {
            return Err(missing(self.source, "Award/BoQ").into());
        };
        if let (Some(left), Some(right)) = (boq.boq_info.as_deref_mut(), other.boq_info.as_deref())
        {
            types(self.source, calculation, left, right)?;
        }
        let mut quoted = HashMap::new();
        for (number, row) in rows(other.boq_body.as_deref()) {
            quoted.insert(number, row);
        }
        if let Some(body) = boq.boq_body.as_deref_mut() {
            let mut failure = None;
            rows_mut(body, &mut |number, row| {
                let row = match row {
                    c::ItemlistMember::Item(x) => c::ElementMut::Item(x),
                    c::ItemlistMember::MarkupItem(x) => c::ElementMut::MarkupItem(x),
                    _ => return,
                };
                if failure.is_none()
                    && let Some(item) = quoted.get(&number)
                    && let Err(e) = import(calculation, row, item)
                {
                    failure = Some(e);
                }
            });
            if let Some(e) = failure {
                return Err(e.into());
            }
        }
        derive.finish().map_err(Into::into)
    }
}

/// An element taken from the calculation: its origin names nothing in the X80.
fn foreign(mut element: c::ElementMut<'_>, name: &'static str) {
    model::walk_mut(name, element.reborrow(), &mut |_, part| {
        part.reborrow().forget_origin();
    });
}

/// Equal content, wherever it was read from.
fn same<T: Clone + PartialEq>(
    a: &T,
    b: &T,
    name: &'static str,
    wrap: fn(&mut T) -> c::ElementMut<'_>,
) -> bool {
    let (mut a, mut b) = (a.clone(), b.clone());
    foreign(wrap(&mut a), name);
    foreign(wrap(&mut b), name);
    a == b
}

fn types(
    bill: &Document,
    calculation: &Document,
    left: &mut c::BoQInfo,
    right: &c::BoQInfo,
) -> Result<(), Diagnostic> {
    let mut types = HashMap::new();
    for kind in &left.cost_type {
        if types.insert(cost_key(kind.key.as_deref()), kind).is_some() {
            return Err(bill.at(
                crate::At::of(kind.at),
                "cost.key-duplicate",
                "ambiguous cost type in X80".into(),
            ));
        }
    }
    let mut added = Vec::new();
    for kind in &right.cost_type {
        if let Some(original) = types.get(&cost_key(kind.key.as_deref())) {
            let description = match (&original.cost_description, &kind.cost_description) {
                (Some(a), Some(b)) => {
                    same(&**a, &**b, "CostDescription", |x| c::ElementMut::PMLText(x))
                }
                (a, b) => a.is_none() && b.is_none(),
            };
            if !description
                || original.cost_type_unit != kind.cost_type_unit
                || original.markup != kind.markup
            {
                return Err(calculation.at(
                    crate::At::of(kind.at),
                    "cost.conflict",
                    "cost type differs from existing X80 definition".into(),
                ));
            }
        } else {
            let mut kind = kind.clone();
            foreign(c::ElementMut::CostType(&mut kind), "CostType");
            added.push(kind);
        }
    }
    left.cost_type.extend(added);
    Ok(())
}

fn import(
    calculation: &Document,
    mut line: c::ElementMut<'_>,
    item: &Row<'_>,
) -> Result<(), Diagnostic> {
    if let (c::ElementMut::Item(line), Row::Item(item)) = (&mut line, item) {
        approaches(line, item);
    }
    let shared = match item {
        Row::Item(x) => c::Element::Item(x),
        Row::Markup(x) => c::Element::MarkupItem(x),
    };
    additions(calculation, line, shared)
}

fn approaches(line: &mut c::Item, item: &c::Item) {
    let keys: HashSet<_> = item
        .cost_approach
        .iter()
        .map(|t| cost_key(t.key.as_deref()))
        .collect();
    line.cost_approach
        .retain(|t| !keys.contains(&cost_key(t.key.as_deref())));
    for term in &item.cost_approach {
        let mut term = term.clone();
        foreign(c::ElementMut::CostApproach(&mut term), "CostApproach");
        line.cost_approach.push(term);
    }
}

fn mark(gap: &c::TextComplement) -> Option<(bool, String)> {
    gap.mark_lbl.as_ref().map(|m| {
        let (negative, digits) = label(m.lexical());
        (negative, digits.to_owned())
    })
}

fn bidder(gap: &c::TextComplement) -> bool {
    gap.kind.as_deref() == Some("Bidder")
}

// GAEB 3.2 §4.6.15, 3.3/3.4 §4.6.16 and tgTextComplement:
// numeric additions repeat their value in ComplBody. The caption and tail belong to the bill.
fn additions(
    calculation: &Document,
    mut line: c::ElementMut<'_>,
    item: c::Element<'_>,
) -> Result<(), Diagnostic> {
    let mut answers = Vec::new();
    model::walk("", item, &mut |trail| {
        if let Some(&(_, c::Element::TextComplement(answer))) = trail.last()
            && bidder(answer)
            && answer.empty.is_none()
        {
            answers.push(answer);
        }
    });
    if answers.is_empty() {
        return Ok(());
    }
    // A mark the bill uses twice answers no request.
    let mut requests: HashMap<Option<(bool, String)>, usize> = HashMap::new();
    model::walk_mut("", line.reborrow(), &mut |_, element| {
        if let c::ElementMut::TextComplement(gap) = element
            && bidder(gap)
        {
            let count = requests.entry(mark(gap)).or_default();
            *count = count.saturating_add(1);
        }
    });
    let mut chosen = HashMap::new();
    for &answer in &answers {
        let at = crate::At::of(answer.at);
        if requests.get(&mark(answer)) != Some(&1) {
            return Err(calculation.at(at, "cost.complement", "ambiguous bidder addition".into()));
        }
        if answer.compl_body.is_none() {
            return Err(calculation.at(at, "gaeb.missing", "missing ComplBody".into()));
        }
        chosen.insert(mark(answer), answer);
    }
    model::walk_mut("", line, &mut |_, element| {
        if let c::ElementMut::TextComplement(gap) = element
            && bidder(gap)
            && let Some(answer) = chosen.get(&mark(gap))
        {
            gap.empty = None;
            gap.compl_body_int.clone_from(&answer.compl_body_int);
            gap.compl_body_dec.clone_from(&answer.compl_body_dec);
            gap.compl_body.clone_from(&answer.compl_body);
            if let Some(x) = gap.compl_body_int.as_deref_mut() {
                foreign(c::ElementMut::ComplBodyInt(x), "ComplBodyInt");
            }
            if let Some(x) = gap.compl_body_dec.as_deref_mut() {
                foreign(c::ElementMut::ComplBodyDec(x), "ComplBodyDec");
            }
            if let Some(x) = gap.compl_body.as_deref_mut() {
                foreign(c::ElementMut::MLText(x), "ComplBody");
            }
        }
    });
    Ok(())
}
