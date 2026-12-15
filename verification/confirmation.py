"""X86→X87 (GAEB 3.1 §4.3, 3.2–3.4 §3.3)."""

from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET
from tender import DATE, PROGRAM, xml


def normalized(data):
    return ET.fromstring(
        data,
        ET.XMLParser(
            resolve_entities=False,
            no_network=True,
            remove_comments=True,
            remove_blank_text=True,
        ),
    )


def expected(data, version, markup):
    t = normalized(data)
    t.attrib.pop("{http://www.w3.org/2001/XMLSchema-instance}schemaLocation", None)
    ET.cleanup_namespaces(t)
    ns = ET.QName(t).namespace
    info = t.find("{*}GAEBInfo")
    release = info.findtext("{*}VersDate")
    info.clear()
    for tag, text in (
        ("Version", version),
        ("VersDate", release),
        ("Date", DATE),
        ("ProgSystem", PROGRAM),
    ):
        ET.SubElement(info, f"{{{ns}}}{tag}").text = text
    t.find("{*}Award/{*}DP").text = "87"
    if version in {"3.3", "3.4"}:
        for c in t.findall("{*}Award/{*}AwardInfo/{*}CtlgAssign"):
            c.getparent().remove(c)
    if version != "3.1":
        for m in t.iter("{*}MarkupItem"):
            if m.find("{*}IT") is None:
                # X87 tgMarkupItem requires IT. See gaebboss-core in verification/ava.
                assert [
                    m.findtext("{*}" + key)
                    for key in ("ITMarkup", "Markup", "DiscountPcnt")
                ] == [*markup[:2], None]
                it = ET.Element(f"{{{ns}}}IT")
                it.text = markup[2]
                m.find("{*}Description").addprevious(it)
    return ET.tostring(t, method="c14n").replace(
        ns.encode(), ns.replace("/DA86/", "/DA87/").encode(), 1
    )


def changed_reply(data, mode, amendment):
    t = xml(data)
    item = t.find(".//{*}Item")
    assert (item.findtext("{*}CONo") == "1") == amendment
    if mode == "position":
        item.set("RNoPart", "9")
        changed = [item]
    else:
        changed = [item.find("{*}" + key) for key in ("Qty", "UP", "IT")]
        for node in changed:
            assert node.text != "8.25"
            node.text = "8.25"
    ET.indent(t)
    proposal = ET.tostring(t, encoding="UTF-8")
    lines = proposal.splitlines()
    result = []
    parsed = xml(proposal)
    for node in changed:
        n = parsed.find(t.getroottree().getelementpath(node))
        line = lines[n.sourceline - 1]
        result.append(f"{n.sourceline}:{len(line) - len(line.lstrip()) + 1}")
    return proposal, "-" if amendment else " ".join(result)


def variants(path, version, data):
    yield "derive", data, "-"
    amendment = version != "3.1" and path.name.endswith("-branch-1.xml")
    if not amendment and not (
        (path.parent.name == "34" and path.name.endswith("-001.X86"))
        or path.parent.name in {"49", "68"}
        or path.name == "vat-3.4-1.xml"
    ):
        return
    # GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3 allow modifications to supplements.
    for mode in ("terms", "position"):
        yield mode, *changed_reply(data, mode, amendment)


def run(root, rows, verdicts):
    out = root / "confirmation"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    tests = []
    markup = (root / "ava/confirmation.tsv").read_text(encoding="utf-8").split("\t")
    xsd09 = next(x for x, _, v, h, _, _, _ in rows if v == "3.1" and h == "87")
    with (out / "cases.tsv").open("w", encoding="utf-8") as cases:
        for i, (xsd, path, v, phase, _, _, good) in enumerate(rows):
            if phase != "86" or not good:
                continue
            source = path
            if v == "3.1" and xsd != xsd09:
                # DP enumeration in 3.1/2007-06 excludes 87. Only the 2009-12 release supports it.
                t = xml(path.read_bytes())
                t.find("{*}Award/{*}DP").clear()
                t.find("{*}Award/{*}DP").text = "87"
                invalid = out / f"{i}-2007.X87"
                invalid.write_bytes(ET.tostring(t, encoding="UTF-8"))
                tests.append((xsd, invalid, v, 87, "invalid"))
                print(xsd, path, invalid, v, "edition", "-", sep="\t", file=cases)
                t = xml(path.read_bytes())
                t.find("{*}GAEBInfo/{*}VersDate").text = "2009-12"
                source = out / f"{i}-2009.X86"
                source.write_bytes(ET.tostring(t, encoding="UTF-8"))
                xsd = xsd09
                tests.append((xsd, source, v, 86, "valid"))
            xsd = xsd.with_name(xsd.name.replace("_86_", "_87_"))
            original = source.read_bytes()
            data = (
                gaeb.Document(original).derive("87", DATE, PROGRAM).document.to_bytes()
            )
            assert ET.tostring(normalized(data), method="c14n") == expected(
                original, v, markup
            ), path
            for mode, reply, locations in variants(path, v, data):
                p = out / f"{i}-{mode}.X87"
                p.write_bytes(reply)
                tests.append((xsd, p, v, 87, "valid"))
                print(xsd, source, p, v, mode, locations, sep="\t", file=cases)
    tests.sort()
    with manifest.open("w", encoding="utf-8") as probe:
        for xsd, file, v, phase, _ in tests:
            print(xsd, file, v, phase, "Award", "confirmation", sep="\t", file=probe)
    for case, answer in zip(tests, verdicts(root, manifest), strict=True):
        assert answer.split("\t")[0] == case[-1], (case, answer)


def verify(schema, source, path, version, mode, locations):
    original = Path(source).read_bytes()
    doc = gaeb.Document(original)
    data = Path(path).read_bytes()
    reply = gaeb.Document(data)
    assert bool(schema.validate(reply)) == (mode == "edition"), path
    if mode == "edition":
        try:
            doc.derive("87", DATE, PROGRAM)
        except ValueError as error:
            assert "phase.edition" in str(error)
        else:
            raise AssertionError(source)
        return
    if mode == "derive":
        if version == "3.1":
            assert not schema.validate(doc)
        result = doc.derive("87", DATE, PROGRAM)
        assert not result.open and result.document.to_bytes() == data
    assert (reply.version, reply.phase) == (version, "87")
    issues = doc.check_confirmation(reply)
    if locations == "-":
        assert not issues, path
    else:
        found = {
            f"{d.line}:{d.column}" for d in issues if d.code == f"confirmation.{mode}"
        }
        assert set(locations.split()) <= found, (path, locations, found)
    assert doc.to_bytes() == original


def check(root):
    cases = (root / "confirmation/cases.tsv").read_text(encoding="utf-8").splitlines()
    schemas = {}
    derived = 0
    for row in cases:
        xsd, source, path, version, mode, locations = row.split("\t")
        if xsd not in schemas:
            schemas[xsd] = gaeb.Schema(Path(xsd))
        verify(schemas[xsd], source, path, version, mode, locations)
        derived += mode == "derive"
    assert derived >= 348
    print(len(cases), "X86/X87 checks against GAEB, BVBS and System.Xml")
