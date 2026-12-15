"""Nebenangebot, GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15 and X85 tgItem."""

from collections import Counter
from copy import deepcopy
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
import bvbs_offer as bvbs
from award_pairs import locations
from awards import rows
from foreign import entry
from lxml import etree as ET
from preparation import ADDRESS, TOTALS, reference
from profiles import entries
from tender import DATE, PROGRAM, name, xml


def templates(source, out):
    tree = xml(source.read_bytes())
    tree.insert(
        1,
        xml(
            b"<PrjInfo><NamePrj>Sortsys</NamePrj><Cur>EUR</Cur><AlterBidPerm>Yes</AlterBidPerm></PrjInfo>"
        ),
    )
    original = out / f"{source.stem}-allowed.X83"
    original.write_bytes(ET.tostring(tree))
    # Replace the last service one-for-one so the published amount stays applicable.
    last = tree.findall(".//{*}Item")[-1]
    replacement = deepcopy(last)
    replacement.set("RNoPart", "12")
    replacement.set("ID", "replacement")
    last.addnext(replacement)
    amended = out / f"{source.stem}-amended.X83"
    amended.write_bytes(ET.tostring(tree))
    return original, amended


def offer(doc, mode, address, lines):
    prices = {key: Decimal(up) for key, (up, _) in lines.items()}
    first, second, *_, last = lines
    states = dict.fromkeys(lines, "Modified")
    if mode == "mixed":
        states = {
            first: "Modified",
            second: "Identical",
            last: "N/A",
            "replacement": "New",
        }
        prices["replacement"] = prices.pop(last)
    if mode == "draft":
        del prices[first]
    result = doc.prepare_alternative(
        DATE,
        PROGRAM,
        statuses=states,
        permitted=mode == "full",
        bidder=gaeb.Bidder(*address),
        prices=prices,
    )
    missing = ["phase.price", "phase.permission"] if mode == "draft" else []
    assert Counter(d.code for d in result.open) == Counter(missing), result.open
    assert all(d.line and d.column for d in result.open)
    return result.document.to_bytes()


def item_fields(line, item, state, old):
    assert item.attrib == line.attrib
    assert item.findtext("{*}AlterBidStatus", "Identical") == state
    if state in {"Modified", "New"}:
        assert item.findtext("{*}Qty") == line.findtext("{*}Qty")
        assert list(item.find("{*}Description").itertext()) == list(
            line.find("{*}Description").itertext()
        )
    else:
        assert item.find("{*}Qty") is item.find("{*}Description") is None
    if state == "N/A":
        assert {name(n) for n in item} <= {"QU", "AlterBidStatus"}
    if not old or state in {"Modified", "New"}:
        assert item.findtext("{*}QU") == line.findtext("{*}QU")


def content(raw, source, mode, ref):
    target = xml(raw)
    assert target.findtext("{*}GAEBInfo/{*}Date") == DATE
    assert target.findtext("{*}GAEBInfo/{*}ProgSystem") == PROGRAM
    release = "{*}GAEBInfo/{*}VersDate"
    assert target.findtext(release) == source.findtext(release)
    # X85 tgAwardInfo has no BoQID, including the 3.2–3.4 editions.
    assert target.find(".//{*}BoQID") is None
    for key in ADDRESS:
        field = ".//{*}CTR/{*}Address/{*}" + key
        assert target.findtext(field) == ref.findtext(field)
    items = target.findall(".//{*}Item")
    if mode == "draft":
        assert items[0].find("{*}UP") is None
        return
    states = (
        ["Modified"] * 11
        if mode == "full"
        else ["Modified", *(["Identical"] * 9), "N/A", "New"]
    )
    old = target.findtext("{*}GAEBInfo/{*}Version") == "3.1"
    for line, item, state in zip(
        source.findall(".//{*}Item"), items, states, strict=True
    ):
        item_fields(line, item, state, old)
    priced = [n for n in items if n.findtext("{*}AlterBidStatus") != "N/A"]
    for item, expected in zip(priced, ref.findall(".//{*}Item"), strict=True):
        for key in ("{*}UP", "{*}IT"):
            assert Decimal(item.findtext(key)) == Decimal(expected.findtext(key))
    for scope in TOTALS:
        path = scope + "/{*}Totals/{*}Total"
        assert (
            Decimal(target.findtext(path))
            == Decimal(ref.findtext(path))
            == Decimal("48626.73")
        )


