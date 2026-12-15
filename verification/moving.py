"""X81/X83Z tgBoQBody, tgBoQCtgy and tgItemlist. GAEB 3.1 §2.7.3.4, 3.2–3.4 §4.3.4."""

from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
import renumber
import tree_edits


def category(key, number, content=b""):
    head = (
        f'<BoQCtgy ID="{key}" RNoPart="{number}"><LblTx><p><span>A</span></p></LblTx>'
    )
    return head.encode() + content + b"</BoQCtgy>"


def published(raw):
    doc = renumber.xml(raw)
    ids = {renumber.oz(n): n.get("ID") for n in doc.xpath("//*[@RNoPart]")}
    parts = tree_edits.fragments(raw)
    new = category("last", 4)
    offset = raw.rindex(b"</BoQBody>")
    bill = doc.find(".//{*}BoQ").get("ID")
    yield "append", bill, new, "ok", raw[:offset] + new + raw[offset:]
    for key, parent, closing in (
        ("2.1.1.9999.Z", "3", b"</Itemlist>"),
        ("1.20", "2", b"</BoQBody>"),
        ("3.10", "1.20", b"</Itemlist>"),
    ):
        part, dest = parts[ids[key]], parts[ids[parent]]
        offset = dest.rindex(closing)
        after = dest[:offset] + part + dest[offset:]
        status = "duplicate" if key == "3.10" else "ok"
        yield (
            "move",
            ids[parent],
            ids[key],
            status,
            raw.replace(part, b"").replace(dest, after),
        )
    original = parts[ids["1.30.20.50"]]
    mark = original.replace(ids["1.30.20.50"].encode(), b"tail").replace(
        b'"50"', b'"80"', 1
    )
    dest = parts[ids["1.30.20"]]
    after = dest.replace(b"</Itemlist>", mark + b"</Itemlist>")
    yield "append", ids["1.30.20"], mark, "ok", raw.replace(dest, after)


def body(content):
    return b"<BoQBody>" + content + b"</BoQBody>"


def items(content):
    return b"<Itemlist>" + content + b"</Itemlist>"


def namespaced(raw, body_tag, ns, child, cat):
    # Namespaces in XML §6.2. The target body resets the default namespace.
    for op, part, status in (
        ("move", child, "ok"),
        ("append", cat, "ok"),
        ("append", category("letters", "A"), "digits"),
    ):
        bound = part.replace(b"<BoQCtgy ", b'<BoQCtgy xmlns="' + ns + b'" ', 1)
        scoped = body_tag[:-2] + b">" + bound + b"</g:BoQBody>"
        before = raw if op == "append" else raw.replace(child, b"")
        target = before.replace(body_tag, scoped)
        yield op, "prefix", part if op == "append" else "child", status, target
        if part == cat:
            yield op, "prefix", bound, status, target


def empty(raw, path):
    item = tree_edits.fragments(raw)["id2"]
    totals = b"<Totals><Total>0.00</Total></Totals>"
    note = b"<!--note-->  <![CDATA[ ]]>\t "
    child = category("child", 1)
    ns = renumber.xml(raw).nsmap[None].encode()
    prefixed = b'<g:BoQBody xmlns="" xmlns:g="' + ns + b'"/>'
    groups = [
        category("missing", 1, totals),
        category("short", 2, b"<BoQBody/>"),
        category("list", 3, body(b"<Itemlist/>")),
        category("note", 4, body(items(note))),
        category("filled", 5, body(items(item))),
        category("outer", 6, body(child)),
        category("prefix", 7, prefixed),
    ]
    level = b"<BoQBkdn><Type>BoQLevel</Type><Length>2</Length><Num>Yes</Num></BoQBkdn>"
    raw = raw.replace(b"<BoQBkdn>", level * 2 + b"<BoQBkdn>", 1)
    raw = raw.replace(body(items(item)), body(b"".join(groups)))
    path.write_bytes(raw)
    added = item.replace(b'"id2"', b'"new"')
    cat = category("added", 2)
    for i, parent, payload, content in (
        (0, "missing", added, body(items(added)) + totals),
        (1, "short", cat, body(cat)),
        (2, "list", added, body(items(added))),
        (3, "note", cat, body(note + cat)),
        (5, "outer", cat, body(child + cat)),
    ):
        data = raw.replace(groups[i], category(parent, i + 1, content))
        yield "append", parent, payload, "ok", data
    scoped = (
        prefixed[:-2]
        + b'><Itemlist xmlns="'
        + ns
        + b'">'
        + added
        + b"</Itemlist></g:BoQBody>"
    )
    yield "append", "prefix", added, "ok", raw.replace(prefixed, scoped)
    yield from namespaced(raw, prefixed, ns, child, cat)
    changed = raw.replace(b"<BoQBody/>", body(items(item)))
    removed = changed.replace(groups[4], category("filled", 5, body(items(b""))))
    yield "move", "short", "id2", "ok", removed
    yield (
        "append",
        "child",
        cat,
        "depth",
        raw.replace(child, category("child", 1, body(cat))),
    )
    yield "append", "short", item, "xsd", changed
    mixed = category("filled", 5, body(items(item) + cat))
    yield "append", "filled", cat, "xsd", raw.replace(groups[4], mixed)
    for parent in ("child", "outer"):
        yield "move", parent, "outer", "cycle", None


