"""Other notations of a document in canonical XML that mean the same.

Canonical XML has one form for each tag and escapes `<` everywhere, so regular
expressions find its parts reliably.
"""

import re
from collections.abc import Callable

START = re.compile(r'<([\w:]+)((?: [\w:]+="[^"]*")*)>')
VENDOR = '<v:Qty xmlns:v="urn:vendor">9</v:Qty>'


def _version_3_0(xml: str) -> str:
    # The library reads version 3.0 as this edition of 3.1.
    return xml.replace(
        "<Version>3.1</Version><VersDate>2009-12",
        "<Version>3.0</Version><VersDate>2009-12",
    )


def _text_without_span(xml: str) -> str:
    # Two of them next to each other would be one text.
    span = r"(?<!</span>)<span>(\w(?:[^<&]*\w)?)</span>(?!<span>)"
    return re.sub(span, r"\1", xml)


def _outline_beside_complete_text(xml: str) -> str:
    outline = r"(<OutlineText>(?:(?!<OutlineText>).)*</OutlineText>)(</CompleteText>)"
    return re.sub(outline, r"\2\1", xml, flags=re.DOTALL)


def _in_every_element(added: str) -> Callable[[str], str]:
    return lambda xml: START.sub(lambda tag: tag[0] + added, xml)


def _indented(xml: str) -> str:
    return re.sub(r"(</[\w:]+>)(?=<)", "\\1\n  ", xml)


def _character_references(xml: str) -> str:
    return re.sub(r'(?<=>)[^<&"\s]', lambda text: f"&#x{ord(text[0]):X};", xml)


def _cdata(xml: str) -> str:
    return re.sub(r"(?<=>)([^<>&]+)(?=</)", r"<![CDATA[\1]]>", xml)


def _single_quotes(xml: str) -> str:
    def tag(start: re.Match[str]) -> str:
        attributes = re.findall(r' ([\w:]+)="([^"]*)"', start[2])
        quoted = [f"\n{k} = '{v.replace(chr(39), '&apos;')}'" for k, v in attributes]
        return f"<{start[1]}{''.join(reversed(quoted))} >"

    return START.sub(tag, xml)


def _prefix(xml: str) -> str:
    xml = re.sub(r"(</?)(?=\w+[ >\n])", r"\1g:", xml)
    return re.sub(r"\bxmlns(?==| = )", "xmlns:g", xml, count=1)


def _short_empty_tags(xml: str) -> str:
    return re.sub(r"<([\w:]+)([^<>]*)></\1>", r"<\1\2/>", xml)


def _declaration(xml: str) -> str:
    return f"\ufeff<?xml version='1.0' encoding='UTF-8'?>\n{xml}\n<!-- end -->\n"


# In the order in which they can be combined.
NOTATIONS: dict[str, Callable[[str], str]] = {
    "version 3.0": _version_3_0,
    "text without span": _text_without_span,
    "outline beside complete text": _outline_beside_complete_text,
    "indented": _indented,
    "elements of a vendor": _in_every_element(VENDOR),
    "comments": _in_every_element("<!-- c --><?pi x?>"),
    "character references": _character_references,
    "CDATA": _cdata,
    "single quotes": _single_quotes,
    "prefix": _prefix,
    "short empty tags": _short_empty_tags,
    "declaration": _declaration,
}


def rewritten(xml: str, names: set[str]) -> str:
    """The canonical XML in the notations with these names."""
    for name, rewrite in NOTATIONS.items():
        if name in names:
            xml = rewrite(xml)
    return xml
