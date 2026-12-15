"""Independent edits commute. Rejected candidates leave the last good document intact."""

from itertools import groupby, permutations
from pathlib import Path
from random import Random

import bimrails_gaeb as gaeb
import renumber
import tree_edits

ACTIONS = {
    ("remove", "1.30.20.50", "ok"),
    ("remove", "1.10.30", "xsd"),
    ("replace", "1.20.10", "ok"),
    ("replace", "1.20.40", "chain"),
    ("move_before", "1.30.30.40", "ok"),
    ("move_before", "1.10.20.34", "split-alternative"),
}
NUMBERS = {("1.10.20.10", "9"), ("3.40", "41"), ("1.30.20.40", "30"), ("1.20.20", "9")}


def records(path):
    return (line.split("\t") for line in path.read_text(encoding="utf-8").splitlines())


def selected(root, xsd, src, version, raw):
    oz = {n.get("ID"): renumber.oz(n) for n in renumber.xml(raw).xpath("//*[@RNoPart]")}
    inserted = "ok" if version in {"3.1", "3.3"} else "xsd"
    actions = ACTIONS | {("insert_before", "2.1.1.20.A", inserted)}
    actions.add(("remove", "1.10.40", "ok" if version == "3.1" else "no-alternative"))
    for _, source, op, key, arg, status, target in records(
        root / "tree_edits/cases.tsv"
    ):
        if source == src and (op, oz[key], status) in actions:
            yield op, key, arg, "", status, target
    for schema, source, key, part, idx, status, target in records(
        root / "renumber/cases.tsv"
    ):
        if schema == xsd and (oz.get(key), part) in NUMBERS:
            assert Path(source).read_bytes() == raw
            yield "renumber", key, part, idx, status, target


def patches(raw, parts, step):
    op, key, arg, _, _, target = step
    before = parts[key]
    if op == "move_before":
        return [(before, b""), (parts[arg], before + parts[arg])]
    expected = Path(target).read_bytes()
    start = raw.index(before)
    end = start + len(before) + len(expected) - len(raw)
    return [(before, expected[start:end])]


def compose(raw, edits):
    for before, after in edits:
        assert raw.count(before) == 1
        raw = raw.replace(before, after)
    return raw


def sequences(raw, steps, seed):
    parts = tree_edits.fragments(raw)
    patches_by_step = {step: patches(raw, parts, step) for step in steps}
    origins = [before for edits in patches_by_step.values() for before, _ in edits]
    assert all(a not in b for a, b in permutations(origins, 2))
    for step, edits in patches_by_step.items():
        assert compose(raw, edits) == Path(step[-1]).read_bytes()
    order = list(patches_by_step)
    assert len(order) == 12
    Random(seed).shuffle(order)
    finals = []
    for index, run in enumerate((order, reversed(order))):
        current = raw
        for step in run:
            data = compose(current, patches_by_step[step])
            yield index, step[:-1], data
            if step[-2] == "ok":
                current = data
        finals.append(current)
    assert finals[0] == finals[1]


def run(root, verdicts):
    out = root / "sequences"
    out.mkdir(exist_ok=True)
    cases = []
    probe = out / "probe.tsv"
    with probe.open("w", encoding="utf-8") as stream:
        for xsd, src, v, _, _, status in records(root / "tree_edits/probe.tsv"):
            if status != "source" or src.endswith("-flat.X81"):
                continue
            raw = Path(src).read_bytes()
            steps = selected(root, xsd, src, v, raw)
            for i, step, data in sequences(raw, steps, v):
                target = out / f"{len(cases)}-{step[-1]}.X81"
                target.write_bytes(data)
                print(xsd, target, v, "81", "Award", step[-1], sep="\t", file=stream)
                cases.append((xsd, src, i, *step, target))
    assert len(cases) == 96
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for row, answer in zip(cases, verdicts(root, probe), strict=True):
            assert (answer == "valid") == (row[-2] != "xsd"), (row, answer)
            print(*row, sep="\t", file=stream)
    print(len(cases), "X81 sequential edits checked with System.Xml")


def check(root):
    rows = records(root / "sequences/cases.tsv")
    for (xsd, src, _), steps in groupby(rows, lambda row: tuple(row[:3])):
        schema = gaeb.Schema(Path(xsd))
        raw = Path(src).read_bytes()
        doc = gaeb.Document(raw)
        for _, _, _, op, key, arg, idx, status, target in steps:
            try:
                if op == "renumber":
                    changed = doc.renumber(schema, key, arg, idx or None)
                else:
                    changed = tree_edits.apply(doc, schema, op, key, arg)
            except ValueError:
                assert status != "ok" and doc.to_bytes() == raw, target
            else:
                assert status == "ok" and doc.to_bytes() == raw, target
                raw = Path(target).read_bytes()
                assert changed.to_bytes() == raw, target
                assert not changed.diagnostics and not changed.check_rules()
                assert not schema.validate(changed)
                doc = changed
