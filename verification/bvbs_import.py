"""BVBS 3.3 AVA (11.06.2021) §§1, 2.1, 2.3 and Bauausführung (04.04.2024) §1."""

import re
from base64 import b64decode
from hashlib import sha256
from io import BytesIO
from pathlib import Path

import bimrails_gaeb as gaeb
from bvbs_visual import render_notes
from PIL import Image, ImageChops, ImageStat
from pypdf import PdfReader
from renumber import oz
from tender import name, xml
from tree_edits import fragments


def bid_labels(item):
    return [
        c.get("MarkLbl") for c in item.findall(".//{*}TextComplement[@Kind='Bidder']")
    ]


def pictures(node, count):
    images = list(node.iter("{*}image"))
    assert len(images) == count
    for image in images:
        assert image.get("Type") == "image/jpeg"
        data = b64decode(image.text)
        assert data.startswith(b"\xff\xd8") and data.rstrip(b"\0").endswith(b"\xff\xd9")


# BVBS AVA §1.2, PDF 46 p. 10. The PDF recompresses both JPEGs.
def printed_pictures(node, page):
    images = list(node.iter("{*}image"))
    cells = node.findall(".//{*}table[@org='TAB']/{*}tr/{*}td")
    assert len(cells) == 3 and images[1] in cells[2].iter("{*}image")
    for image, key in zip(images, ("/Image2", "/Image3"), strict=True):
        expected = page.images[key].image.convert("RGB")
        with Image.open(BytesIO(b64decode(image.text))) as actual:
            assert actual.size == expected.size
            difference = ImageChops.difference(
                actual.convert("RGB").resize((16, 16)), expected.resize((16, 16))
            )
            assert max(ImageStat.Stat(difference).mean) <= 2


def printed_content(extra, pdf):
    # PDF 46 pp. 7, 9 and 46. Ignore printer wrapping inside table cells.
    for index, page in ((4, 7), (6, 9), (8, 46)):
        text = "".join(pdf.pages[page - 1].extract_text().split())
        body = text.split("WährungsangabeninEUR", 1)[1].split("Druckdatum:", 1)[0]
        detail = extra[index].find("{*}DetailAddText")
        assert "".join("".join(detail.itertext()).split()) == body, page
    # Colour labels repeat. Compare RGB operators in print order.
    expected = [
        ",".join(str(round(v * 255)) for v in rgb)
        for rgb, op in pdf.pages[6].get_contents().operations
        if op == b"rg" and any(rgb)
    ]
    actual = [
        match[1]
        for span in extra[4].iter("{*}span")
        if (match := re.search(r"color:rgb\((.*?)\)", span.get("style", "")))
        and match[1] != "0,0,0"
    ]
    assert len(expected) == 14 and actual == expected


# BVBS AVA §1.2, PDF 46 pp. 3–10, 46, archives 47 and 49.
def printed_notes(doc, root):
    extra = list(doc.iter("{*}AddText"))
    assert len(extra) == 9
    pdf = PdfReader(root / "downloads/46.pdf")
    printed_content(extra, pdf)
    assert [n.findtext("{*}DetailAddText/{*}p/{*}span") for n in extra[:8]] == [
        "Vertragliche Regelungen oder Ähnliches",
        "Struktur des Musterleistungsverzeichnisses",
        "Hinweise zur Darstellung des LV's",
        "Textausrichtung",
        "Formatierungen und Zeichensätze",
        "Mögliche Schriftgrößen",
        "Tabulatoren und Tabellen",
        "Grafiken",
    ]
    paras = [
        p.get("style")
        for p in extra[3].findall("{*}DetailAddText/{*}p")
        if "".join(p.itertext())
    ]
    assert paras[1:5] == [
        f"text-align:{a};" for a in ("center", "left", "right", "justify")
    ]
    assert "text-indent:-38px" in paras[6] and "text-indent:38px" in paras[7]
    text = "".join(extra[3].itertext())
    expected = re.findall(r"1,45\s+(10\.\d+)\s+cm", pdf.pages[4].extract_text())
    assert text.count("\u00a0") == 40 and len(expected) == 19
    assert re.findall(r"1,45\xa0(10\.\d+)\xa0cm", text) == expected
    assert len(extra[3].find(".//{*}ul")) == 4 and len(extra[3].find(".//{*}ol")) == 3
    printed_fonts(extra[4], extra[5])
    tabs, grid = extra[6].iter("{*}table")
    assert len(tabs) == len(grid) == 5 and all(len(row) == 4 for row in grid)
    assert ["".join(c.itertext()) for c in grid[0]] == [
        "Zeichnungs-Nr.",
        "Text",
        "Zeichnungsdatum",
        "Index",
    ]
    pictures(extra[7], 2)
    printed_pictures(extra[7], pdf.pages[9])
    assert [
        sha256(b64decode(n.text)).hexdigest() for n in extra[7].iter("{*}image")
    ] == [
        "8ddc3b88fd405f91092f8fbf3691e4a745983d079284980dc4a88aa0d8fa934c",
        "b78c3cd43b95d3dd186b2c1b5a3458c7cac8ceb32a5c2c69659e3d54bebfadf1",
    ]


