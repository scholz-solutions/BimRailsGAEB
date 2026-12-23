"""A file goes to a business partner. README.md says what each test is for."""

import bimrails_gaeb
from gaeb_documents import documents
from gaeb_schemas import CASES, Edition, Schemas, each_version_and_phase
from gaeb_xml import canonical, expected
from hypothesis import given, note
from hypothesis import strategies as st
from lxml import etree


@each_version_and_phase
@given(data=st.data())
def test_the_partner_gets_a_valid_and_complete_file_or_none(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    # What is allowed in one version and phase may not be allowed in another.
    own_edition, own_phase = data.draw(st.sampled_from(CASES))
    own = schemas.load(own_edition, own_phase)
    source = data.draw(documents(own.root, own_edition.header(own_phase)))
    document = bimrails_gaeb.read_str(canonical(source)).__replace__(
        version=getattr(bimrails_gaeb.Version, edition.name), phase=phase
    )
    try:
        written = bimrails_gaeb.write_string(document)
    except ValueError as error:
        written = None
        note(f"refused: {error}")

    # The same change in the XML, which the schema judges.
    xml = canonical(source).replace(
        own_edition.namespace(own_phase), edition.namespace(phase), 1
    )
    wanted = etree.fromstring(xml)
    for name, text in edition.header(phase).items():
        next(wanted.iter(f"{{*}}{name}")).text = text
    schema = schemas.load(edition, phase)
    if schema.problem(canonical(wanted)) is None:
        assert written == expected(wanted)
    elif written is not None:
        # The library may write the same text in the way of the other version.
        assert schema.problem(written) is None
        texts = [
            "".join("".join(etree.fromstring(x).itertext()).split())
            for x in (written, expected(wanted))
        ]
        assert texts[0] == texts[1]
