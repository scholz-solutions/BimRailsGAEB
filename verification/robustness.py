"""Reproducible mutations of independently generated GAEB instances."""

import random
from copy import deepcopy

from lxml import etree as ET

UNPARSABLE = frozenset({"utf8", "truncated", "entity"})


def cost_elements(data, phase):
    # GAEB 3.3/3.4 X50.1 and X51.1 redefine tgCostElement differently (XSD 1.0 §4.2.2).
    if phase not in {"50.1", "51.1"}:
        return
    assert b"<ECBody/>" in data
    parent = b'<CostElement ID="group" ElePart="01"><Descr><span>Group</span></Descr><QU>St</QU>'
    child = (
        b'<CostElement ID="part" ElePart="1"><Descr><span>Paint</span></Descr>'
        b"<Qty>+0180.676</Qty><QU>m2</QU><UP>72.710</UP></CostElement>"
    )
    flat = data.replace(b"<ECBody/>", b"<ECBody>" + parent + b"</CostElement></ECBody>")
    nested = flat.replace(parent, parent + child)
    if phase == "51.1":
        yield "project-nested", nested
    else:
        yield "catalogue-flat", flat
        yield "catalogue-nested", nested
        yield "catalogue-no-part", flat.replace(b' ElePart="01"', b"")
        yield "catalogue-dp", flat.replace(b"<DP>50.1", b"<DP>51.1")


def header_cases(data, phase):
    # tgOrder/DP derives from xs:token, tgAward/DP from xs:normalizedString.
    root = ET.fromstring(data)
    version = root.findtext("{*}GAEBInfo/{*}Version")
    if phase == "93":
        yield "dp-token", data.replace(b"<DP>93", b"<DP> &#x9;93 ", 1)
        yield "dp-space", data.replace(b"<DP>93", b"<DP>&#xA0;93", 1)
    if phase == "83":
        yield "dp-space", data.replace(b"<DP>83", b"<DP> 83 ", 1)
    if phase == "31":
        date = root.findtext("{*}GAEBInfo/{*}VersDate")
        field = f"<VersDate>{date}</VersDate>".encode()
        yield "duplicate-release", data.replace(field, field * 2, 1)
    # tgGAEBInfo/VersDate (3.1, 2009-12) and tgGAEBVersDate (3.2–3.4).
    other = {
        ("3.1", "87"): "2007-06",
        ("3.2", "84Z"): "2013-10",
        ("3.3", "83"): "2023-01",
        ("3.4", "83"): "2021-05",
    }.get((version, phase))
    if other:
        root.find("{*}GAEBInfo/{*}VersDate").text = other
        yield "release", ET.tostring(root)
    # X89 3.2 tgGAEB/Invoice minOccurs=0.
    if (version, phase) == ("3.2", "89"):
        root.remove(root.find("{*}Invoice"))
        yield "no-invoice", ET.tostring(root)


def mutations(data, phase):
    yield from cost_elements(data, phase)
    yield from header_cases(data, phase)
    # XSD 1.0 Structures §3.4.4. Attribute names are expanded names.
    extra = data.replace(b"<GAEB ", b'<GAEB xmlns:f="urn:extra" a="1" f:a="2" ', 1)
    extra = extra.replace(b"<GAEBInfo>", b'<GAEBInfo f:a="3" a="4">', 1)
    yield "extra-attributes", extra.replace(b"<Date>", b'<Date a="5" f:a="6">', 1)
    # First line is wholly ASCII. The invalid byte is placed at a different
    # character column in each document, after a multi-byte Unicode scalar.
    rng = random.Random(data)
    spaces = rng.randrange(2, 24)
    prefix = b"<!--\xc3\xa4" + b" " * spaces
    yield "utf8", data.replace(b"\n", b"\n" + prefix + b"\xff-->\n", 1)
    yield "truncated", data[: rng.randrange(1, data.index(b"</GAEB>"))]
    declaration = (
        b'<!DOCTYPE GAEB [<!ENTITY ext SYSTEM "https://example.invalid/blocked">]>'
    )
    yield "entity", declaration + data.replace(b"<Date>", b"<Date>&ext;", 1)
    xsi = b'xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"'
    namespace = data.split(b'xmlns="', 1)[1].split(b'"', 1)[0]
    hint = (
        b'xsi:schemaLocation="' + namespace + b' https://example.invalid/blocked.xsd"'
    )
    yield "hint", data.replace(b"<GAEB ", b"<GAEB " + xsi + b" " + hint + b" ", 1)
    if phase == "83":
        qualified = data.replace(b"<GAEB ", b"<GAEB " + xsi + b" ", 1)
        single = b'xsi:schemaLocation="' + namespace + b'"'
        odd = qualified.replace(b"<GAEB ", b"<GAEB " + single + b" ", 1)
        yield "hint-odd", odd
        yield "hint-date", odd.replace(b"<Date>", b"<Date>!", 1)
        yield "hint-late", qualified.replace(b"<Award>", b"<Award " + hint + b">", 1)
        bad = hint.replace(b"blocked", b"&#37;XY")
        yield "hint-uri", qualified.replace(b"<GAEB ", b"<GAEB " + bad + b" ", 1)
        yield (
            "hint-no-ns",
            qualified.replace(
                b"<GAEB ", b'<GAEB xsi:noNamespaceSchemaLocation="3bad:x" ', 1
            ),
        )
    field = f"<DP>{phase}</DP>".encode()
    split = rng.randrange(1, len(phase))
    encoded = f"<![CDATA[{phase[:split]}]]><!--DP-->&#{ord(phase[split])};{phase[split + 1 :]}"
    yield "split-dp", data.replace(field, f"<DP>{encoded}</DP>".encode(), 1)
    yield "duplicate-dp", data.replace(field, field * 2, 1)
    text = rng.choice([b"!", b"&amp;", b"&#xA0;", b"<![CDATA[!]]>"])
    mixed = data.replace(b"<GAEBInfo>", b"<GAEBInfo>" + text, 1)
    yield (
        "mixed-text",
        mixed.replace(b"</Version>", b"</Version>!<![CDATA[#]]>&amp;", 1),
    )
    if phase == "31":
        depth = rng.randrange(512, 769)
        nested = b"<n>" * depth + phase.encode() + b"</n>" * depth
        yield "nested-dp", data.replace(field, b"<DP>" + nested + b"</DP>", 1)
    if phase == "84":
        # XML Schema Part 2 §3.3.8, ID is an NCName. Put a second
        # attribute before ID to distinguish attribute location from tag.
        tag = data.rindex(b"<", 0, data.index(b' ID="id1"'))
        comment = b"<!--" + "ä€𐍈".encode() * rng.randrange(120, 240) + b"-->"
        data = data[:tag] + comment + data[tag:]
        yield (
            "invalid-id",
            data.replace(b' ID="id1"', b' xmlns:a="urn:id" ID="bad id"', 1),
        )


def duplicate_headers(samples, root):
    folder = root / "duplicate-headers"
    folder.mkdir(exist_ok=True)
    for i, (xsd, source, version, phase, family, kind) in enumerate(samples):
        if kind != "foreign" or phase != "83":
            continue
        tree = ET.parse(source, ET.XMLParser(no_network=True, resolve_entities=False))
        header = tree.find("{*}GAEBInfo")
        header.addnext(deepcopy(header))
        path = folder / f"{i}.xml"
        path.write_bytes(ET.tostring(tree, encoding="utf-8"))
        yield xsd, path, version, phase, family, "duplicate-header"
