"""GAEB 3.1 §§2.7.2, 5.4, 3.2–3.4 §4.2, LotGrp 1 and tgRefBoQCtgy."""

from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from renumber import oz, xml
from tree_edits import fragments


def source(path):
    tree = xml(path.read_bytes())
    level = tree.find(".//{*}BoQInfo/{*}BoQBkdn")
    level.find("{*}Type").text = "Lot"
    if (label := level.find("{*}LblBoQBkdn")) is not None:
        level.remove(label)
    if path.name.endswith("-empty.X81"):
        level.find("{*}Num").text = "No"
        lot, dest = "filled", "outer"
    else:
        ids = {oz(n): n.get("ID") for n in tree.xpath("//*[@RNoPart]")}
        lot, dest = ids["3"], ids["2"]
    group = (
        f'<LotGrp ID="group"><LotGrNo>A</LotGrNo><RefLotNo IDRef=" {lot} "/></LotGrp>'
    )
    data = ET.tostring(tree, encoding="utf-8").replace(
        b"</BoQ>", group.encode() + b"</BoQ>"
    )
    return data, lot, dest


def sequence(lot, dest, version):
    if lot != "filled":
        yield "renumber", lot, "4", ""
        yield "move_to", lot, dest, "ref.lot"
        yield "renumber", lot, "3", ""
        return
    # In 3.2 §4.2.1 the leading zero becomes illegal only after transfer
    # from the alphanumeric lot level to a numeric level.
    zero = "oz.leading-zero" if version == "3.2" else ""
    moved = f"{zero} ref.lot".strip()
    yield "renumber", lot, "4", "oz.category-duplicate"
    yield "renumber", lot, "05", ""
    yield "move_to", lot, dest, moved
    yield "renumber", "short", "02", ""
    yield "move_to", "short", dest, zero
    if zero:
        yield "renumber", "short", "2", ""
        yield "move_to", "short", dest, ""
    yield "renumber", "short", "1", "oz.category-duplicate"
    yield "move_before", lot, "short", moved
    yield "renumber", "short", "3", ""


def candidate(raw, op, key, arg):
    parts = fragments(raw)
    before = parts[key]
    if op == "renumber":
        old = xml(before).get("RNoPart")
        after = before.replace(
            f'RNoPart="{old}"'.encode(), f'RNoPart="{arg}"'.encode(), 1
        )
        return raw.replace(before, after)
    anchor = parts[arg]
    at = anchor.rindex(b"</BoQBody>") if op == "move_to" else 0
    return raw.replace(before, b"").replace(anchor, anchor[:at] + before + anchor[at:])


def findings(raw, key, codes):
    tree = xml(raw)
    points = locations(raw, tree)
    for code in codes.split():
        node = (
            tree.find(".//{*}RefLotNo")
            if code == "ref.lot"
            else tree.find(f".//*[@ID='{key}']")
        )
        yield f"{code}@{points[node]}"


def run(root, verdicts):
    out = root / "lot_edits"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    count = 0
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as log,
    ):
        for i, (xsd, p, v, phase, _, kind) in enumerate(
            rows(root / "moving/probe.tsv")
        ):
            if kind != "source" or phase != "81":
                continue
            raw, lot, dest = source(Path(p))
            src = out / f"{i}.X81"
            src.write_bytes(raw)
            print(xsd, src, v, phase, "Award", "lot", sep="\t", file=probe)
            count += 1
            for j, (op, key, arg, codes) in enumerate(sequence(lot, dest, v)):
                data = candidate(raw, op, key, arg)
                target = out / f"{i}-{j}.X81"
                target.write_bytes(data)
                expected = " ".join(findings(data, key, codes))
                print(
                    xsd, src, op, key, arg, target, expected or "-", sep="\t", file=log
                )
                print(xsd, target, v, phase, "Award", "lot", sep="\t", file=probe)
                count += 1
                if not codes:
                    raw = data
    assert count == 63
    assert verdicts(root, manifest) == ["valid"] * count


def step(schema, editor, row):
    _, _, op, key, arg, path, expected = row
    previous = editor.document()
    before = previous.to_bytes()
    handle = editor.element(key)
    saved = handle.to_bytes()
    raw = Path(path).read_bytes()
    candidate_doc = gaeb.Document(raw)
    assert not schema.validate(candidate_doc)
    found = " ".join(
        f"{e.code}@{e.line}:{e.column}" for e in candidate_doc.check_rules()
    )
    assert (found or "-") == expected, (row, found)
    for owner in (previous, editor):
        try:
            result = getattr(owner, op)(schema, key, arg)
        except ValueError as exc:
            assert expected != "-" and expected.split("@")[0] in str(exc), (exc, row)
            assert editor.document().to_bytes() == before and handle.to_bytes() == saved
        else:
            assert expected == "-", row
            changed = editor.document() if owner is editor else result
            assert changed.to_bytes() == raw
    assert previous.to_bytes() == before


def check(root):
    records = list(rows(root / "lot_edits/cases.tsv"))
    assert len(records) == 54
    for (xsd, path), cases in groupby(records, key=lambda r: tuple(r[:2])):
        schema = gaeb.Schema(Path(xsd))
        data = Path(path).read_bytes()
        doc = gaeb.Document(data)
        assert not schema.validate(doc) and not doc.check_rules()
        editor = doc.editor()
        for row in cases:
            step(schema, editor, row)
            assert doc.to_bytes() == data