def mutate(raw, rule):
    tree = xml(raw)
    first, second, *_, new = tree.findall(".//{*}Item")
    where = first
    if rule == "missing":
        first.getparent().remove(first)
        where = tree.find(".//{*}BoQInfo")
    elif rule == "implicit":
        second.remove(second.find("{*}AlterBidStatus"))
    elif rule == "status":
        where = first.find("{*}AlterBidStatus")
        where.text = "Other"
    elif rule == "unexpected":
        new.find("{*}AlterBidStatus").text = "Modified"
        where = new
    else:
        first.find("{*}AlterBidStatus").text = "New"
    data = ET.tostring(tree, encoding="utf-8")
    return data, locations(data, tree)[where]


def construction(source, reply, status):
    raw = Path(source).read_bytes()
    doc = gaeb.Document(raw)
    invitation = xml(raw)
    values = list(bvbs.inputs(invitation, xml(Path(reply).read_bytes())))
    texts = {(r[1], r[2]): r[3] for r in values if r[0] == "text"}
    assert sorted(k for _, k in texts) == ["60", "61"]
    result = doc.prepare_alternative(
        DATE,
        bvbs.PROGRAM,
        permitted=True,
        statuses={key: status for key, _ in texts},
        bidder=gaeb.Bidder(*values[0][1:]),
        prices={r[1]: Decimal(r[2]) for r in values if r[0] == "UP"},
        markups={r[1]: Decimal(r[2]) for r in values if r[0] == "Markup"},
        complements=texts,
        vat=bvbs.vat(values),
    )
    assert not result.open and doc.to_bytes() == raw
    data = result.document.to_bytes()
    tree = xml(data)
    bvbs.verify(invitation, tree, values, texts)
    node = next(i for i in tree.findall(".//{*}Item") if bvbs.labels(i))
    assert node.findtext("{*}AlterBidStatus", "Identical") == status
    assert (node.find("{*}Qty") is None) == (status == "Identical")
    return data


def cases(root, out):
    catalog = list(entries(root / "files"))
    args = reference(root)
    for key, source, reply, v, x84 in rows(root / "bvbs-offer/cases.tsv"):
        if key != "52":
            continue
        yield entry(catalog, key, v, "83")[0], source, v, source, source, "input", "-"
        yield x84, reply, v, reply, reply, "input", "-"
        for status in ("Identical", "Modified"):
            p = out / f"bvbs-{status}.X85"
            p.write_bytes(construction(source, reply, status))
            yield entry(catalog, key, v, "85")[0], p, v, source, reply, status, "-"
    yield from sortsys(root, out, catalog, args)


REFERENCE = "Hauptangebot Bären & Söhne <02>"


def difference(template, mode, address, lines):
    raw = Path(template).read_bytes()
    doc = gaeb.Document(raw)
    first, *_, last = lines
    result = doc.prepare_alternative(
        DATE,
        PROGRAM,
        bidder=gaeb.Bidder(*address),
        reference_name=REFERENCE if mode == "difference" else "",
        statuses={last: "N/A", "replacement": "New"},
        prices={
            first: Decimal(lines[first][0]),
            "replacement": Decimal(lines[last][0]),
        },
    )
    expected = ["phase.reference"] if mode == "reference" else []
    assert [i.code for i in result.open] == expected
    assert doc.to_bytes() == raw
    data = result.document.to_bytes()
    tree = xml(data)
    note = tree.find("{*}Award/{*}AddText")
    detail = note.find("{*}DetailAddText")
    assert "".join(note.find("{*}OutlineAddText").itertext()) == "Bezugsangebot"
    assert "".join(detail.itertext()) == ("" if expected else REFERENCE)
    assert tree.find(".//{*}Totals") is None
    source = xml(raw).findall(".//{*}Item")
    items = tree.findall(".//{*}Item")
    for item, line, status in zip(
        items,
        [source[0], source[-2], source[-1]],
        ["Identical", "N/A", "New"],
        strict=True,
    ):
        item_fields(line, item, status, doc.version == "3.1")
    for item, key in [(items[0], first), (items[-1], last)]:
        assert Decimal(item.findtext("{*}IT")) == Decimal(lines[key][1])
    return data, locations(data, tree)[detail]


def differences(version, y, original, amended, args):
    if version in {"3.1", "3.2"}:
        for mode in ("difference", "reference"):
            path = amended.with_name(f"{amended.stem}-{mode}.X85")
            data, point = difference(amended, mode, *args)
            path.write_bytes(data)
            yield y, path, version, original, amended, mode, point


