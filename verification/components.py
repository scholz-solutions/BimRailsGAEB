"""GAEB 3.1 §2.8.2.1 and DA84 pp. 2–3, 3.2 §4.6.4, 3.3–3.4 §4.6.5."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from foreign import entry
from lxml import etree as ET
from preparation import ADDRESS
from profiles import entries
from tender import DATE, KEY, PROGRAM, xml

# DuckDB SUM(DECIMAL(18,2)) on the five gaebboss-core 42-001 rows.
TOTAL, ZERO_TOTAL = "1420867667.99", "1420867187.99"
TYPES = ("Materials", "Wages", "Plant", "Miscellaneous")
PARTS = ("UPComp1", "UPComp2", "UPComp3", "UPComp4")


def items(doc):
    def oz(item):
        parents = list(item.iterancestors("{*}BoQCtgy"))
        return tuple(n.get("RNoPart") for n in [*reversed(parents), item])

    return {oz(n): n for n in doc.findall(".//{*}Itemlist/{*}Item")}


def trim(doc, selected):
    keep = set(selected)
    for item in selected:
        keep.update(item.iterancestors())
    for seq in list(doc.iter("{*}BoQBody", "{*}Itemlist")):
        seq[:] = [n for n in seq if n in keep]
    for label in ("ALNBGroupNo", "ALNBSerNo", "AddText", "BidderNo"):
        for n in doc.findall(".//{*}" + label):
            n.getparent().remove(n)
    for totals in doc.findall(".//{*}Totals"):
        total = totals.find("{*}Total")
        totals[:] = [total]
        if totals.getparent().get("RNoPart") not in ("25", "30"):
            total.text = TOTAL


def reference(root):
    request, answer = (
        xml((root / f"files/42/Musterdatei_3.1_2008-001.X{phase}").read_bytes())
        for phase in ("83", "84")
    )
    amounts = (root / "ava/42-001.tsv").read_text(encoding="utf-8")
    expected = dict(row.split("\t") for row in amounts.splitlines())
    address = tuple(answer.findtext(".//{*}CTR/{*}Address/{*}" + k) for k in ADDRESS)
    selected = {
        k: n for k, n in items(request).items() if n.findtext("{*}UPBkdn") == "Yes"
    }
    assert len(selected) == 5 and request.findtext(".//{*}BoQInfo/{*}NoUPComps") == "4"
    responses = items(answer)
    lines = {}
    for oz, src in selected.items():
        key, item = src.get("ID"), responses[oz]
        qty = item.findtext("{*}Qty")
        assert (src.findtext("{*}QtyTBD") == "Yes") == bool(qty)
        assert expected[key] == item.findtext("{*}IT")
        parts = [item.findtext("{*}" + field) for field in PARTS]
        lines[key] = (item.findtext("{*}UP"), qty or "", expected[key], *parts)
    trim(request, selected.values())
    trim(answer, [responses[k] for k in selected])
    return request, answer, address, lines


def adapt(doc, header, version):
    ns = ET.QName(header).namespace
    for k in ("Version", "VersDate"):
        path = "{*}GAEBInfo/{*}" + k
        doc.find(path).text = header.findtext(path)
    if version != "3.1":
        key = ET.Element("BoQID")
        key.text = KEY
        doc.find("{*}Award/{*}AwardInfo").insert(0, key)
        for i, value in enumerate(TYPES, 1):
            label = doc.find(f".//{{*}}LblUPComp{i}")
            if label is not None:
                label.set("Type", value)
    return ET.tostring(doc).replace(ET.QName(doc).namespace.encode(), ns.encode(), 1)


def gaps(doc):
    for node in doc.iter():
        for i, j in ((2, 3), (3, 4), (4, 6)):
            if node.tag.endswith(f"UPComp{i}"):
                node.tag = node.tag[:-1] + str(j)
                break


def cases(root, rows, out):
    catalog = list(entries(root / "files"))
    samples = {
        (x.parent.name, ph): p
        for x, p, _, ph, _, kind, ok in rows
        if kind == "valid" and ok
    }
    for x, p, v, phase, _, kind, good in rows:
        if phase != "83" or kind != "valid":
            continue
        assert good
        target, _ = entry(catalog, "42" if x.parent.name == "39" else None, v, "84")
        request, answer, _, _ = reference(root)
        for suffix in ("", "-gaps") if v == "3.1" else ("",):
            if suffix:
                gaps(request)
                gaps(answer)
            source = out / f"{x.parent.name}{suffix}.X83"
            control = out / f"{source.stem}-reference.X84"
            source.write_bytes(adapt(request, xml(p.read_bytes()), v))
            control.write_bytes(
                adapt(answer, xml(samples[target.parent.name, "84"].read_bytes()), v)
            )
            yield x, target, source, control, v


def headers(source):
    # BoQInfo 9/10: 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3.
    doc = xml(source.read_bytes())
    count = doc.find(".//{*}NoUPComps")
    count.text = "3"
    for tag in ("count", "absent"):
        if tag == "absent":
            count.getparent().remove(count)
        path = source.with_name(f"{source.stem}-{tag}.X83")
        path.write_bytes(ET.tostring(doc))
        yield path


def check_header(doc, expected):
    errors = doc.check_rules()
    assert [e.code for e in errors] == ["boq.components"] * expected
    if errors:
        info = xml(doc.to_bytes()).find(".//{*}BoQInfo")
        assert errors[0].line == info.sourceline and errors[0].column > 0


def scenarios(lines, sparse):
    original = {}
    for key, (up, qty, total, a, b, c, d) in lines.items():
        parts = (a, "", b, c, "", d) if sparse else (a, b, c, d)
        original[key] = (up, qty, total, *parts)
    key = "DBDGKKHI"  # 1.10.25.20
    up, _, it, *parts = original[key]
    zeros = ["0.000" if p else "" for p in parts]
    yield "full", original
    yield "zero", {**original, key: ("0.000", "", "0.00", *zeros)}
    yield "empty", {**original, key: (up, "", it)}
    yield "missing", {k: row[:3] for k, row in original.items()}
    free = "DBDGNNPA"  # 1.10.30.10
    price, _, _, *split = original[free]
    yield "quantity", {**original, free: (price, "", "", *split)}
    yield "mismatch", {**original, key: (up, "", it, "1.000", *parts[1:])}
    yield "extra", {**original, key: (up, "", it, *(["0.000"] * 6), up)}


def inspect_bid(doc, data, kind):
    tree = xml(doc.to_bytes())
    actual = items(tree)
    assert len(actual) == len(data)
    for n in actual.values():
        up, qty, it, *parts = data[n.get("ID")]
        assert n.findtext("{*}UP") == up and n.findtext("{*}Qty", "") == qty
        assert [n.findtext(f"{{*}}UPComp{i}", "") for i in range(1, 7)] == parts + [
            ""
        ] * (6 - len(parts))
        amount = n.findtext("{*}IT")
        if it:
            assert Decimal(amount) == Decimal(it)
        else:
            assert amount is None
        for field in ("UPBkdn", "QtyTBD", "QU"):
            assert n.find("{*}" + field) is None
    total = tree.findtext(".//{*}BoQInfo/{*}Totals/{*}Total")
    if kind == "quantity":
        assert total is None
    else:
        assert Decimal(total) == Decimal(ZERO_TOTAL if kind == "zero" else TOTAL)


OPEN = {
    "quantity": ["phase.quantity"],
    "empty": ["phase.components"],
    "missing": ["phase.components"] * 5,
}


def prepare(request, address, kind, data):
    prices = {k: Decimal(row[0]) for k, row in data.items()}
    quantities = {k: Decimal(row[1]) for k, row in data.items() if row[1]}
    parts = {k: [Decimal(v) if v else None for v in row[3:]] for k, row in data.items()}
    reject = kind == "extra" or (kind == "mismatch" and request.version != "3.1")
    try:
        bid = request.prepare_bid(
            DATE,
            PROGRAM,
            bidder=gaeb.Bidder(*address),
            prices=prices,
            quantities=quantities,
            components=None if kind == "missing" else parts,
        )
    except ValueError as exc:
        assert reject and "phase.components" in str(exc), (kind, exc)
        return None
    assert not reject and [d.code for d in bid.open] == OPEN.get(kind, []), (
        kind,
        bid.open,
    )
    answer = bid.document
    assert (
        not answer.diagnostics
        and answer.phase == "84"
        and answer.version == request.version
    )
    inspect_bid(answer, data, kind)
    errors = request.check_bid(answer)
    expected = "bid.quantity-missing" if kind == "quantity" else "bid.components"
    assert [d.code for d in errors] == [expected] * len(bid.open), (kind, errors)
    return answer


def generate(case, out, address, lines, manifest):
    x, y, p, q, v = case
    request = gaeb.Document(p.read_bytes())
    for path in (p, *headers(p)):
        print(x, path, v, "83", "Award", "bid", sep="\t", file=manifest)
    print(y, q, v, "84", "Award", "bid", sep="\t", file=manifest)
    for kind, data in scenarios(lines, p.stem.endswith("-gaps")):
        stem = out / f"{p.stem}-{kind}"
        with stem.with_suffix(".tsv").open("w", encoding="utf-8") as stream:
            print(*address, sep="\t", file=stream)
            for key, row in data.items():
                print(key, *row, sep="\t", file=stream)
        answer = prepare(request, address, kind, data)
        if answer is not None:
            path = stem.with_suffix(".X84")
            path.write_bytes(answer.to_bytes())
            print(y, path, v, "84", "Award", "bid", sep="\t", file=manifest)


def run(root, rows, verdicts):
    out = root / "components"
    out.mkdir(exist_ok=True)
    _, _, address, lines = reference(root)
    pairs = list(cases(root, rows, out))
    assert len(pairs) == 7
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for case in pairs:
            generate(case, out, address, lines, stream)
    paths = [
        row.split("\t")[1] for row in manifest.read_text(encoding="utf-8").splitlines()
    ]
    valid = {}
    for path, verdict in zip(paths, verdicts(root, manifest), strict=True):
        ok = verdict == "valid"
        if not Path(path).stem.endswith(("-quantity", "-empty", "-missing")):
            assert ok == (not Path(path).stem.endswith("-absent")), (path, verdict)
        valid[path] = ok
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for case in pairs:
            p = case[2]
            flags = [valid[str(out / f"{p.stem}-{k}.X84")] for k in OPEN]
            print(*case, *flags, sep="\t", file=stream)
    print(
        len(pairs),
        "GAEB 42-001 X83 to X84 pairs,",
        len(paths),
        "documents checked by System.Xml",
    )


def check(root):
    out = root / "components"
    _, _, address, lines = reference(root)
    pairs = (out / "cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(pairs) == 7
    for row in pairs:
        x, y, p, q, v, *flags = row.split("\t")
        valid = dict(zip(OPEN, flags, strict=True))
        source = Path(p)
        raw = source.read_bytes()
        request = gaeb.Document(raw)
        assert not request.diagnostics and (request.phase, request.version) == ("83", v)
        schema = gaeb.Schema(Path(x))
        assert not schema.validate(request)
        check_header(request, 0)
        for tag in ("count", "absent"):
            doc = gaeb.Document((out / f"{source.stem}-{tag}.X83").read_bytes())
            assert bool(schema.validate(doc)) == (tag == "absent")
            check_header(doc, 1)
        target = gaeb.Schema(Path(y))
        control = gaeb.Document(Path(q).read_bytes())
        assert not target.validate(control) and not request.check_bid(control)
        for kind, data in scenarios(lines, source.stem.endswith("-gaps")):
            bid = prepare(request, address, kind, data)
            if bid is not None:
                assert (
                    bid.to_bytes() == (out / f"{source.stem}-{kind}.X84").read_bytes()
                )
                assert (not target.validate(bid)) == (valid.get(kind, "True") == "True")
        assert request.to_bytes() == raw
