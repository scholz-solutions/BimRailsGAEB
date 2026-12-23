"""A file goes to a business partner. README.md says what each test is for."""

import re

import bimrails_gaeb
from gaeb_documents import documents, places
from gaeb_model import changes, contents, written
from gaeb_schemas import CASES, Edition, Schemas, each_version_and_phase
from gaeb_xml import canonical
from hypothesis import given, note
from hypothesis import strategies as st


@each_version_and_phase
@given(data=st.data())
def test_the_partner_gets_a_valid_file(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    other_edition, other_phase = data.draw(st.sampled_from(CASES))
    other_root = schemas.load(other_edition, other_phase).root
    # What is allowed elsewhere is what a program most easily gets wrong here.
    foreign = [n for n in places(other_root) if n not in places(schema.root)]
    topic = st.sampled_from(foreign or list(places(schema.root)))
    topics = data.draw(st.lists(topic, max_size=10))
    ours = documents(schema.root, edition.header(phase), "id", topics)
    header = other_edition.header(other_phase)
    theirs = documents(other_root, header, "other", topics)
    document, other = (
        bimrails_gaeb.read_str(canonical(data.draw(drawn))) for drawn in (ours, theirs)
    )

    for place, new, changed in data.draw(changes(document, other)):
        result = written(changed)
        note(f"{place.path}: {place.value!r} -> {new!r}\n{result}")

        if isinstance(result, str):
            assert schema.problem(result) is None
            again = bimrails_gaeb.read_str(result)
            assert again == changed or contents(again) == contents(changed)
            continue
        error, reason = str(result).split(": ", 1)
        path = re.sub(r"\[\d+\]", "", error).split("/")
        unknown = reason.startswith(("not allowed in", "not available in"))
        assert schema.allows(path) != unknown