def printed_fonts(formatting, sizes):
    styles = {s.text: s.get("style") for s in formatting.iter("{*}span")}
    assert "font-weight:bold" in styles["Größe 14 und fett"]
    assert "font-style:italic" in styles["fett und kursiv, "]
    assert "vertical-align:sub" in styles["Tiefgestellt"]
    assert "vertical-align:super" in styles["Hochgestellt"]
    combined = styles["fett und kursiv und unterstrichen und durchgestrichen. "]
    assert {
        "text-decoration:underline",
        "text-decoration:line-through",
        "font-weight:bold",
        "font-style:italic",
    } <= set(combined.split(";"))
    samples = [n for n in sizes.iter("{*}span") if "Schriftgröße " in (n.text or "")]
    # PDF 46 p. 8, label "28", actual font 26 pt.
    points = [*range(3, 17), 18, 20, 22, 24, 26, 34, 36, 48]
    for node, size in zip(samples, points, strict=True):
        assert f"font-size:{size}pt;" in node.get("style")
        assert node.text.rstrip(".").endswith(f" {28 if size == 26 else size}")


def ava_text(doc, items, root):
    printed_notes(doc, root)
    assert len(doc.findall(".//{*}Remark")) == 14
    code = items["1.10.11.10"].find("{*}Description/{*}StLNo")
    assert (code.get("Type"), code.text) == ("StLB", "8911010341121202")
    lead = items["1.10.15.10"]
    assert lead.findtext("{*}SumDescr") == "Yes"
    assert [n.text for n in lead.iter("{*}SubDNo")] == ["1", "2", "3"]
    ref = items["1.10.16.10"]
    before = ref.getprevious()
    assert name(before) == "PerfDescr" and before.findtext("{*}PerfNo") == "1003"
    assert ref.find("{*}RefPerfNo").get("IDRef") == before.attrib["ID"]
    for end in ("11", "12"):
        repeated = items["1.10.20." + end]
        assert (
            repeated.find("{*}RefRNo").get("IDRef") == items["1.10.20.10"].attrib["ID"]
        )
    assert "2.1.1.20.A" in items
    pictures(items["2.1.1.30"].find(".//{*}DetailTxt"), 1)
    assert bid_labels(items["2.1.1.9999.Z"]) == ["61", "62", "63"]


def ava_groups(doc, items, areas):
    for series, numbers in enumerate((range(10, 14), range(20, 23), range(30, 35))):
        for number in numbers:
            entry = items[f"1.10.20.{number}"]
            assert entry.findtext("{*}ALNGroupNo") == "1"
            assert entry.findtext("{*}ALNSerNo") == str(series)
    catalog = [items[f"1.10.25.{i}"] for i in (10, 20, 30)]
    # BVBS AVA §1.10, X81 archive 47.
    (definition,) = doc.findall(".//{*}Ctlg[{*}CtlgID='CANKDEDI']")
    assert definition.findtext("{*}CtlgType") == "cost group DIN 276-06"
    assert definition.findtext("{*}CtlgName") == "DIN276_06"
    for item, code in zip(catalog, ("331", "332", "334"), strict=True):
        (link,) = item.findall("{*}CtlgAssign")
        assert link.findtext("{*}CtlgID") == definition.findtext("{*}CtlgID")
        assert link.findtext("{*}CtlgCode") == code
    assert all(n.findtext("{*}Provis") == "WithTotal" for n in catalog[:2])
    assert all(n.findtext("{*}Provis") in (None, "WithTotal") for n in items.values())
    for series, key in enumerate(("1.10.30", "1.10.40")):
        assert areas[key].findtext("{*}ALNBGroupNo") == "100"
        assert areas[key].findtext("{*}ALNBSerNo") == str(series)
    free = items["1.10.30.10"]
    assert free.findtext("{*}QtyTBD") == "Yes" and free.find("{*}Qty") is None
    assert items["1.10.40.30"].findtext("{*}NotAppl") == "Yes"
    assert [n.text for n in items["1.10.30.20"].findall("{*}QtySplit/{*}Qty")] == [
        "10.000",
        "20.000",
        "30.000",
        "40.000",
    ]
    assert areas["1.20"].find("{*}BoQBody/{*}Itemlist") is not None


def ava_markups(items):
    assert [
        key
        for key, n in items.items()
        if key.startswith("1.30.") and n.findtext("{*}MarkupIt") == "Yes"
    ] == ["1.30.10.10", "1.30.10.30"]
    assert items["1.30.10.40"].findtext("{*}MarkupType") == "IdentAsMark"
    for end in (40, 50, 70):
        assert items[f"1.30.20.{end}"].findtext("{*}MarkupType") == "AllInCat"
    for end, target in ((30, "1.30.30.20"), (40, "1.10.30.20")):
        entry = items[f"1.30.30.{end}"]
        assert entry.findtext("{*}MarkupType") == "ListInSubQty"
        ref = entry.find("{*}MarkupSubQty/{*}RefItem")
        assert ref.get("IDRef") == items[target].attrib["ID"]


