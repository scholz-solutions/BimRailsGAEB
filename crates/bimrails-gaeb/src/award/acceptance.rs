//! Checks an X86 award against the X83 invitation and the offer it accepts.
//! The translator supplies a `Record` for each of the three documents, and the expected
//! amounts and totals come from `contract::price` (GAEB 3.1 §4.3, 3.2–3.4 §3.3).
use super::{
    Award, Issue, PositionNumber, Term, Terms,
    complements::{Passage, links},
    contract::{Amount, Prices, price},
};
use crate::rules::generated as r;
use crate::{BusinessRule, Decimal, pricing::Adjustment};
use bigdecimal::BigDecimal;
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub(crate) struct Fields {
    pub offset: usize,
    pub terms: Terms,
    pub parts: Vec<Entry<u8>>,
    pub gaps: BTreeMap<String, (usize, Addition)>,
    pub omitted: bool,
}

pub(crate) struct Entry<K> {
    pub key: K,
    pub fields: Fields,
}

pub(crate) struct Addition {
    pub surrounding: [String; 2],
    pub answer: Option<[String; 3]>,
}

pub(crate) struct Record {
    pub passages: Vec<Passage>,
    pub additions: HashMap<usize, Addition>,
    pub header: Fields,
    pub contractor: Fields,
    pub owner: Fields,
    pub items: Vec<Entry<PositionNumber>>,
    pub groups: Vec<Entry<Vec<String>>>,
    pub adjustments: Vec<Option<Adjustment>>,
}

impl Fields {
    fn term(&self, key: &str) -> Option<&Term> {
        self.terms.get(key).map(|(_, v)| v)
    }

    fn get(&self, key: &str) -> Option<&str> {
        match self.term(key)? {
            Term::Text(s) => Some(s),
            Term::Number(n) => Some(n.lexical()),
        }
    }

    fn decimal(&self, key: &str) -> Option<&Decimal> {
        match self.term(key)? {
            Term::Number(value) => Some(value),
            Term::Text(_) => None,
        }
    }

    fn location(&self, key: &str) -> crate::At {
        self.terms
            .get(key)
            .map_or(self.offset.into(), |(at, _)| *at)
    }

    fn number(&self, key: &str) -> Option<&BigDecimal> {
        self.decimal(key).map(Decimal::value)
    }
}

#[derive(Default)]
struct Findings(Vec<Issue>);

impl Findings {
    fn mismatch(&mut self, actual: &Fields, key: &str, rule: &BusinessRule) {
        self.0.push(Issue::found(
            actual.location(key),
            rule,
            &format!("inconsistent {key}"),
        ));
    }

    fn fields(&mut self, actual: &Fields, expected: &Fields, keys: &str, rule: &BusinessRule) {
        for key in keys.split_ascii_whitespace() {
            if actual.term(key) != expected.term(key) {
                self.mismatch(actual, key, rule);
            }
        }
    }

    fn subset(&mut self, actual: &Fields, expected: &Fields, prefix: &str, rule: &BusinessRule) {
        for key in expected.terms.keys().filter(|k| k.starts_with(prefix)) {
            if actual.term(key) != expected.term(key) {
                self.mismatch(actual, key, rule);
            }
        }
    }

    fn header(&mut self, request: &Record, bid: &Record, order: &Record) {
        self.subset(&order.header, &request.header, "", &r::AWARD_PROJECT);
        self.subset(&order.owner, &request.owner, "", &r::AWARD_OWNER);
        self.subset(&order.contractor, &bid.contractor, "", &r::AWARD_CONTRACTOR);
    }

    fn passages(
        &mut self,
        source: &Award,
        prices: &Award,
        request: &Record,
        bid: &Record,
        order: &Record,
    ) {
        for link in links(&source.passages, &order.passages) {
            if let Some(at) = link.target
                && let (Some(old), Some(new)) = (
                    request.additions.get(&link.source),
                    order.additions.get(&at),
                )
                && old.surrounding != new.surrounding
            {
                self.0.push(Issue::found(
                    at,
                    &r::AWARD_DESCRIPTION,
                    "bidder caption or tail changed",
                ));
            }
        }
        for link in links(&prices.passages, &order.passages) {
            let Some(answer) = bid
                .additions
                .get(&link.source)
                .and_then(|v| v.answer.as_ref())
            else {
                continue;
            };
            let ordered = link
                .target
                .and_then(|at| order.additions.get(&at))
                .and_then(|v| v.answer.as_ref());
            if ordered != Some(answer) {
                self.0.push(Issue::found(
                    link.target.or(link.carrier).unwrap_or(order.header.offset),
                    &r::AWARD_COMPLEMENT,
                    "missing or changed bidder addition",
                ));
            }
        }
    }

