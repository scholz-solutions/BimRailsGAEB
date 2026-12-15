"""BVBS Mengenermittlung 3.3 §§2.3, 2.7. Run after measurements.py with the local wheel."""

import re
import sys
from decimal import Decimal
from io import BytesIO
from pathlib import Path
from xml.etree import ElementTree as ET

import bimrails_gaeb as gaeb
from pypdf import PdfReader
from reportlab.lib.pagesizes import A4
from reportlab.lib.utils import ImageReader
from reportlab.pdfbase.pdfmetrics import registerFont
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen.canvas import Canvas

NAME = "Ausgabe Pruefdatei GAEB DA XML 3.3 – Mengenermittlung.PDF"
INK, TEAL, MUTED = "#16354A", "#006A67", "#435F71"


def records(root, source):
    doc = gaeb.Document(source.read_bytes())
    order = ET.parse(next((root / "files/58").glob("*.[Xx]86")))
    items = order.findall(".//{*}Itemlist/{*}Item")
    for m, item in zip(doc.measurements(), items, strict=True):
        assert (m.item, m.index) == (item.get("RNoPart"), item.get("RNoIndex"))
        if m.rows:
            oz = ".".join(filter(None, [*m.categories, m.item, m.index]))
            title = " ".join(item.find(".//{*}TextOutlTxt").itertext())
            yield oz, " ".join(title.split()), item.findtext("{*}QU"), m


def amount(value):
    return f"{value:,.3f}".translate(str.maketrans(".,", ",."))


def fixed(field):
    # REB 23.003 (2009) §2.2.2.2. Only insert the implicit decimal separator.
    digits = field.strip()
    return digits[:-3] + "," + digits[-3:] if digits.isdigit() else digits


def formula(row):
    if row[29:31] == "91":
        return row[31:69].strip()
    return "  ".join(
        (fixed(row[start:end]) + " " + row[end]).strip()
        for start, end in ((31, 40), (41, 47), (48, 54), (55, 61), (62, 68))
    ).strip()


def overview(y, pages, label, band):
    band(y, INK, 19)
    label(39, y, "Positionsübersicht", 10, "white", True)
    label(-554, y, "Seite", 9, "white", True)
    for n, part in enumerate(pages, 1):
        for oz, title, _, _ in part:
            y -= 17
            band(y, "#F2F6F8" if n % 2 else "#FAFBFC")
            label(39, y, oz, 9, TEAL, True)
            label(133, y, title)
            label(-554, y, str(n))
    return y - 34


def detail(y, line, label, doc, drawing, subtotals):
    y -= 15
    row, mark = line.row, line.row[12]
    label(39, y, line.address, 9, MUTED)
    label(89, y, mark, 9, TEAL, True)
    label(110, y, line.explanation, 9, MUTED if mark == "*" else INK)
    if mark != "*":
        label(-216, y, row[22].strip() + fixed(row[23:29]))
        label(228, y, row[29:31], 9, TEAL, True)
        label(254, y, formula(row))
    if line.value is not None:
        value = amount(line.value)
        label(-554, y, f"({value})" if mark == "H" else value, 9, INK, True)
    if mark == "Z":
        y -= 15
        label(-451, y, "Zwischensumme", 9, MUTED)
        label(-554, y, f"({amount(subtotals[line.address + '='])})", 9, MUTED)
    if line.image:
        assert line.image == "musterzeichnung.jpg"
        y -= 261
        doc.drawImage(
            ImageReader(BytesIO(drawing)),
            119,
            y,
            357,
            252,
            preserveAspectRatio=True,
        )
    return y