# BVBS Bauausführung §1.15, PDF 51 p. 6.
def printed_plaster(root):
    page = PdfReader(root / "downloads/51.pdf").pages[5].extract_text()
    block = page.split("002.001.0040", 1)[1].split("Gruppensumme 002.001", 1)[0]
    lines = [row.strip() for row in block.splitlines()[1:] if row.strip()]
    assert len(lines) == 12
    return lines


def lines(item, tag):
    for p in item.find(".//{*}" + tag).iter("{*}p"):
        text = "".join("\n" if name(n) == "br" else n.text for n in p)
        yield from (row.strip() for row in text.split("\n"))


def construction(doc, items, areas, printed):
    assert not list(doc.iter("{*}UP", "{*}IT", "{*}Markup", "{*}Totals"))
    regular = items["001.001.0010"]
    assert regular.find("{*}Provis") is None and regular.findtext("{*}Qty") == "1.000"
    for end in ("1", "A"):
        assert items[f"001.001.0010.{end}"].findtext("{*}Provis") == "WithTotal"
    pictures(items["001.002.0010"].find(".//{*}DetailTxt"), 1)
    assert items["001.002.0030"].findtext("{*}Qty") == "12345678.012"
    for series, key in enumerate(("001.002.0040", "001.002.0050")):
        assert items[key].findtext("{*}ALNGroupNo") == "1"
        assert items[key].findtext("{*}ALNSerNo") == str(series)
    assert "002.000" in areas and "002.000.0000" in items
    assert items["002.001.0030"].findtext("{*}MarkupType") == "AllInCat"
    plaster = items["002.001.0040"]
    assert list(lines(plaster, "OutlineText")) == printed[:9]
    assert list(lines(plaster, "DetailTxt")) == printed[9:]
    assert bid_labels(items["002.002.0020"]) == ["60", "61"]
    # BVBS §1.17, offer 51 p. 7.
    lead = items["002.003.0010"]
    assert lead.findtext("{*}SumDescr") == "Yes"
    assert (lead.findtext("{*}Qty"), lead.findtext("{*}QU")) == ("1.000", "Stck")
    assert [
        tuple(part.findtext("{*}" + tag) for tag in ("SubDNo", "QtySpec", "Qty", "QU"))
        for part in lead.findall("{*}SubDescr")
    ] == [("01", "Yes", "2.000", "Stck"), ("02", "Yes", "3.000", "Stck")]
    assert max(areas) == "999.999"
    assert "999.999.9999" in items and max(items) == "999.999.9999.z"
    last = list(doc.iter("{*}Itemlist"))[-1][-1]
    assert name(last) == "Remark" and "Bauausführung beendet." in "".join(
        last.itertext()
    )


def run(root, rows, verdicts):
    out = root / "bvbs-import"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    files = {p.parent.name: (x, p) for x, p, *_, k, _ in rows if k == "foreign"}
    with manifest.open("w", encoding="utf-8") as probe:
        for archive, phase in (("47", "81"), ("52", "83")):
            xsd, source = files[archive]
            raw = source.read_bytes()
            target = out / f"BVBS.X{phase}"
            target.write_bytes(gaeb.Document(raw).to_bytes())
            with (out / f"{phase}.tsv").open("w", encoding="utf-8") as stream:
                for key, part in fragments(raw).items():
                    start = raw.index(part)
                    print(key, start, start + len(part), sep="\t", file=stream)
            print(xsd, target, "3.3", phase, source, "bvbs", sep="\t", file=probe)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 2, answers
    (out / "0040.txt").write_text("\n".join(printed_plaster(root)), encoding="utf-8")
    tree = xml((out / "BVBS.X81").read_bytes())
    (out / "notes.html").write_text(render_notes(tree), encoding="utf-8")


def check(root):
    rows = (root / "bvbs-import/probe.tsv").read_text(encoding="utf-8").splitlines()
    for row, count in zip(rows, (96, 40), strict=True):
        xsd, target, version, phase, source, _ = row.split("\t")
        raw = Path(source).read_bytes()
        doc = gaeb.Document(Path(target).read_bytes())
        assert (doc.version, doc.phase) == (version, phase)
        assert not doc.diagnostics and not doc.check_rules()
        assert not gaeb.Schema(Path(xsd)).validate(doc)
        assert doc.to_bytes() == raw
        editor = doc.editor()
        parts = fragments(raw)
        assert len(parts) == count
        for key, part in parts.items():
            assert editor.element(key).to_bytes() == part
        tree = xml(doc.to_bytes())
        items = {oz(n): n for n in tree.iter("{*}Item", "{*}MarkupItem")}
        areas = {oz(n): n for n in tree.iter("{*}BoQCtgy")}
        assert len(items) + len(areas) == count
        if phase == "81":
            ava_text(tree, items, root)
            ava_groups(tree, items, areas)
            ava_markups(items)
        else:
            printed = (root / "bvbs-import/0040.txt").read_text(encoding="utf-8")
            construction(tree, items, areas, printed.splitlines())
