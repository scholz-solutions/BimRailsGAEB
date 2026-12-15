"""GAEB 3.1 §§2.7.4.2, 4.3 and DA84 p. 4, 3.2 §§4.4.2, 4.6.15, 3.3/4 §§4.4.2, 4.6.16.
X84 tgSubDescr: SubDNo identifies a separate Description with its own MarkLbl values.
"""

from copy import deepcopy
from pathlib import Path

import bimrails_gaeb as gaeb
from awards import decisions, rows
from lxml import etree as ET
from profiles import entries
from remark_answers import FIRST, SECOND, diagnostics, marks
from sub_offers import answers, element, options, parts
from tender import DATE, PROGRAM, name, xml

BODIES = (("50",), ("61", "71"), ("62",))


def carriers(tree):
    a, b = parts(tree)
    return a.getparent(), a, b


def fields(node):
    return node.find("{*}Description").findall(".//{*}TextComplement[@Kind='Bidder']")


def span(gap):
    return gap.find("{*}ComplBody/{*}span")


def description(row):
    desc = row.find("{*}Description")
    if desc is None:
        desc = element(row, "Description", None)
        section = element(row, "CompleteText", None)
        section.append(element(row, "DetailTxt", None))
        desc.append(section)
        prev = "SubDNo" if name(row) == "SubDescr" else "IT"
        row.find("{*}" + prev).addnext(desc)
    return desc


def example(path, v):
    # Reuse the two adjacent BVBS requests for width and height in 002.002.0020.
    tree = xml(path.read_bytes())
    phase = path.suffix[-2:]
    source = next(
        n
        for n in tree.iter("{*}Item")
        if n.find(".//{*}TextComplement[@Kind='Bidder']") is not None
    )
    sample = fields(source)
    for row, id_, values in zip(
        carriers(tree), (None, FIRST, SECOND), BODIES, strict=True
    ):
        desc = description(row)
        if id_ and v != "3.1":
            desc.set("ID", id_)
        detail = desc.find(".//{*}DetailTxt")
        if phase != "84":
            detail.addprevious(element(row, "ComplTSB", "Yes"))
        for index, value in enumerate(values):
            question = deepcopy(sample[index])
            if phase != "83":
                span(question).text = value
            detail.append(question)
    return tree


def controls(root, key, v):
    base = root / "sub_offers" / key
    yield "request", "83", example(base / "request.X83", v), ()
    for phase, path in (
        ("84", base / "full.X84"),
        ("85", root / f"sub_alternatives/{key}-Identical.X85"),
    ):
        tree = example(path, v)
        yield "reference", phase, tree, ()
        sub = parts(tree)[1]
        gap = fields(sub)[0]
        gap.set("MarkLbl", "61")
        yield (
            "label",
            phase,
            tree,
            (("bid.complement", gap), ("bid.complement-missing", sub)),
        )
        if phase == "84" and v != "3.1":
            gap.set("MarkLbl", "60")
            desc = sub.find("{*}Description")
            del desc.attrib["ID"]
            yield "id", phase, tree, (("bid.description-id", desc),)
    ref = example(base / "full.X86", v)
    yield "reference", "86", ref, ()
    for kind in ("text", "empty", "absent", "caption"):
        tree = deepcopy(ref)
        sub = parts(tree)[1]
        target = gap = fields(sub)[0]
        code = "award.complement"
        if kind == "text":
            span(gap).text = "61"
        elif kind == "empty":
            gap.set("Empty", "Yes")
        elif kind == "absent":
            gap.getparent().remove(gap)
            target = sub
        else:
            gap.find("{*}ComplCaption/{*}span").text = "Höhe"
            target = sub.find("{*}Description")
            code = "award.description"
        yield kind, "86", tree, ((code, target),)


def prepare(source, params, item, mode):
    arguments = dict(params)
    arguments["complements"] = texts = dict(params["complements"])
    texts[item, "60"] = "50"
    texts[item, "61"] = "71"
    scoped = {(item, 1, "60"): "61", (item, 2, "60"): "62"}
    if mode == "alias":
        texts[FIRST, "60"] = "61"
        texts[SECOND, "60"] = "62"
        scoped.clear()
    if mode == "missing":
        del scoped[item, 2, "60"]
    if mode == "numeric":
        scoped = {(item, n, "+0060"): text for (_, n, _), text in scoped.items()}
    if mode == "overlap":
        scoped[item, 2, "+060"] = "90"
    if mode == "duplicate":
        scoped[item, 1, "61"] = "71"
    if mode == "unknown":
        scoped[item, 3, "60"] = "61"
    if mode in ("Identical", "Modified"):
        return source.prepare_alternative(
            DATE,
            PROGRAM,
            **arguments,
            permitted=True,
            statuses={item: mode},
            sub_complements=scoped,
        )
    return source.prepare_bid(DATE, PROGRAM, **arguments, sub_complements=scoped)


def contract(source, bid):
    options = decisions(xml(source.to_bytes()), "")
    result = source.award_bid(bid, DATE, PROGRAM, **options)
    assert not result.open, result.open
    return result.document.to_bytes()


def inspect(raw, version, phase, mode):
    for i, (row, values) in enumerate(zip(carriers(xml(raw)), BODIES, strict=True)):
        if i and version != "3.1" and phase != "85":
            assert row.find("{*}Description").get("ID") == (FIRST, SECOND)[i - 1]
        expected = [] if mode == "missing" and i == 2 else list(values)
        placeholder = mode == "placeholder" and i == 2
        if placeholder:
            expected = ["..........."]
        actual = fields(row)
        assert [span(n).text for n in actual] == expected, (mode, phase, i, expected)
        metadata(actual, phase, placeholder)