    fn indexed(&mut self, actual: &Fields, expected: &Fields, prefix: &str, rule: &BusinessRule) {
        self.subset(actual, expected, prefix, rule);
        for key in actual
            .terms
            .keys()
            .filter(|k| k.starts_with(prefix) && !expected.terms.contains_key(*k))
        {
            self.mismatch(actual, key, rule);
        }
    }

    fn supplement(&mut self, source: &Fields, actual: &Fields) {
        use crate::rules::items::award_status;
        let number = |item: &Fields| item.get("CONo")?.trim().parse::<u16>().ok();
        let original = number(source);
        if original != number(actual) {
            self.mismatch(actual, "CONo", &r::AWARD_SUPPLEMENT);
        }
        if original
            .and_then(crate::bill::SupplementNumber::new)
            .is_some()
            && !actual.get("COStatus").is_some_and(award_status)
        {
            self.mismatch(actual, "COStatus", &r::AWARD_SUPPLEMENT);
        }
    }

    fn line(&mut self, source: &Fields, quote: &Fields, actual: &Fields) {
        self.supplement(source, actual);
        self.detail(source, quote, actual);
        self.indexed(actual, source, "QtySplit/", &r::AWARD_QUANTITY);
        if source.parts.is_empty() && actual.parts.is_empty() {
            return;
        }
        let aligned = align(
            &source.parts,
            &actual.parts,
            actual.offset,
            "SubDescr",
            self,
        );
        let parts: HashMap<_, _> = quote.parts.iter().map(|p| (p.key, &p.fields)).collect();
        let empty = Fields::default();
        for (requested, ordered) in source.parts.iter().zip(aligned) {
            let Some(ordered) = ordered else { continue };
            let quoted = parts.get(&requested.key).copied().unwrap_or(&empty);
            self.detail(&requested.fields, quoted, ordered);
        }
    }

    // GAEB 2008-001, OZ 1.10.10.50: Empty in X84 retains the issuer's placeholder.
    fn additions(&mut self, source: &Fields, quote: &Fields, actual: &Fields) {
        for (key, (at, ordered)) in &actual.gaps {
            let Some((_, original)) = source.gaps.get(key) else {
                self.0.push(Issue::found(
                    *at,
                    &r::AWARD_COMPLEMENT,
                    "unexpected bidder addition",
                ));
                continue;
            };
            if original.surrounding != ordered.surrounding {
                self.mismatch(actual, "Description", &r::AWARD_DESCRIPTION);
            }
            let answer = quote
                .gaps
                .get(key)
                .and_then(|(_, addition)| addition.answer.as_ref());
            if ordered.answer.as_ref() != answer.or(original.answer.as_ref()) {
                self.0.push(Issue::found(
                    *at,
                    &r::AWARD_COMPLEMENT,
                    "bidder addition changed",
                ));
            }
        }
        for key in source.gaps.keys() {
            if !actual.gaps.contains_key(key) {
                self.0.push(Issue::found(
                    actual.offset,
                    &r::AWARD_COMPLEMENT,
                    "missing bidder addition",
                ));
            }
        }
    }

    fn detail(&mut self, source: &Fields, quote: &Fields, actual: &Fields) {
        self.fields(
            actual,
            source,
            "kind NotAppl AlterBidStatus MarkupType MarkupIt UPBkdn QtyTBD SubDNo QtySpec UPSpec SumDescr LumpSumItem HourIt",
            &r::AWARD_POSITION);
        self.fields(actual, source, "QU", &r::AWARD_UNIT);
        let quantity = if source.get("QtyTBD") == Some("Yes") {
            quote
        } else {
            source
        };
        self.fields(actual, quantity, "Qty", &r::AWARD_QUANTITY);
        self.fields(actual, source, "Description", &r::AWARD_DESCRIPTION);
        self.additions(source, quote, actual);
        self.fields(
            actual,
            quote,
            "UP UP110 Markup DiscountPcnt",
            &r::AWARD_PRICE,
        );
        self.fields(
            actual,
            quote,
            "UPComp1 UPComp2 UPComp3 UPComp4 UPComp5 UPComp6",
            &r::AWARD_COMPONENTS,
        );
    }

