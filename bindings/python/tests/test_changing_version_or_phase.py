"""A file is saved as another version or phase. README.md says what each test is for."""

import bimrails_gaeb
from gaeb_documents import documents
from gaeb_model import contents, written
from gaeb_schemas import CASES, Edition, Schemas, each_version_and_phase
from gaeb_xml import canonical, expected
from hypothesis import given, note
from hypothesis import strategies as st
from lxml import etree

# The next steps of an award, by docs/gaeb-schema/processes/bill-of-quantities.md.
NEXT = {"81": "82", "82": "83", "83": "84 85", "84": "86", "85": "86", "86": "87"}


@each_version_and_phase
@given(data=st.data())
def test_the_content_stays_the_same(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    source = data.draw(documents(schema.root, edition.header(phase)))
    document = bimrails_gaeb.read_str(canonical(source))
    steps = [(edition, step) for step in NEXT.get(phase, "").split()]
    new_edition, new_phase = data.draw(
        st.sampled_from(steps or CASES) | st.sampled_from(CASES)
    )
    version = getattr(bimrails_gaeb.Version, new_edition.name)
    target = schemas.load(new_edition, new_phase)

    # The same change in the XML, which the schema judges.
    xml = canonical(source).replace(
        edition.namespace(phase), new_edition.namespace(new_phase), 1
    )
    moved = etree.fromstring(xml)
    for name, text in new_edition.header(new_phase).items():
        next(moved.iter(f"{{*}}{name}")).text = text
    changed = document.__replace__(version=version, phase=new_phase)
    result = written(changed)
    note(f"{new_edition.date} {new_phase}: {result}")

    if target.problem(canonical(moved)) is None:
        assert result == expected(moved)
    elif isinstance(result, str):
        # The library may express the same in the way of the other version.
        assert target.problem(result) is None
        assert contents(bimrails_gaeb.read_str(result)) == contents(changed)
