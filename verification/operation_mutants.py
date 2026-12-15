"""One isolated expression mutation per process and affected public operation."""

import argparse
import json
import os
import sys
from pathlib import Path

from corpus import verify_corpus
from mutation_runner import SELECTOR, build, exercise

MUTATIONS = [
    ("invoices", "invoice", "original.cancelled", "false"),
    ("invoices", "invoice", "original.supplement() != line.supplement()", "false"),
    ("invoices", "rules/invoice", "declared.value() != &expected", "false"),
    ("invoices", "pricing", "&before_discount * factor", "raw * factor"),
    ("billing", "invoice", "facts.status.cancelled", "false"),
    (
        "billing",
        "invoice",
        'status.change_status.as_deref() != Some("Approved")',
        "false",
    ),
    ("billing", "invoice", "!q.fits(11, 3)", "false"),
    ("billing", "invoice", "supplied != quantities.len()", "false"),
    ("calculations", "rules/costs", "expected != actual", "false"),
    ("calculations", "rules/costs", "!labels.remove(&label)", "false"),
    ("alternatives", "award/alternative", "!permission && !self.permitted", "false"),
    (
        "alternatives",
        "award/alternative",
        "expected.is_some_and(|v| v != name)",
        "false",
    ),
    (
        "alternative_awards",
        "translator/transition/resolution",
        'Some("Yes")',
        'Some("No")',
    ),
    ("time_contract", "award/framework", "prev > index", "false"),
    ("time_contract", "award/call_off", "line.kind != row.kind", "false"),
    ("time_contract", "award/call_off", "self.lines.is_empty()", "false"),
    (
        "reb_editions",
        "measurement",
        " amount.with_scale_round(3, RoundingMode::HalfUp)",
        "amount.clone()",
    ),
    ("reb_editions", "measurement", "!graph.addresses.contains_key(*key)", "false"),
    ("handles", "translator/edits/editor", "Arc::weak_count(&link.token) > 0", "false"),
    ("tree_edits", "translator/edits", 'd.code.starts_with("oz.")', "false"),
    ("bid_headers", "award", "request.currency != bid.currency", "false"),
    ("bid_headers", "award", "request.project_id != bid.project_id", "false"),
    ("bids", "award", "cents - count / 2", "cents"),
    ("bids", "award", "cents + count / 2", "cents"),
    ("bids", "award", "maximum.max(amount)", "maximum.min(amount)"),
    ("markup", "pricing", "self.all.as_ref()", "self.marked.as_ref()"),
    ("markup", "pricing", "self.after_markup = true", "self.after_markup = false"),
    ("markup", "rules/structure", "self.all.mixed", "false"),
    ("markup", "rules/structure", "self.marked.mixed", "false"),
    ("markup", "rules/structure", "rates.mixed", "false"),
    ("sustainability", "rules/sustainability", "negative(v)", "false"),
    ("sustainability", "rules/sustainability", "!valid_url(s)", "false"),
    ("sustainability", "award/sustainability", "!stages.contains(stage)", "false"),
    ("sustainability", "award/sustainability", "data.value.is_none()", "false"),
    (
        "lot_edits",
        "translator/edits",
        "!unchanged.contains(&(d.line, d.column))",
        "false",
    ),
    (
        "calculations",
        "translator/transition/calculation",
        "member(original, tag).map(content) != member(kind, tag).map(content)",
        "false",
    ),
    ("encoding", "translator/utf16", "usize::from(b >= 0xf0)", "0"),
    (
        "encoding",
        "translator",
        "encoded.offset(&doc.bytes, field.offset)",
        "field.offset",
    ),
    (
        "encoding_edits",
        "translator/conversion",
        "doc.original_offset(loss.offset)",
        "loss.offset",
    ),
    (
        "encoding_edits",
        "translator/rewrite",
        "doc.original_offset(edit.range.end)",
        "edit.range.end",
    ),
    ("invoices", "invoice", "unit != ordered", "false"),
    ("invoices", "invoice", "&expected.after_discount != total.value()", "false"),
    (
        "invoices",
        "invoice",
        "crate::pricing::line_amounts(quantity, price, discount.as_ref())",
        "crate::pricing::line_amounts(quantity, price, None)",
    ),
    ("reconcile", "translator/reconcile", "self.overrides()?", "HashMap::new()"),
    (
        "reconcile",
        "translator/reconcile",
        "overrides.insert(id, extra).is_some()",
        "{overrides.insert(id, extra); false}",
    ),
    ("bvbs_tender", "award/bid_amounts", "value.value() != actual", "false"),
    ("bvbs_tender", "award/bid_amounts", "sums.adjust(adjustment)", "()"),
    ("bvbs_tender", "award/bid_amounts", "(&self.net, net)", "(&None, net)"),
    ("moving", "translator/edits", "current.unwrap_or_default() == uri", "true"),
    (
        "moving",
        "translator/edits/append",
        "scoped(value, scope, origin, needs_container)",
        "std::borrow::Cow::Borrowed(value)",
    ),
    ("bid_headers", "award", "request.comment_permission.is_none()", "false"),
    (
        "bid_comments",
        "award/preparation",
        "award.comment_permission.is_none()",
        "false",
    ),
    ("bid_comments", "award/preparation", "entries.clone()", "Vec::new()"),
    (
        "bvbs_tender",
        "award/bid_amounts",
        "value.value() != &(&gross - &sums.net)",
        "false",
    ),
    ("bvbs_tender", "award/bid_amounts", "value.value() != &gross", "false"),
    ("bvbs_tender", "award/bid_amounts", "&base != part.net.value()", "false"),
    ("bvbs_tender", "award/bid_amounts", "part.amount.value() != &tax", "false"),
    (
        "bid_discounts",
        "award/preparation",
        "discount.is_some() && position.markup.is_none() && unit_price.is_none()",
        "false",
    ),
    ("bid_discounts", "award/preparation", "input.discount.clone()", "None"),
    ("bid_discounts", "translator/transition/bid", "!d.fits(digits, scale)", "false"),
    (
        "bid_discounts",
        "translator/transition/alternative",
        "line.discount.as_ref().map(crate::Decimal::lexical)",
        "None",
    ),
    (
        "bvbs_text",
        "translator/issue",
        '["Time", "ProgName", "Certific"]',
        '["Time","ProgName","TimeX"]',
    ),
    (
        "conversion_headers",
        "translator/conversion/namespaces",
        "self.active.entry(name.to_owned()).or_default().push(range)",
        "{ self.active.entry(name.to_owned()).or_default().push(range); self.reference(name) }",
    ),
    (
        "conversion_headers",
        "translator/conversion/identity",
        "reference(raw, digit).ok_or_else(error)?",
        "char::from(digit).to_string()",
    ),
    (
        "conversion_headers",
        "translator/conversion/identity",
        "span.range.start + raw.len() - raw.trim_ascii_start().len()",
        "span.range.start",
    ),
    ("conversion_headers", "translator/conversion/identity", "value != new", "false"),
    ("purchase_calls", "order/delivery", "amount.value() <= limit.value()", "true"),
    (
        "purchase_calls",
        "order/delivery",
        "amount.value() > &bigdecimal::BigDecimal::from(0)",
        "true",
    ),
    ("purchase_calls", "order/delivery", "v.0 != DELIVERY", "false"),
    (
        "purchase_calls",
        "order/delivery",
        "self.header.number.as_ref() != reply.reference.as_ref().map(|v| &v.0)",
        "false",
    ),
    ("purchase_calls", "order/delivery", "v != value", "false"),
    (
        "purchase_calls",
        "translator/transition/supplier",
        'fields.push(("RepOrder", Some(id)))',
        "()",
    ),
    ("markup_changes", "rules/contents", 's != "Filed"', "false"),
    ("markup_changes", "rules/contents", 's != "Offered"', "false"),
    (
        "markup_changes",
        "rules/contents",
        "!award_status(s)",
        "false",
    ),
    ("supplements", "award/supplement", "(1..999).contains(v)", "true"),
    (
        "supplements",
        "translator/transition/supplement",
        "!requested.contains(reference(link)?)",
        "false",
    ),
    (
        "supplements",
        "translator/transition/supplement",
        "selected.numbers.contains(&number)",
        "true",
    ),
    ("supplement_awards", "award/acceptance", "original != number(actual)", "false"),
    (
        "supplement_awards",
        "award/acceptance",
        '!actual.get("COStatus").is_some_and(award_status)',
        "false",
    ),
    ("supplement_awards", "award/contract", "!award_status(status)", "false"),
    (
        "supplement_awards",
        "award/contract",
        'issue.code == "phase.supplement"',
        "false",
    ),
    ("bid_intent", "rules", "!i.status.not_offered && i.unit_price.is_none()", "false"),
    ("bid_intent", "award/preparation", "data.not_offered.contains(id)", "false"),
    ("bid_intent", "award", "self.not_offered", "false"),
    ("bid_intent", "award", "rule.rejects(profile, &p.item.facts)", "false"),
    ("bid_intent", "translator/transition/bid", "offer.not_offered", "false"),
    ("price_breakdown", "translator", "!price.components.is_empty()", "false"),
    ("price_breakdown", "translator/structure", "!labels[i]", "false"),
    ("handles", "translator/edits/editor", "bindings.as_bytes()", 'b"" as &[u8]'),
    ("invoice_lump", "invoice", "exceeds_lump_sum(value)", "false"),
    ("invoice_lump", "invoice", "exceeds_lump_sum(q)", "false"),
    (
        "invoice_lump",
        "rules",
        "quantity.value() > &BigDecimal::from(1)",
        "quantity.value() >= &BigDecimal::from(1)",
    ),
    (
        "bill_summary",
        "translator/transition/billing",
        "BILL.rejects(self.target.profile.rules(), &Observation::Bill(true, false))",
        "false",
    ),
    (
        "bill_summary",
        "translator/transition/billing",
        "self.skipped.insert(bill)",
        "false",
    ),
    ("invoice_markup", "invoice/markup", "stated.value() != base", "false"),
    (
        "invoice_markup",
        "invoice/markup",
        "surcharge(base, rate.as_ref()?, discount.as_ref()) != 0",
        "false",
    ),
    ("invoice_markup", "invoice/markup", "reference.quantity.is_some()", "false"),
    (
        "invoice_markup",
        "translator/invoice",
        'text(node, "MarkupIt").as_deref() == Some("Yes")',
        "false",
    ),
    (
        "invoice_markup",
        "invoice/markup",
        "amounts.get(reference.id.as_str()).copied()",
        "None",
    ),
    ("cost_approaches", "cost", "mills(value?) * factor", "mills(value?)"),
    (
        "cost_approaches",
        "cost",
        "numerator.abs() + &denominator / 2u8",
        "numerator.abs()",
    ),
    (
        "cost_approaches",
        "cost",
        "numerator.is_negative() != qty.is_negative()",
        "false",
    ),
    ("cost_approaches", "cost", "factor.is_zero()", "false"),
    (
        "cost_approaches",
        "translator/costs",
        'text(node, "CostApproachQU")',
        "None::<String>",
    ),
    ("cost_approaches", "translator/costs", "catalog.get(key)?.clone()", "None"),
    ("subnumbers", "rules/structure", "ordinal != actual", "false"),
    ("subnumbers", "translator/structure", 'child(item, "RefRNo").is_some()', "false"),
    (
        "subnumbers",
        "rules/structure",
        "*self.provisional_total.get_or_insert(total) != total",
        "false",
    ),
    (
        "subnumbers",
        "translator/structure",
        "layout.provisional(offset, false)",
        "layout.provisional(offset, true)",
    ),
    ("sustainability", "rules/sustainability", "!user.contains(['[', ']'])", "true"),
    (
        "sustainability",
        "rules/sustainability",
        "ip.parse::<std::net::Ipv6Addr>().is_ok()",
        "false",
    ),
    ("item_digits", "rules/digits", "*n > 8", "*n >= 8"),
    ("item_digits", "rules/digits", "*n > 10", "*n > 12"),
    ("item_digits", "rules/digits", "*n > 11", "*n >= 11"),
    ("cost_approaches", "translator/costs", "key.contains(whitespace)", "false"),
    ("section_bids", "award/preparation/sections", "adjustment.as_ref()", "None"),
    ("section_bids", "award/preparation", "&total.net", "&total.total"),
    (
        "section_bids",
        "translator/transition/bid",
        "row.net.to_plain_string()",
        "row.total.to_plain_string()",
    ),
    ("section_bids", "translator/transition/bid", "!rate.fits(digits, scale)", "false"),
    ("section_bids", "translator/transition/bid", "!d.fits(13, 2)", "false"),
    (
        "section_bids",
        "award/preparation/sections",
        "used.len() != data.section_discounts.len() + data.section_amounts.len()",
        "false",
    ),
    ("invoice_totals", "rules/invoice", "v.value() != &sum", "false"),
    ("invoice_totals", "rules/invoice", "v.value() != &net", "false"),
    ("invoice_totals", "rules/invoice", "change.apply(&sum)", "sum.clone()"),
    ("invoice_totals", "rules/invoice", "sum + value?", "sum - value?"),
    (
        "invoice_totals",
        "translator/invoice",
        "computed.remove(&row.range().start)",
        "None",
    ),
    ("remark_answers", "award/complements", "self.id != reply.id", "false"),
    ("remark_answers", "award/complements", "!expected.remove(&label(key))", "false"),
    ("remark_answers", "award/complements", "expected.contains(&label(key))", "false"),
    ("remark_answers", "award/complements", "!part.optional", "true"),
    ("remark_answers", "translator/transition/bid", 'node.attribute("ID")', "None"),
    ("remark_answers", "award/complements", "&description.id", "&None::<String>"),
    (
        "remark_answers",
        "award/acceptance",
        "old.surrounding != new.surrounding",
        "false",
    ),
    ("remark_answers", "award/acceptance", "ordered != Some(answer)", "false"),
    ("remark_answers", "award/complements", "queue.len() > *needed", "false"),
    (
        "remark_answers",
        "translator/transition/contract",
        'answer.has_attribute("Empty")',
        "false",
    ),
    ("complement_keys", "translator/award/acceptance", 'name == "SubDNo"', "false"),
    (
        "complement_keys",
        "translator/transition/contract",
        '!parent.has_attribute("Empty")',
        "false",
    ),
    (
        "complement_keys",
        "translator/transition/contract",
        'label(n.attribute("MarkLbl")?)',
        '(false, n.attribute("MarkLbl")?)',
    ),
    (
        "complement_keys",
        "translator/transition/contract",
        "number(part).and_then(|id| sub.get(&id))",
        "None",
    ),
    (
        "reb_editions",
        "measurement/record",
        "!coordinate && data[start..end].iter().any(|c| matches!(c, '+' | '-'))",
        "false",
    ),
    (
        "reb_editions",
        "measurement/record",
        "matches!(number, 0 | 30) && !matches!(data[end], ' ' | '+' | '-' | '*' | '/' | '=')",
        "false",
    ),
    (
        "reb_editions",
        "measurement/record",
        "matches!((number, i), (21 | 22, 1..=4) | (23 | 25, 0))",
        "false",
    ),
    ("reb_editions", "measurement/record", "!field_issues(&chars).is_empty()", "false"),
    (
        "reb_editions",
        "translator/measurements",
        "method.and_then(edition) == Some(Edition::Reb2009)",
        "false",
    ),
    (
        "extraction",
        "translator/measurements/pair",
        'part.attribute("Type")',
        "None::<&str>",
    ),
    (
        "extraction",
        "translator/measurements/pair",
        "number.value().normalized().to_string()",
        "text.clone()",
    ),
    ("sub_offers", "award/subitems", "self.price_required != has_price", "false"),
    ("sub_offers", "award/subitems", "remaining.contains_key(&part.number)", "false"),
    ("sub_offers", "award/subitems", "value.is_some() && !allowed", "false"),
    (
        "sub_offers",
        "award/preparation/subitems",
        "part.price_required && input.unit_price.is_none()",
        "false",
    ),
    (
        "sub_offers",
        "award/preparation/subitems",
        "part.facts.free_quantity && input.quantity.is_none()",
        "false",
    ),
    ("sub_offers", "award/preparation/subitems", "integer_digits(q) > 8", "false"),
    ("sub_offers", "award/preparation/subitems", "integer_digits(p) > 10", "false"),
    (
        "sub_offers",
        "award/preparation/subitems",
        "PRICE_COMPONENTS.rejects(profile, &input)",
        "false",
    ),
    (
        "sub_offers",
        "award/preparation/subitems",
        "values.remove(&(id, part.number))",
        "values.remove(&(id, 1))",
    ),
    (
        "sub_offers",
        "award/acceptance",
        "parts.get(&requested.key).copied().unwrap_or(&empty)",
        "&empty",
    ),
    (
        "sub_alternatives",
        "translator/transition/alternative",
        "self.changes.contains_key(&n)",
        "false",
    ),
    (
        "sub_alternatives",
        "translator/transition/alternative",
        "plan.subitems.is_empty()",
        "true",
    ),
    ("sub_texts", "award/complements", "!main.contains(&number)", "true"),
    ("sub_texts", "award/complements", "Some(part.number)", "None"),
    ("sub_texts", "award/complements", "label(key.2)", "(false, key.2)"),
    (
        "sub_texts",
        "award/subitems",
        "reply.map_or(&absent, |part| &part.description)",
        "&absent",
    ),
    (
        "sub_texts",
        "award/acceptance",
        "original.surrounding != ordered.surrounding",
        "false",
    ),
    ("sub_texts", "award/acceptance", "!actual.gaps.contains_key(key)", "false"),
    (
        "sub_texts",
        "award/acceptance",
        "ordered.answer.as_ref() != answer.or(original.answer.as_ref())",
        "false",
    ),
    (
        "sub_texts",
        "translator/transition/contract",
        '!reply.has_attribute("Empty")',
        "true",
    ),
    (
        "sub_texts",
        "translator/transition/alternative",
        "plan.descriptions.get(&desc.range().start)",
        "None",
    ),
    ("moving", "translator/edits", "anchor.prev_sibling_element().is_none()", "true"),
    ("moving", "translator/edits", "parent.range().start", "start"),
    (
        "moving",
        "translator/edits",
        "append::wrap(parent, required, &item)",
        "item.into_owned()",
    ),
    ("moving", "translator/edits", "&raw[closing..]", '"</MastAgrItems>"'),
    (
        "reconcile",
        "translator/reconcile",
        "normalized_key(item).into_owned()",
        "item.to_owned()",
    ),
    (
        "reconcile",
        "translator/reconcile",
        'key(item, "BoQName")',
        'text(item, "BoQName")',
    ),
    (
        "reconcile",
        "translator/reconcile",
        "reported_total(node, extra, ns, &facts)",
        "None",
    ),
    (
        "reconcile",
        "translator/reconcile",
        "!accepts_total(item, base.as_ref())",
        "false",
    ),
    (
        "reconcile",
        "translator/reconcile",
        'updated.or_else(|| child(node, "IT"))',
        'child(node, "IT")',
    ),
    (
        "bill_numbering",
        "translator/numbering",
        'profile.family == "QtyDeterm"',
        "false",
    ),
    ("bill_numbering", "rules/numbering", "d.actual > d.limit", "d.actual >= d.limit"),
    ("bill_numbering", "rules/numbering", "!self.seen.insert(key)", "false"),
    (
        "bill_numbering",
        "rules/numbering",
        "m.levels.iter().map(|l| usize::from(l.width)).sum::<usize>() > 14",
        "m.levels.iter().map(|l| usize::from(l.width)).sum::<usize>() >= 14",
    ),
    ("bill_numbering", "rules/numbering", "c.number.starts_with('0')", "false"),
    ("bill_numbering", "rules/numbering", "l.width != 1", "false"),
    ("bill_numbering", "rules", "profile.sets.contains(&self.set)", "false"),
    (
        "bid_discounts",
        "pricing",
        "line_amounts(quantity?, price, self.discount)",
        "line_amounts(quantity?, price, None)",
    ),
    (
        "bvbs_tender",
        "transition",
        "EXPORT.0.accepts(source) && EXPORT.1.accepts(source)",
        "false",
    ),
]