    fn execution(&mut self, source: &Fields, actual: &Fields) -> bool {
        self.fields(actual, source, "Provis", &r::AWARD_PROVISIONAL);
        let provisional = source.get("Provis");
        let accepted = actual.get("ProvisAccpt");
        if accepted.is_some()
            && (provisional.is_none() || (accepted == Some("No") && actual.get("IT").is_some()))
        {
            self.mismatch(actual, "ProvisAccpt", &r::AWARD_PROVISIONAL);
        }
        accepted.map_or(provisional != Some("WithoutTotal"), |s| s == "Yes")
    }

    fn amounts(&mut self, actual: &Fields, amount: &Amount) {
        for (key, value) in [("IT", &amount.total), ("ITMarkup", &amount.basis)] {
            if actual.number(key) != value.as_ref() {
                self.mismatch(actual, key, &r::AWARD_AMOUNT);
            }
        }
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Net and VAT are arbitrary precision decimals rounded to cents"
    )]
    fn totals(&mut self, actual: &Fields, quote: &Fields, total: &BigDecimal, net: &BigDecimal) {
        self.fields(
            actual,
            quote,
            "DiscountPcnt DiscountAmt TotalLSUM VAT",
            &r::AWARD_TOTAL,
        );
        if (quote.get("Total").is_some() || actual.get("Total").is_some())
            && actual.number("Total") != Some(total)
        {
            self.mismatch(actual, "Total", &r::AWARD_TOTAL);
        }
        for key in ["TotAfterDisc", "TotalNet"] {
            if (quote.get(key).is_some() || actual.get(key).is_some())
                && actual.number(key) != Some(net)
            {
                self.mismatch(actual, key, &r::AWARD_TOTAL);
            }
        }
        if let Some(rate) = quote.decimal("VAT") {
            let vat = crate::pricing::surcharge(net, rate, None);
            let gross = net + &vat;
            for (key, value) in [("VATAmount", &vat), ("TotalGross", &gross)] {
                if (quote.get(key).is_some() || actual.get(key).is_some())
                    && actual.number(key) != Some(value)
                {
                    self.mismatch(actual, key, &r::AWARD_TOTAL);
                }
            }
        }
    }
}

// The same group number may occur in distinct sections. Each selected
// execution can contain several positions or several complete categories.
type ExecutionGroup = (bool, Vec<String>, String);

#[derive(Default)]
struct Elections<'a> {
    members: BTreeMap<ExecutionGroup, Vec<(u8, &'a Fields)>>,
}

impl<'a> Elections<'a> {
    fn include(
        &mut self,
        findings: &mut Findings,
        path: &[String],
        group: bool,
        source: &Fields,
        actual: &'a Fields,
    ) -> bool {
        let (key, serial) = if group {
            ("ALNBGroupNo", "ALNBSerNo")
        } else {
            ("ALNGroupNo", "ALNSerNo")
        };
        findings.fields(actual, source, key, &r::AWARD_ALTERNATIVE);
        findings.fields(actual, source, serial, &r::AWARD_ALTERNATIVE);
        let Some(id) = source.get(key) else {
            if actual.get("Accepted").is_some() {
                findings.mismatch(actual, "Accepted", &r::AWARD_ALTERNATIVE);
            }
            return true;
        };
        let number = source
            .get(serial)
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or_default();
        self.members
            .entry((group, path.to_vec(), id.to_owned()))
            .or_default()
            .push((number, actual));
        match actual.get("Accepted") {
            Some("AltAccept") => true,
            Some("BasReject") => false,
            _ => number == 0,
        }
    }

    fn verify(self, findings: &mut Findings) {
        for members in self.members.into_values() {
            let selected = members
                .iter()
                .find(|(n, f)| *n > 0 && f.get("Accepted") == Some("AltAccept"))
                .map(|(n, _)| *n);
            for (serial, actual) in members {
                let expected = match selected {
                    Some(_) if serial == 0 => Some("BasReject"),
                    Some(n) if serial == n => Some("AltAccept"),
                    _ => None,
                };
                if actual.get("Accepted") != expected {
                    findings.mismatch(actual, "Accepted", &r::AWARD_ALTERNATIVE);
                }
            }
        }
    }
}