def material(raw, path):
    # GAEB 3.2 §5.2, tgItemlist/MastAgrItems and Beispiel 01.
    part = raw[
        raw.index(b"<MaterialItem ") : raw.index(b"</MaterialItem>")
        + len(b"</MaterialItem>")
    ]
    key = renumber.xml(part).get("ID")
    request = b"<BidUpDownReq>Yes</BidUpDownReq>"
    area = category("materials", 45, request)
    at = raw.index(b"<BoQCtgy ", raw.index(part))
    raw = raw[:at] + area + raw[at:]
    path.write_bytes(raw)
    separate = part.replace(key.encode(), b"more").replace(b"Betonarbeiten", b"Ausbau")
    for op, line in (("append", separate), ("move", part)):
        content = items(b"<MastAgrItems>" + line + b"</MastAgrItems>")
        expected = category("materials", 45, body(content) + request)
        data = raw if op == "append" else raw.replace(line, b"")
        yield (
            op,
            "materials",
            line if op == "append" else key,
            "ok",
            data.replace(area, expected),
        )


def sibling_cases(path, out):
    # GAEB 3.2 §§4.2.1, 5.2, X83Z tgItemlist and tgMastAgrItems, Beispiel 01.
    raw = path.read_bytes()
    doc = renumber.xml(raw)
    ids = {renumber.oz(n): n.get("ID") for n in doc.xpath("//*[@RNoPart]")}
    parts = tree_edits.fragments(raw)
    normal, anchor = ids["30.0010"], ids["40.0010"]
    item = parts[normal]
    start, end = b"<MastAgrItems>", b"</MastAgrItems>"
    first = raw.index(b"<MaterialItem ")
    cut = raw.index(b"</MaterialItem>") + len(b"</MaterialItem>")
    material = raw[first:cut]
    duplicate = item.replace(normal.encode(), b"fresh")
    added = duplicate.replace(b'"0010"', b'"0005"', 1)
    other = material.replace(anchor.encode(), b"fresh").replace(b'"0010"', b'"0005"', 1)
    wrong = category("wrong", 5)
    section = parts[ids["30"]]

    def before(text, remove=None):
        data = raw if remove is None else raw.replace(remove, b"")
        return data.replace(start, text + start, 1)

    yield (
        path,
        [
            ("insert_before", anchor, added, "ok", before(added)),
            ("insert_before", anchor, duplicate, "oz.duplicate", before(duplicate)),
            ("move_before", anchor, normal, "oz.duplicate", before(item, item)),
            ("insert_before", anchor, wrong, "container", before(wrong)),
            ("move_before", anchor, ids["30"], "container", before(section, section)),
            (
                "insert_before",
                normal,
                other,
                "ok",
                raw.replace(item, start + other + end + item),
            ),
        ],
    )
    ns = doc.nsmap[None].encode()
    opening = b'<m:MastAgrItems xmlns:m="' + ns + b'">'
    closing = b"</m:MastAgrItems>"
    group = raw[raw.index(start) : raw.index(end) + len(end)]
    second = raw[
        raw.index(b"<MaterialItem ", cut) : raw.index(b"</MaterialItem>", cut)
        + len(b"</MaterialItem>")
    ]
    prefixed = group.replace(start, opening).replace(end, closing)
    lowered = item.replace(b'"0010"', b'"0005"', 1)
    empty = b"<MastAgrItems/><!--retained-->"
    active = raw.replace(item, lowered).replace(group, empty + prefixed)
    source = out / "prefixed.X83Z"
    source.write_bytes(active)
    middle = duplicate.replace(b'"0010"', b'"0015"', 1)
    divided = active.replace(second, closing + middle + opening + second)
    moved = active.replace(lowered, b"").replace(opening, lowered + opening)
    yield (
        source,
        [
            ("move_before", anchor, normal, "ok", moved),
            ("insert_before", ids["40.0020"], middle, "ok", divided),
        ],
    )
    only = material.replace(b'"0010"', b'"0005"', 1)
    single = raw.replace(group, opening + only + closing)
    source = out / "single.X83Z"
    source.write_bytes(single)
    bound = only.replace(b"<MaterialItem ", b'<MaterialItem xmlns:m="' + ns + b'" ', 1)
    moved = single.replace(only, b"").replace(item, start + bound + end + item)
    yield source, [("move_before", normal, anchor, "ok", moved)]