def metadata(actual, phase, placeholder):
    for j, gap in enumerate(actual):
        assert gap.get("MarkLbl") == str(60 + j)
        assert gap.get("Empty") == ("Yes" if placeholder else None)
        if phase == "86":
            assert (
                gap.findtext("{*}ComplCaption/{*}span")
                == ("Breite von ", "Höhe von  ")[j]
            )
            assert gap.findtext("{*}ComplTail/{*}span") == " cm."


def inputs(root, entry):
    _, v, label, _, item = entry
    return dict(options(root, label), subitems=answers(item, v != "3.1", "full"))


def probes(root, entry, folder, save):
    key, v, _, _, item = entry
    for mode, phase, tree, issues in controls(root, key, v):
        raw = ET.tostring(tree, encoding="utf-8")
        path = save(mode, phase, raw)
        if phase != "83":
            bid, order = ("reference.X84", path) if phase == "86" else (path, "-")
            yield "check", bid, order, "-", marks(raw, tree, *issues)
    raw = (folder / "request.X83").read_bytes()
    source = gaeb.Document(raw)
    params = inputs(root, entry)
    for mode in ("full", "Identical", "Modified", "missing", "placeholder"):
        phase = "85" if mode in ("Identical", "Modified") else "84"
        if mode == "placeholder":
            tree = xml((folder / "reference.X84").read_bytes())
            gap = fields(parts(tree)[1])[0]
            span(gap).text = "''"
            gap.set("Empty", "Yes")
            data = ET.tostring(tree, encoding="utf-8")
        else:
            data = prepare(source, params, item, mode).document.to_bytes()
            inspect(data, v, phase, mode)
        bid = save(mode, phase, data)
        if mode == "missing":
            before, after = xml(raw), xml(data)
            pending = marks(
                raw, before, ("phase.complement", fields(parts(before)[1])[0])
            )
            issue = marks(data, after, ("bid.complement-missing", parts(after)[1]))
            yield mode, bid, "-", pending, issue
            continue
        order = contract(source, gaeb.Document(data))
        inspect(order, v, "86", mode)
        yield mode, bid, save(mode, "86", order), "-", "-"


def edition(root, out, entry, schemas, files):
    key, v, *_ = entry
    folder = out / key
    folder.mkdir(exist_ok=True)

    def save(mode, phase, raw):
        path = folder / f"{mode}.X{phase}"
        path.write_bytes(raw)
        archive = {"32": "33", "39": "40"}.get(key, key) if phase == "84" else key
        files.append((schemas[archive, phase], path, v, phase, "Award", "bid"))
        return path.name

    with (folder / "cases.tsv").open("w", encoding="utf-8") as file:
        for record in probes(root, entry, folder, save):
            print(*record, sep="\t", file=file)


def run(root, verdicts):
    out = root / "sub_texts"
    out.mkdir(exist_ok=True)
    schemas = {(x.parent.name, phase): x for x, _, phase, *_ in entries(root / "files")}
    files = []
    for entry in rows(root / "sub_offers/cases.tsv"):
        edition(root, out, entry, schemas, files)
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for row in sorted(files):
            print(*row, file=stream, sep="\t")
    for row, status in zip(rows(manifest), verdicts(root, manifest), strict=True):
        assert status == "valid", (row, status)


def rejected(source, params, item):
    for mode in ("unknown", "duplicate", "overlap"):
        try:
            prepare(source, params, item, mode)
        except ValueError as exc:
            assert "phase.complement" in str(exc)
        else:
            raise AssertionError(mode)


def check_edition(root, entry):
    key, v, _, _, item = entry
    folder = root / "sub_texts" / key
    original = (folder / "request.X83").read_bytes()
    source = gaeb.Document(original)
    params = inputs(root, entry)
    rejected(source, params, item)
    cases = list(rows(folder / "cases.tsv"))
    assert len(cases) == (14 if v == "3.1" else 15)
    for mode, b, c, pending, expected in cases:
        bid = gaeb.Document((folder / b).read_bytes())
        if mode not in ("check", "placeholder"):
            result = prepare(source, params, item, mode)
            assert diagnostics(result.open) == pending, (key, b, result.open)
            assert result.document.to_bytes() == bid.to_bytes()
        errors = (
            source.check_bid(bid)
            if bid.phase == "84"
            else source.check_alternative(bid)
        )
        if c != "-":
            assert not errors, (key, b, errors)
            raw = (folder / c).read_bytes()
            if mode != "check":
                assert contract(source, bid) == raw
            errors = source.check_award(bid, gaeb.Document(raw))
        assert diagnostics(errors) == expected, (key, b, c, errors, expected)
    for mode in ["numeric"] if v == "3.1" else ["numeric", "alias"]:
        trial = prepare(source, params, item, mode)
        assert (
            not trial.open
            and trial.document.to_bytes() == (folder / "full.X84").read_bytes()
        )
    assert source.to_bytes() == original


def check(root):
    schema = previous = None
    for x, path, *_ in rows(root / "sub_texts/probe.tsv"):
        if x != previous:
            previous, schema = x, gaeb.Schema(Path(x))
        assert not schema.validate(gaeb.Document(Path(path).read_bytes())), path
    for entry in rows(root / "sub_offers/cases.tsv"):
        check_edition(root, entry)