def sortsys(root, out, catalog, args):
    for x, _, p, version, *_ in rows(root / "preparation/cases.tsv"):
        y = entry(
            catalog, "42" if Path(x).parent.name == "39" else None, version, "85"
        )[0]
        source = Path(p)
        original, amended = templates(source, out)
        for path in (source, original, amended):
            yield x, path, version, path, path, "input", "-"
        for mode, base, template in (
            ("full", source, source),
            ("draft", source, source),
            ("mixed", original, amended),
        ):
            path = out / f"{source.stem}-{mode}.X85"
            raw = offer(gaeb.Document(template.read_bytes()), mode, *args)
            path.write_bytes(raw)
            yield y, path, version, base, template, mode, "-"
        yield from differences(version, y, original, amended, args)
        if source.stem == "sortsys":
            path = source.with_suffix(".x85")
            tree = xml(path.read_bytes())
            points = locations(path.read_bytes(), tree)
            found = " ".join(points[n] for n in tree.findall(".//{*}Item"))
            yield y, path, version, source, source, "content", found
        else:
            mixed = (out / f"{source.stem}-mixed.X85").read_bytes()
            for rule in ("new", "missing", "implicit", "unexpected", "status"):
                data, point = mutate(mixed, rule)
                path = out / f"{source.stem}-{rule}.X85"
                path.write_bytes(data)
                yield y, path, version, original, amended, rule, point


def run(root, verdicts):
    out = root / "alternatives"
    out.mkdir(exist_ok=True)
    records = list(cases(root, out))
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for xsd, path, v, _, _, mode, _ in records:
            phase = Path(path).suffix[2:]
            print(xsd, path, v, phase, "Award", "alternative", sep="\t", file=stream)
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for row, answer in zip(records, verdicts(root, manifest), strict=True):
            assert (answer == "valid") == (row[5] != "status"), (row, answer)
            print(*row, sep="\t", file=stream)


def reject(doc):
    if doc.version in {"3.3", "3.4"}:
        try:
            doc.prepare_alternative(DATE, PROGRAM, reference_name=REFERENCE)
        except ValueError as exc:
            assert "phase.transition" in str(exc)
        else:
            raise AssertionError("only full X85 permitted")

    for key, status, code in (
        ("invalid", "New", "phase.id"),
        ("position_1_0", "Other", "phase.status"),
    ):
        try:
            doc.prepare_alternative(
                DATE, PROGRAM, statuses={key: status}, permitted=True
            )
        except ValueError as exc:
            assert code in str(exc)
        else:
            raise AssertionError(code)


def pair(reply, base, data, mode, point):
    request = gaeb.Document(Path(base).read_bytes())
    issues = request.check_alternative(reply)
    if mode == "difference":
        assert not request.check_difference_bid(reply, REFERENCE)
        wrong = request.check_difference_bid(reply, "anderes Angebot")
        assert [(d.code, f"{d.line}:{d.column}") for d in wrong] == [
            ("alternative.reference", point)
        ]
    if mode in {"full", "mixed", "implicit", "Identical", "Modified", "difference"}:
        assert not issues, (base, issues)
    else:
        found = {
            f"{i.line}:{i.column}" for i in issues if i.code == f"alternative.{mode}"
        }
        assert found == set(point.split()), (base, issues)
    assert reply.to_bytes() == data


def prepared(template, mode, args, data, ref):
    raw = Path(template).read_bytes()
    doc = gaeb.Document(raw)
    assert offer(doc, mode, *args) == data
    content(data, xml(raw), mode, ref)
    if mode == "full":
        reject(doc)
    assert doc.to_bytes() == raw


def check(root):
    args = reference(root)
    ref = xml((root / "files/sortsys/sortsys.x85").read_bytes())
    schemas = {}
    records = list(rows(root / "alternatives/cases.tsv"))
    assert len(records) == 72
    for xsd, path, version, base, template, mode, point in records:
        if xsd not in schemas:
            schemas[xsd] = gaeb.Schema(Path(xsd))
        data = Path(path).read_bytes()
        reply = gaeb.Document(data)
        assert (reply.version, reply.phase) == (version, Path(path).suffix[2:])
        assert bool(schemas[xsd].validate(reply)) == (mode == "status"), path
        if mode == "input":
            continue
        if mode in {"difference", "reference"}:
            assert difference(template, mode, *args) == (data, point)
        if mode in {"Identical", "Modified"}:
            assert construction(base, template, mode) == data
        if mode in {"mixed", "full", "draft"}:
            prepared(template, mode, args, data, ref)
        if mode != "draft":
            pair(reply, base, data, mode, point)
