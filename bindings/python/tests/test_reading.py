"""Reading: every GAEB file arrives completely, and nothing else is read.

What each test is for is in README.md.
"""

import re

import bimrails_gaeb
import pytest
from gaeb_documents import documents
from gaeb_model import rebuilt
from gaeb_notations import NOTATIONS, rewritten
from gaeb_schemas import EDITIONS, Edition, Schemas, each_version_and_phase
from gaeb_xml import canonical, expected
from hypothesis import given, note
from hypothesis import strategies as st
from lxml import etree

DEEPEST = 64
# Put into a file to damage it.
DAMAGE = [
    *["<", ">", "&", "</", "/>", "<x>", "</x>", "<x/>", "<1/>", "<x", "&u;", "&#1;"],
    *["]]>", "\x01", '"', "=", "x", "<!--", "--", "<x>" * DEEPEST + "</x>" * DEEPEST],
]


@each_version_and_phase
@given(data=st.data())
def test_every_notation_is_read_completely(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    document = data.draw(documents(schema.root, edition.header(phase)))
    notations = data.draw(st.sets(st.sampled_from(sorted(NOTATIONS))))
    xml = rewritten(canonical(document), notations)
    note(xml)

    read = bimrails_gaeb.read_str(xml)
    copy = rebuilt(read)

    assert copy == read
    assert bimrails_gaeb.write_string(copy) == expected(document)


def is_readable(xml: str) -> bool:
    """Whether it is XML by libxml2, not too deep, with a known version and phase."""
    try:
        root = etree.fromstring(xml.encode(), etree.XMLParser(huge_tree=True))
    except etree.XMLSyntaxError:
        return False
    if any(sum(1 for _ in node.iterancestors()) >= DEEPEST for node in root.iter()):
        return False
    texts = [root.findtext(p) for p in ("{*}GAEBInfo/{*}Version", "{*}Award/{*}DP")]
    version, phase = [(text or "").strip() for text in texts]
    known = {edition.version for edition in EDITIONS}
    return version in known and bool(re.fullmatch("8[0-7]", phase))


@each_version_and_phase
@given(data=st.data())
def test_only_gaeb_files_are_read(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    xml = canonical(data.draw(documents(schema.root, edition.header(phase))))
    # Most of what can be damaged is next to a tag. The first one is left alone,
    # because libxml2 refuses namespaces that are no URI, which is not XML's rule.
    first = xml.index(">")
    tags = [first + tag.start() for tag in re.finditer("[<>/]", xml[first:])]
    for at in data.draw(
        st.lists(st.sampled_from([*tags, len(xml)]), min_size=1, max_size=10)
    ):
        damage = data.draw(st.sampled_from(["", *DAMAGE]))
        rest = data.draw(st.sampled_from([at, at + 1, at + 5, len(xml)]))
        damaged = xml[:at] + damage + xml[rest:]
        note(f"{damage!r} at {at}, up to {rest}: {damaged}")

        if is_readable(damaged):
            bimrails_gaeb.read_str(damaged)
        else:
            with pytest.raises(
                ValueError, match="^(XML error|missing|invalid value): "
            ):
                bimrails_gaeb.read_str(damaged)
