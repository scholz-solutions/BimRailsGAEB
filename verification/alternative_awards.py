"""GAEB 3.1 §§2.8.2.12, 4.3, 3.2–3.4 §§3.3, 4.6.14/15 and X86 tgItem."""

from pathlib import Path

import awards
import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import decisions, positions, reference, rows
from lxml import etree as ET
from tender import DATE, PROGRAM, xml


def rearrange(source, bid, out):
    original, offer = [xml(p.read_bytes()) for p in (source, bid)]
    for tree in (original, offer):
        for item in positions(tree).values():
            item.set("RNoPart", str(2 * int(item.get("RNoPart"))))
    first, second, *_, replacement = positions(offer).values()
    first.find(".//{*}Description//{*}span").text = "Boden anschleifen."
    replacement.set("RNoPart", "3")
    first.addnext(replacement)
    second.set("ID", "different")
    files = [out / f"{bid.stem}.X{phase}" for phase in ("83", "85")]
    for path, tree in zip(files, (original, offer), strict=True):
        path.write_bytes(ET.tostring(tree, encoding="utf-8"))
    return files


def verify_order(source, offer, order, amounts):
    items, sums = amounts
    old, quoted, ordered = map(positions, (source, offer, order))
    assert list(ordered) == list(quoted)
    assert awards.totals(order) == sums
    # The new OZ replaces the final service at identical quantity and price.
    items[next(oz for oz in quoted if oz not in old)] = items[next(reversed(old))]
    for oz, actual in ordered.items():
        bid = quoted[oz]
        status = bid.findtext("{*}AlterBidStatus")
        assert actual.findtext("{*}AlterBidStatus") == status
        proposed = bid if status in {"New", "Modified"} else old[oz]
        assert list(actual.find("{*}Description").itertext()) == list(
            proposed.find("{*}Description").itertext()
        )
        assert (actual.findtext("{*}NotAppl") == "Yes") == (status == "N/A")
        value = None if status == "N/A" else items[oz]
        awards.verify_item(proposed, bid, actual, value)


def derive(root, key, request, bid):
    original, offered = xml(request.to_bytes()), xml(bid.to_bytes())
    options = decisions(original, key)
    result = request.award_bid(bid, DATE, PROGRAM, **options)
    assert not result.open and not result.document.check_rules()
    raw = result.document.to_bytes()
    amounts = reference(root, key, original)
    if key.startswith("bvbs"):
        awards.verify(original, offered, xml(raw), options, amounts)
    else:
        verify_order(original, offered, xml(raw), amounts)
    return raw


def altered(raw, target):
    tree = xml(raw)
    item = tree.find(f".//{{*}}Item[{{*}}AlterBidStatus='{target}']")
    if target == "N/A":
        node = item.find("{*}NotAppl")
        node.text = "No"
        code = "award.position"
    else:
        node = item.find("{*}Description")
        node.find(".//{*}span").text = "Andere Leistung."
        code = "award.description"
    changed = ET.tostring(tree, encoding="utf-8")
    return changed, code, locations(changed, tree)[node]


def cases(root, out):
    schemas = {row[0]: row[3] for row in rows(root / "awards/cases.tsv")}
    inputs = list(rows(root / "alternatives/cases.tsv"))
    invitations = {path: x for x, path, *_, mode, _ in inputs if mode == "input"}
    for x85, path, version, original, _, mode, location in inputs:
        if mode not in {"mixed", "implicit", "Modified", "Identical", "difference"}:
            continue
        source, bid = Path(original), Path(path)
        key = "bvbs52-0" if bid.stem.startswith("bvbs-") else bid.stem.split("-")[0]
        if mode == "mixed":
            source, bid = rearrange(source, bid, out)
        common = (key, version, invitations[original], source, x85, bid, schemas[key])
        if mode == "difference":
            yield *common, root / f"awards/{key}-1.X86", "phase.reference", location
            continue
        request, quote = [gaeb.Document(p.read_bytes()) for p in (source, bid)]
        raw = derive(root, key, request, quote)
        order = out / f"{bid.stem}.X86"
        order.write_bytes(raw)
        yield *common, order, "-", "-"
        if mode == "mixed":
            for status in ("New", "Modified", "Identical", "N/A"):
                data, code, point = altered(raw, status)
                changed = out / f"{bid.stem}-{status.replace('/', '')}.X86"
                changed.write_bytes(data)
                yield *common, changed, code, point


def run(root, verdicts):
    out = root / "alternative_awards"
    out.mkdir(exist_ok=True)
    records = list(cases(root, out))
    manifest = out / "probe.tsv"
    files = {}
    with (out / "cases.tsv").open("w", encoding="utf-8") as log:
        for record in records:
            print(*record, sep="\t", file=log)
            for i, phase in zip((2, 4, 6), ("83", "85", "86"), strict=True):
                files[record[i + 1]] = (record[i], record[1], phase)
    with manifest.open("w", encoding="utf-8") as log:
        for path, (xsd, version, phase) in files.items():
            print(xsd, path, version, phase, "Award", "contract", sep="\t", file=log)
    for path, verdict in zip(files, verdicts(root, manifest), strict=True):
        assert verdict == "valid", (path, verdict)


def missing_base(request, quote):
    try:
        request.award_bid(quote, DATE, PROGRAM)
    except ValueError as exc:
        assert "phase.reference" in str(exc)
    else:
        raise AssertionError("awarded a difference bid without its base")


def check(root):
    schemas = {}
    records = list(rows(root / "alternative_awards/cases.tsv"))
    assert len(records) == 40
    for key, _, x83, source, x85, bid, x86, contract, code, location in records:
        raw = [Path(p).read_bytes() for p in (source, bid, contract)]
        request, quote, order = docs = list(map(gaeb.Document, raw))
        for schema, doc in zip((x83, x85, x86), docs, strict=True):
            if schema not in schemas:
                schemas[schema] = gaeb.Schema(Path(schema))
            assert not schemas[schema].validate(doc)
        issues = request.check_award(quote, order)
        if code == "-":
            assert not issues and derive(root, key, request, quote) == raw[2]
        else:
            assert location in {
                f"{i.line}:{i.column}" for i in issues if i.code == code
            }
        if code == "phase.reference":
            missing_base(request, quote)
        assert [doc.to_bytes() for doc in docs] == raw
