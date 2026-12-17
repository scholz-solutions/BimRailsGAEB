"""Level 3: files from AVA programs, on this machine only.

Run with `--practice DIR`; without it every test here is skipped. The files
may be wrong in any way, so only the properties that hold whatever a file is
worth are checked: a result or an error and never a crash (K13), the round
trip (K1), the identity (K2) and a verdict equal to System.Xml (K3). Amounts
are never an expectation.

The session writes `<gaeb-data>/practice.tsv`: every finding code with its
severity, version, phase, the number of findings and of files, and how the
library deals with it. The catalog holds no name and no content of any file,
and the files never enter the repository.
"""

import csv
from collections import Counter
from collections.abc import Iterator
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
import pytest
from canonical import exact, same
from check import Reference, located, reference, schema
from foreign import select
from lxml import etree as ET

PARSER = ET.XMLParser(no_network=True, resolve_entities=False)
# How the library deals with a kind of finding. The severity comes from the
# source of the rule, so the first two follow from the finding alone; the
# third is observed: the document gives no model to work on.
TOLERATED = "tolerated: a hint, the document is processed"
PROCESSED = "processed despite the error: reported, the model is available"
BLOCKED = "prevents processing: the document has no model"
NOT_XML = "prevents processing: not well-formed XML, nothing else runs"


class Kind(NamedTuple):
    code: str
    severity: str
    version: str
    phase: str
    handling: str


class Catalog:
    def __init__(self) -> None:
        self.findings: Counter[Kind] = Counter()
        self.files: Counter[Kind] = Counter()

    def add(self, kinds: list[Kind]) -> None:
        self.findings.update(kinds)
        self.files.update(set(kinds))

    def write(self, path: Path) -> None:
        with path.open("w", newline="", encoding="utf-8") as out:
            table = csv.writer(out, delimiter="\t", lineterminator="\n")
            table.writerow([*Kind._fields, "findings", "files"])
            for kind in sorted(self.findings):
                table.writerow([*kind, self.findings[kind], self.files[kind]])


def pytest_generate_tests(metafunc: pytest.Metafunc) -> None:
    if "practice" not in metafunc.fixturenames:
        return
    folder: Path | None = metafunc.config.getoption("practice")
    files = (
        sorted(
            p
            for p in folder.rglob("*")
            if p.is_file() and p.suffix.lower().startswith((".x", ".d"))
        )
        if folder
        else []
    )
    # A number names the file in reports: its own name may identify a project.
    params = [pytest.param(p, id=f"file-{n:05}") for n, p in enumerate(files, 1)]
    if not params:
        params = [pytest.param(None, marks=pytest.mark.skip("needs --practice DIR"))]
    metafunc.parametrize("practice", params)


@pytest.fixture(scope="session")
def root(pytestconfig: pytest.Config) -> Path:
    path: Path = pytestconfig.getoption("gaeb_data")
    return path.resolve()


@pytest.fixture(scope="session")
def oracle(root: Path, pytestconfig: pytest.Config) -> Iterator[Reference]:
    timeout: float = pytestconfig.getoption("oracle_timeout")
    with reference(root, timeout) as validator:
        yield validator


@pytest.fixture(scope="session")
def catalog(root: Path) -> Iterator[Catalog]:
    found = Catalog()
    yield found
    if found.findings:
        found.write(root / "practice.tsv")


def handling(doc: gaeb.Document, finding: gaeb.Diagnostic) -> str:
    if finding.severity == "hint":
        return TOLERATED
    try:
        doc.model()
    except gaeb.GaebError:
        return BLOCKED
    return PROCESSED


def test_practice(
    oracle: Reference, root: Path, catalog: Catalog, practice: Path
) -> None:
    raw = practice.read_bytes()
    # K13: reading gives a document for any bytes.
    doc = gaeb.Document(raw)
    try:
        written = bytes(doc.to_bytes())
    except gaeb.GaebError as refused:
        # One finding, marked as not a GAEB error, and nothing else runs.
        assert refused.code.startswith("xml."), refused
        assert [d.code for d in doc.diagnostics] == [refused.code]
        catalog.add([Kind(refused.code, "error", "", "", NOT_XML)])
        return
    # K1: the output is the input in Canonical XML 2.0, and writing it again
    # changes nothing.
    assert same(written, raw)
    if (expected := exact(written)) is not None:
        assert written == expected
    assert bytes(gaeb.Document(written).to_bytes()) == written
    findings = [*doc.diagnostics, *doc.warnings]
    try:
        version, phase = doc.version, doc.phase
    except gaeb.GaebError as unidentified:
        # K2: a file without an unambiguous identity says why.
        assert unidentified.code in {d.code for d in doc.diagnostics}
        catalog.add([Kind(d.code, d.severity, "", "", BLOCKED) for d in findings])
        return
    # K3: the verdict of System.Xml on the XSD of the file's release.
    release = ET.fromstring(written, PARSER).findtext("{*}GAEBInfo/{*}VersDate")
    entry = select(root / "files", version, phase, release)
    entry = entry or select(root / "files", version, phase)
    assert entry is not None, (version, phase)
    errors = schema(entry.xsd).validate(doc)
    assert (not errors) == (oracle.validate(entry.xsd, written) is not None)
    located(errors)
    findings += [*errors, *doc.check_rules()]
    catalog.add(
        [Kind(d.code, d.severity, version, phase, handling(doc, d)) for d in findings]
    )