def inputs(rows, out):
    for xsd, source, version, mode in sorted(renumber.inputs(rows, out)):
        raw = source.read_bytes()
        if mode == renumber.FLAT:
            source = out / f"{xsd.parent.name}-empty.X81"
            yield xsd, source, version, empty(raw, source)
        else:
            yield xsd, source, version, published(raw)
    for xsd, path, v, phase, _, kind, valid in rows:
        if valid and kind == "foreign" and path.parent.name == "28" and phase == "83Z":
            source = out / "material.X83Z"
            yield xsd, source, v, material(path.read_bytes(), source)
            for src, cases in sibling_cases(path, out):
                yield xsd, src, v, cases


def run(root, rows, verdicts):
    out = root / "moving"
    out.mkdir(exist_ok=True)
    cases, checks = [], []
    probe = out / "probe.tsv"
    with probe.open("w", encoding="utf-8") as stream:
        for xsd, source, version, proposals in inputs(rows, out):
            phase = source.suffix[2:]
            print(xsd, source, version, phase, "Award", "source", sep="\t", file=stream)
            checks.append((source, True))
            for op, parent, arg, status, data in proposals:
                path = out / f"{len(cases)}-{status}.X{phase}"
                if data is not None:
                    path.write_bytes(data)
                    print(
                        xsd,
                        path,
                        version,
                        phase,
                        "Award",
                        status,
                        sep="\t",
                        file=stream,
                    )
                    checks.append((path, status not in {"xsd", "container"}))
                if op in {"append", "insert_before"}:
                    frag = path.with_suffix(".xml")
                    frag.write_bytes(arg)
                    arg = frag
                cases.append(
                    (xsd, source, op, parent, arg, status, path if data else "")
                )
    for (path, valid), answer in zip(checks, verdicts(root, probe), strict=True):
        assert (answer == "valid") == valid, (path, answer)
    assert len(cases) == 111
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for row in cases:
            print(*row, sep="\t", file=stream)


def apply(owner, schema, op, parent, arg):
    if op in {"append", "insert_before"}:
        return getattr(owner, op)(schema, parent, Path(arg).read_bytes())
    if op == "move_before":
        return owner.move_before(schema, arg, parent)
    assert op == "move"
    return owner.move_to(schema, arg, parent)


def verify(doc, schema, step):
    _, _, op, parent, arg, status, target = step
    editor = doc.editor()
    for owner in (doc, editor):
        try:
            result = apply(owner, schema, op, parent, arg)
        except ValueError as exc:
            assert status != "ok", step
            codes = {
                "digits": "oz.category-digits",
                "container": "edit.kind",
                "oz.duplicate": "oz.duplicate",
            }
            if status in codes:
                assert codes[status] in str(exc), (exc, step)
            assert editor.document().to_bytes() == doc.to_bytes()
        else:
            assert status == "ok", step
            updated = editor.document() if owner is editor else result
            assert updated.to_bytes() == Path(target).read_bytes(), step
            assert not schema.validate(updated) and not updated.check_rules()


def check(root):
    lines = (root / "moving/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(lines) == 111
    for (xsd, source), steps in groupby(
        (line.split("\t") for line in lines), lambda r: tuple(r[:2])
    ):
        schema = gaeb.Schema(Path(xsd))
        raw = Path(source).read_bytes()
        doc = gaeb.Document(raw)
        assert (
            not doc.diagnostics and not doc.check_rules() and not schema.validate(doc)
        )
        for step in steps:
            verify(doc, schema, step)
            assert doc.to_bytes() == raw