def draw(drawing, positions):
    result = BytesIO()
    registerFont(TTFont("Body", "Vera.ttf"))
    registerFont(TTFont("Bold", "VeraBd.ttf"))
    doc = Canvas(result, pagesize=A4, invariant=1)
    doc.setTitle("Mengenermittlung | BVBS GAEB Musterdatei 3.3")
    doc.setAuthor("BIMRails")
    # The two subtotals are also referenced by formula 91 at 0005D0 and 0005G0.
    subtotals = {
        r.row[31:69].strip(): r.value
        for *_, m in positions
        for r in m.rows
        if r.row[29:31] == "91"
    }
    pages = (
        positions[:3],
        positions[3:4],
        positions[4:6],
        positions[6:9],
        positions[9:],
    )

    def label(x, y, text, size=9, color=INK, bold=False):
        doc.setFillColor(color)
        doc.setFont("Bold" if bold else "Body", size)
        (doc.drawString if x > 0 else doc.drawRightString)(abs(x), y, text)

    def band(y, color, height=17):
        doc.setFillColor(color)
        doc.rect(32, y - 5, 531, height, fill=1, stroke=0)

    for page, group in enumerate(pages, 1):
        label(32, 800, "BIMRails", 14, TEAL, True)
        label(
            -563, 801, "BVBS-Prüfdatei    /    GAEB DA XML 3.3    /    X31", 10, MUTED
        )
        band(792, TEAL, 1.5)
        label(32, 754, "Mengenermittlung", 23, INK, True)
        label(-563, 756, "BVBS GAEB Musterdatei 3.3", 12, INK, True)
        label(
            32,
            733,
            "Auftrag BVBS-4711    /    Grundmenge    /    REB 23.003 (2009)",
            10,
            MUTED,
        )
        y = 697
        if page == 1:
            y = overview(y, pages, label, band)
        band(y, INK, 19)
        for x, text in (
            (39, "Adresse"),
            (87, "Kz"),
            (110, "Erläuterung"),
            (-216, "Faktor"),
            (228, "Fn"),
            (254, "Rechenansatz"),
            (-554, "Ergebnis"),
        ):
            label(x, y, text, 9, "white", True)
        for oz, title, unit, m in group:
            y -= 24
            label(39, y, oz, 10, TEAL, True)
            label(133, y, title, 10, INK, True)
            y -= 4
            for line in m.rows:
                y = detail(y, line, label, doc, drawing, subtotals)
            y -= 20
            band(y, "#DFF2EF", 18)
            label(39, y, "Summe Position  " + oz, 9, TEAL, True)
            label(-451, y, unit, 9, TEAL, True)
            label(-554, y, amount(m.total), 10, TEAL, True)
            y -= 4
        assert y > 54, y
        band(53, "#B7CDD1", 1)
        label(
            32,
            30,
            "*  Kommentar       H  Hilfswert       Z  Zwischensumme       Fn  Formelnummer",
            9,
            MUTED,
        )
        label(-563, 30, f"Seite {page} von {len(pages)}", 9, INK, True)
        doc.showPage()
    doc.save()
    return result


def placement(page):
    labels, images = {}, []

    def text(value, _matrix, position, *_):
        labels[value.strip()] = position[5]

    def operator(op, _args, matrix, _position):
        if op == b"Do":
            images.append(tuple(matrix))

    page.extract_text(visitor_text=text, visitor_operand_before=operator)
    # ReportLab draws the JPEG as a transformed unit square, with y increasing upwards.
    ((width, a, b, height, x, y),) = images
    assert a == b == 0 and 0 <= x < x + width <= page.mediabox.width
    assert labels["001.002.0030"] > labels["0004I0"] > y + height > y > labels["0004I5"]


def extract(path, drawing, *, generated=False):
    pdf = PdfReader(path)
    # BVBS shares the image resources across all pages. Count drawn images only.
    pages = [
        p
        for p in pdf.pages
        for args, op in p.get_contents().operations
        if op == b"Do" and p.images[args[0]].data == drawing
    ]
    assert len(pages) == 1
    if generated:
        placement(pages[0])
    for p in pdf.pages:
        for line in p.extract_text(extraction_mode="layout").splitlines():
            key = "".join(line.split()).removeprefix("Zwischensumme")
            if re.match(r"\d{4}[A-Z]\d|SummePosition|\([\d.,]+\)$", key):
                yield key


def criteria(lines):
    # BVBS §§2.5–2.6 specify "neu" and factor 999. PDF 56 omits the factor.
    # Reference 54 in measurements.tsv uses the specified factor in DuckDB.
    source = Path(__file__).with_name("measurements.tsv").read_text(encoding="utf-8")
    totals = {
        key: amount(Decimal(value))
        for ref, key, value in (row.split("\t") for row in source.splitlines())
        if ref == "54"
    }
    changes = {
        "0004O5910004P0=15.345,000": "0004O5neu999,000910004P0=" + totals["0004O5"],
        "0004P0HNeu04155,00099,000(15.345,000)": "0004P0Hneu04155,00099,000(15.345,000)",
        "SummePosition001.002.0030m218.481,000": "SummePosition001.002.0030m2"
        + totals["001.002.0030"],
    }
    assert changes.keys() <= set(lines)
    return [changes.get(line, line) for line in lines]


def check(root, *, archive=False):
    drawing = (root / "files/59/Musterzeichnung.jpg").read_bytes()
    original = next((root / "files/57").glob("*.[Xx]31"))
    export = root / "measurements" / ("Ex" + original.name)
    for source, reference, counts in (
        (original, "55.pdf", (105, 49, 14)),
        (root / "measurements/Ex-print.X31", "56.pdf", (109, 52, 14)),
        (export, "56.pdf", (109, 52, 14)),
    ):
        positions = list(records(root, source))
        rows = [r for *_, m in positions for r in m.rows]
        assert (
            len(rows),
            sum(r.value is not None for r in rows),
            len(positions),
        ) == counts
        result = draw(drawing, positions)
        expected = list(extract(root / "downloads" / reference, drawing))
        assert len(expected) == counts[0] + 2 + counts[2]
        if source == export:
            expected = criteria(expected)
        for actual, line in zip(
            extract(result, drawing, generated=True), expected, strict=True
        ):
            assert actual == line, (actual, line)
        if archive and source == export:
            (root / NAME).write_bytes(result.getvalue())
    print(
        f"{NAME} – 109 Adressen, 52 Ergebnisse, 2 Zwischensummen, 14 Positionssummen und Musterzeichnung geprüft."
    )


if __name__ == "__main__":
    check(Path(sys.argv[1]), archive=True)