#[expect(
    clippy::indexing_slicing,
    reason = "The output has one slot per enumerated request entry"
)]
fn align<'a, K: std::fmt::Debug + Eq + std::hash::Hash>(
    requested: &[Entry<K>],
    ordered: &'a [Entry<K>],
    offset: usize,
    kind: &str,
    findings: &mut Findings,
) -> Vec<Option<&'a Fields>> {
    let mut keys: HashMap<_, _> = requested
        .iter()
        .enumerate()
        .map(|(i, e)| (&e.key, i))
        .collect();
    let mut result = vec![None; requested.len()];
    let mut previous = None;
    for entry in ordered {
        let Some(i) = keys.remove(&entry.key) else {
            findings.mismatch(&entry.fields, kind, &r::AWARD_POSITION);
            continue;
        };
        if previous.is_some_and(|last| last > i) {
            findings.mismatch(
                &entry.fields,
                &format!("{kind} sequence"),
                &r::AWARD_POSITION,
            );
        }
        result[i] = Some(&entry.fields);
        previous = Some(i);
    }
    for entry in requested {
        if keys.contains_key(&entry.key) {
            findings.0.push(Issue::found(
                offset,
                &r::AWARD_POSITION,
                &format!("missing {kind} {:?}", entry.key),
            ));
        }
    }
    result
}

fn groups(
    request: &Record,
    bid: &Record,
    order: &Record,
    mut prices: Prices,
    findings: &mut Findings,
) {
    let mut choices = Elections::default();
    let aligned = align(
        &request.groups,
        &order.groups,
        order.header.offset,
        "OZ",
        findings,
    );
    for (((entry, quote), actual), adjustment) in request
        .groups
        .iter()
        .zip(&bid.groups)
        .zip(aligned)
        .zip(&bid.adjustments)
        .rev()
    {
        let Some(actual) = actual else { continue };
        findings.supplement(&entry.fields, actual);
        findings.fields(
            actual,
            &entry.fields,
            "LblTx NotApplBoQ",
            &r::AWARD_DESCRIPTION,
        );
        let path = entry.key.split_last().map_or(&[][..], |(_, p)| p);
        let chosen = choices.include(findings, path, true, &entry.fields, actual)
            && entry.fields.get("NotApplBoQ") != Some("Yes");
        if let Some((total, net)) = prices.close(entry.key.clone(), chosen, adjustment.as_ref()) {
            findings.totals(actual, &quote.fields, &total, &net);
        }
    }
    choices.verify(findings);
}

pub(crate) fn check(
    terms: &Award,
    prices: &Award,
    request: &Record,
    bid: &Record,
    order: &Record,
) -> Vec<Issue> {
    let mut findings = Findings::default();
    findings.header(request, bid, order);
    findings.passages(terms, prices, request, bid, order);
    let aligned = align(
        &request.items,
        &order.items,
        order.header.offset,
        "OZ",
        &mut findings,
    );
    let mut terms = terms.clone();
    let mut choices = Elections::default();
    for (((line, entry), quote), actual) in terms
        .positions
        .iter_mut()
        .zip(&request.items)
        .zip(&bid.items)
        .zip(&aligned)
    {
        let Some(actual) = actual else { continue };
        findings.line(&entry.fields, &quote.fields, actual);
        let selected = choices.include(
            &mut findings,
            &entry.key.categories,
            false,
            &entry.fields,
            actual,
        );
        let accepted = findings.execution(&entry.fields, actual);
        line.unit_only =
            entry.fields.get("AlterBidStatus") == Some("N/A") || !(selected && accepted);
        if actual.omitted
            && let Some(id) = line.entry.id()
        {
            terms.omitted.insert(id.to_owned());
        }
    }
    choices.verify(&mut findings);
    let expected = price(&terms, prices);
    for (actual, amount) in aligned.into_iter().zip(&expected.lines) {
        if let Some(actual) = actual {
            findings.amounts(actual, amount);
        }
    }
    groups(request, bid, order, expected, &mut findings);
    findings.0
}
