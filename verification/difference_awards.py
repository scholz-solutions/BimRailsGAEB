"""GAEB 3.1 §§2.8.2.12 and 4.3, 3.2 §§4.6.14 and 3.3."""

from pathlib import Path

import awards
import bimrails_gaeb as gaeb
from alternatives import REFERENCE
from award_pairs import locations
from awards import decisions, positions, reference, rows
from lxml import etree as ET
from tender import DATE, PROGRAM, xml


def base_offer(root, out, key):
    tree = xml((root / f"preparation/{key}-1.X84").read_bytes())
    tree.insert(1, xml(b"<PrjInfo><NamePrj>Sortsys</NamePrj></PrjInfo>"))
    first, second, *_ = positions(tree).values()
    first.find("{*}UP").text = "0.000"
    first.find("{*}IT").text = "0.00"
    second.set("ID", "reference")
    # DuckDB DECIMAL on gaebboss-core sortsys.tsv excluding position_1_0.
    for total in tree.findall(".//{*}Totals/{*}Total"):
        total.text = "35488.51"
    base = out / f"{key}.X84"
    base.write_bytes(ET.tostring(tree, encoding="utf-8"))
    tree.find(".//{*}CTR/{*}Address/{*}Name1").text = "Bieter B"
    other = out / f"{key}-other.X84"
    other.write_bytes(ET.tostring(tree, encoding="utf-8"))
    return base, other


def derive(root, key, request, base, offer):
    original, primary, delta = (xml(d.to_bytes()) for d in (request, base, offer))
    result = request.award_bid(
        offer, DATE, PROGRAM, reference=(REFERENCE, base), **decisions(original, key)
    )
    assert not result.open and not result.document.check_rules()
    raw = result.document.to_bytes()
    ordered = xml(raw)
    old, prices, changes, actual = map(positions, (original, primary, delta, ordered))
    assert len(changes) == 3 and list(actual) == [*old, next(reversed(changes))]
    amounts, totals = reference(root, key, original)
    assert awards.totals(ordered) == totals
    last = next(reversed(old))
    for oz, item in actual.items():
        quoted = changes[oz] if oz in changes else prices[oz]
        selected = old.get(oz, quoted)
        amount = None if oz == last else amounts.get(oz, amounts[last])
        assert (item.findtext("{*}NotAppl") == "Yes") == (oz == last)
        awards.verify_item(selected, quoted, item, amount)
    return raw


def run(root, verdicts):
    out = root / "difference_awards"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    bases = {
        Path(path).stem: x84
        for _, x84, path, *_ in rows(root / "preparation/cases.tsv")
    }
    records = list(rows(root / "alternative_awards/cases.tsv"))
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as log,
    ):
        for key, v, _, req, _, bid, x86, _, code, _ in records:
            if code != "phase.reference":
                continue
            base, other = base_offer(root, out, key)
            request, primary, offer = [
                gaeb.Document(Path(p).read_bytes()) for p in (req, base, bid)
            ]
            raw = derive(root, key, request, primary, offer)
            order = out / f"{key}.X86"
            order.write_bytes(raw)
            tree = xml(raw)
            inherited = tree.findall(".//{*}Item/{*}UP")[1]
            inherited.text = "34.545"
            changed = out / f"{key}-changed.X86"
            changed.write_bytes(ET.tostring(tree, encoding="utf-8"))
            point = locations(changed.read_bytes(), tree)[inherited]
            print(
                key,
                req,
                bid,
                bases[key],
                base,
                other,
                x86,
                order,
                changed,
                point,
                sep="\t",
                file=log,
            )
            for xsd, path in [
                (bases[key], base),
                (bases[key], other),
                (x86, order),
                (x86, changed),
            ]:
                print(
                    xsd,
                    path,
                    v,
                    path.suffix[2:],
                    "Award",
                    "contract",
                    sep="\t",
                    file=probe,
                )
    assert verdicts(root, manifest) == ["valid"] * 12


def check(root):
    records = list(rows(root / "difference_awards/cases.tsv"))
    assert len(records) == 3
    for key, req, bid, x84, base, other, x86, order, changed, point in records:
        raw = [Path(p).read_bytes() for p in (req, bid, base, other, order, changed)]
        request, offer, primary, wrong, contract, altered = docs = list(
            map(gaeb.Document, raw)
        )
        for schema, pair in [(x84, (primary, wrong)), (x86, (contract, altered))]:
            compiled = gaeb.Schema(Path(schema))
            assert all(not compiled.validate(doc) for doc in pair)
        assert derive(root, key, request, primary, offer) == raw[4]
        ref = (REFERENCE, primary)
        assert not request.check_award(offer, contract, reference=ref)
        issues = request.check_award(offer, altered, reference=ref)
        assert point in {
            f"{i.line}:{i.column}" for i in issues if i.code == "award.price"
        }
        for reference_data, code in [
            (("Unbekannt", primary), "alternative.reference"),
            ((REFERENCE, wrong), "phase.bidder"),
        ]:
            try:
                request.award_bid(offer, DATE, PROGRAM, reference=reference_data)
            except ValueError as exc:
                assert code in str(exc)
            else:
                raise AssertionError(code)
        assert [d.to_bytes() for d in docs] == raw
