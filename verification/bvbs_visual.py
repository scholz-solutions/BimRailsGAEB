"""BVBS AVA §1.2. Compare the X81 notes visually with PDF 46 pp. 3–10 and 46."""

import re
from base64 import b64decode, b64encode
from html import escape

from lxml import etree

HEADER = """<!doctype html>
<html lang="de"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'">
<title>X81 · Zusatztexte nach Import und Export</title>
<style>
@page {size:A4; margin:30mm 15mm}
html {font:10pt Arial,"Liberation Sans",sans-serif; print-color-adjust:exact; -webkit-print-color-adjust:exact}
body,p,ol,ul {margin:0}
p,li {orphans:2; widows:2}
span {white-space:pre-wrap}
img {vertical-align:bottom; max-width:100%; height:auto}
table {border-collapse:collapse; border-spacing:0; max-width:100%}
td {box-sizing:border-box}
table:not(.tabs) td {overflow-wrap:anywhere}
tr, img {break-inside:avoid}
ol,ul {padding-left:1.75em}
.page {break-after:page}
@media screen {
 html {background:#eee}
 body {margin:1rem auto; background:white; padding:15mm; max-width:180mm}
 .page {margin:10mm 0; border-top:1px dashed gray}
}
</style></head><body>"""
FONTS = {
    "Arial": 'Arial,"Liberation Sans",sans-serif',
    "Times New Roman": '"Times New Roman","Liberation Serif",serif',
    "Courier New": '"Courier New","Liberation Mono",monospace',
}
PROPERTIES = {
    "text-align": "left|center|right|justify",
    "vertical-align": "top|sub|super",
    "text-decoration": "underline|line-through",
    "text-indent": r"-?\d+px",
    "margin-left": r"\d+px",
    "margin-right": r"\d+px",
    "font-size": r"\d+pt",
    "line-height": r"\d+px",
    "font-style": "italic",
    "font-weight": "bold",
    "color": r"rgb\(\d{1,3},\d{1,3},\d{1,3}\)",
    "list-style": "decimal",
    "border-style": "solid",
    "width": r"\d+",
    **{f"border-{e}": r"\d+(px solid)?" for e in ("left", "right", "top", "bottom")},
}


def style(field):
    key, value = field.strip().split(":", 1)
    if key == "font-family":
        value = FONTS[value]
    elif not re.fullmatch(PROPERTIES[key], value):
        raise ValueError(field)
    if value.isdigit():
        if key.startswith("border-"):
            key += "-width"
        value += "px"
    return key, value


def styles(node, unbounded):
    css = {}
    decorations = []
    for field in node.get("style", "").split(";"):
        if not field.strip():
            continue
        key, value = style(field)
        if key == "text-decoration":
            decorations.append(value)
            continue
        if key == "width" and unbounded:
            continue
        css[key] = value
    if decorations:
        css["text-decoration"] = " ".join(decorations)
    if node.get("valign") == "top":
        css.setdefault("vertical-align", "top")
    return ";".join(k + ":" + v for k, v in css.items())


def content(node):
    if node.tag.rsplit("}", 1)[-1] == "span":
        assert not len(node)
        return escape(node.text or "")
    assert not (node.text or "").strip()
    assert all(not (child.tail or "").strip() for child in node)
    return "".join(render(c) for c in node)


def image(node):
    if node.get("Encoding") != "base64" or node.get("Type") != "image/jpeg":
        raise ValueError("expected an embedded JPEG")
    payload = b64decode("".join(node.text.split()), validate=True)
    if not payload.startswith(b"\xff\xd8\xff"):
        raise ValueError("not JPEG")
    code = b64encode(payload).decode("ascii")
    return f'<img alt="" width="{int(node.get("width"))}" src="data:image/jpeg;base64,{code}">'


def render(node):
    tag = etree.QName(node).localname
    if tag == "image":
        return image(node)
    if tag == "page":
        return '<div class="page"></div>'
    if tag == "br":
        return "<br>"
    if tag not in {"p", "span", "ul", "ol", "li", "table", "tr", "td"}:
        raise ValueError(tag)
    span = int(node.get("colspan", "1"))
    # HTML caps colspan at 1000. Oversized trailing TAB cells have no following stop.
    unbounded = (
        span > 1000
        and node.getparent().getparent().get("org") == "TAB"
        and node.getnext() is None
    )
    attrs = ""
    if span > 1 and not unbounded:
        attrs += f' colspan="{span}"'
    if tag == "table":
        if node.get("org") == "TAB":
            attrs += ' class="tabs"'
        attrs += f' cellpadding="{int(node.get("cellpadding", "0"))}"'
    css = styles(node, unbounded)
    if css:
        attrs += f' style="{escape(css)}"'
    text = content(node)
    if tag == "p" and not any(node.itertext()) and node.find(".//{*}image") is None:
        text += "<br>"
    return f"<{tag}{attrs}>{text}</{tag}>"


def render_notes(tree):
    notes = list(tree.iter("{*}AddText"))
    body = []
    previous = None
    for n in notes:
        if previous is not None and n.getprevious() is not previous:
            body.append('<div class="page"></div>')
        previous = n
        title = "".join(n.find("{*}OutlineAddText").itertext())
        detail = n.find("{*}DetailAddText")
        body.append(
            f'<section aria-label="{escape(title)}">{content(detail)}</section>'
        )
    return HEADER + "\n".join(body) + "</body></html>"
