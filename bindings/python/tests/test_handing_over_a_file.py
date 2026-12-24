"""A file goes to a business partner. README.md says what each test is for."""

import bimrails_gaeb
from gaeb_documents import documents
from gaeb_schemas import CASES, Edition, Schemas, each_version_and_phase
from gaeb_xml import as_other, canonical, expected
from hypothesis import given
from hypothesis import strategies as st


@each_version_and_phase
@given(data=st.data())
def test_everything_in_a_document_is_in_the_file(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    # What has a place in one version and phase may not have one in another.
    own_edition, own_phase = data.draw(st.sampled_from(CASES))
    own = schemas.load(own_edition, own_phase)
    source = data.draw(documents(own.root, own_edition.header(own_phase)))
    document = bimrails_gaeb.read_str(canonical(source)).__replace__(
        version=getattr(bimrails_gaeb.Version, edition.name), phase=phase
    )
    written = bimrails_gaeb.write_string(document)
    assert bimrails_gaeb.read_str(written) == document

    # The same change in the XML, which the schema judges.
    wanted = as_other(source, (own_edition, own_phase), (edition, phase))
    if schemas.load(edition, phase).problem(canonical(wanted)) is None:
        assert written == expected(wanted)