def instrument(core):
    src = core / "src"
    for index, (_, module, original, mutant) in enumerate(MUTATIONS, 1):
        path = src / (module + ".rs")
        code = path.read_text(encoding="utf-8")
        assert code.count(original) == 1, (index, original)
        replacement = f"mutant!({index}, {original}, {mutant})"
        path.write_text(code.replace(original, replacement), encoding="utf-8")
    lib = src / "lib.rs"
    source = lib.read_text(encoding="utf-8")
    selector = SELECTOR.replace("if enabled(", "if crate::enabled(")
    lib.write_text(
        source.replace("mod award;", selector + "\nmod award;"), encoding="utf-8"
    )


PYTHON = """
import sys
from pathlib import Path
import bimrails_gaeb._core as native
from check import OPERATIONS
assert Path(native.__file__).resolve().is_relative_to(Path(sys.argv[1]))
for operation in sys.argv[3:]:
    OPERATIONS[operation].check(Path(sys.argv[2]))
"""


def main():
    if not __debug__:
        raise SystemExit("mutation checks require assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("repo", "root", "work"):
        parser.add_argument(name, type=Path)
    parser.add_argument(
        "--only", nargs="+", type=int, choices=range(1, len(MUTATIONS) + 1)
    )
    args = parser.parse_args()
    repo, root, work = args.repo.resolve(), args.root.resolve(), args.work.resolve()
    cases = {
        i: m for i, m in enumerate(MUTATIONS, 1) if not args.only or i in args.only
    }
    verify_corpus(root)
    work.mkdir(parents=True, exist_ok=True)
    os.environ.update(
        CARGO_BUILD_JOBS="1", CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_TEST_DEBUG="0"
    )
    binary, package = build(repo, work, instrument)
    os.environ.update(
        GAEB_CASES=str(root / "cases.tsv"),
        PYTHONDONTWRITEBYTECODE="1",
        PYTHONPATH=os.pathsep.join(map(str, [package, repo / "verification"])),
    )
    rust = [str(binary), "--ignored", "--nocapture", "--test-threads=1", "--exact"]
    python = [sys.executable, "-c", PYTHON, str(package), str(root)]
    results = []
    for index, (operation, module, old, new) in {
        0: ("baseline", "", "", ""),
        **cases,
    }.items():
        names = [operation] if index else sorted({item[0] for item in cases.values()})
        record = {
            "id": index,
            "module": module,
            "operation": operation,
            "old": old,
            "new": new,
        }
        for api, cmd in (("rust", rust), ("python", python)):
            record[api] = exercise(work, cmd + names, api, index)
        print(
            index,
            operation,
            record["rust"]["status"],
            record["python"]["status"],
            flush=True,
        )
        results.append(record)
        (work / "results.json").write_text(
            json.dumps(results, indent=2) + "\n", encoding="utf-8"
        )
    for api in ("rust", "python"):
        remaining = [r["id"] for r in results[1:] if r[api]["status"] == "survived"]
        print(api, len(cases) - len(remaining), "detected, survivors", remaining)


if __name__ == "__main__":
    main()
