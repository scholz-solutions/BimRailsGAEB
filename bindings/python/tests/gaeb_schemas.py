"""The official GAEB DA XML schemas of the phases 31 and 80 to 87.

They are under copyright and therefore not part of the repository. The first run
downloads them from gaeb.de and compares them with pinned checksums.
"""

import hashlib
import io
import re
import urllib.request
import zipfile
from pathlib import Path
from typing import NamedTuple

import pytest
import xmlschema
from lxml import etree
from xmlschema.validators import XsdElement

UPLOADS = "https://www.gaeb.de/wp-content/uploads/"


class Edition(NamedTuple):
    """An edition of the standard: version, date, phases and archives."""

    version: str
    date: str
    phases: str
    archives: dict[str, str]

    @property
    def name(self) -> str:
        """The name of the edition in the library, e.g. `V3_1_2009`."""
        year = f"_{self.date[:4]}" if self.version in {"3.1", "3.3"} else ""
        return f"V{self.version.replace('.', '_')}{year}"

    def header(self, phase: str) -> dict[str, str]:
        """The texts of the elements that name the version and phase of a file."""
        return {"Version": self.version, "VersDate": self.date, "DP": phase}

    def namespace(self, phase: str) -> str:
        """The namespace of the files of a phase."""
        name = "200407" if self.version == "3.1" else f"DA{phase}/{self.version}"
        return f"http://www.gaeb.de/GAEB_DA_XML/{name}"


EDITIONS = [
    Edition(
        "3.1",
        "2007-11",
        "81 82 83 84 85 86",
        {
            "2022/11/schema_gaeb-da-xml-3.1_20-11-2007_X81-X83_u_X85-X88.zip": "ec84698441a94f2e88fde9e746f95e3cf9dd005bd775e83a99444e366195bdc6",
            "2022/11/schema_gaeb-da-xml-3.1_20-11-2007_X84.zip": "29a75aba2c1a425e0baaee7985a2bd04b9a039f86e8f08d6759ebe5f892b84e1",
        },
    ),
    Edition(
        "3.1",
        "2009-12",
        "81 82 83 84 85 86 87",
        {
            "2022/11/Schema_GAEB_DA_XML_3.1_2009-12_X81-X83_u_X85-X87.zip": "69c3d2e8c08088851e77c1dac173a2cc4314336f32896c43fae70494797b1cab",
            "2022/11/Schema_GAEB_DA_XML_3.1_2009-12_X84.zip": "531812b0b8b0618acf54af49d297c9269c0441aceefd5db0862ecbd7807f546e",
        },
    ),
    Edition(
        "3.2",
        "2013-10",
        "31 80 81 82 83 84 85 86 87",
        {
            "2019/04/Leistungsverzeichnis.zip": "b655e955db75df43c82f49bea0a4246c19f25bcb2ad01186a6a14ffdae03fe76",
            "2019/04/Mengenermittlung_3.2_2013-10.zip": "f360a10886d164d7b4ddf297d3327b9e70a9b1194e50f76c4e59f88cf02d9267",
        },
    ),
    Edition(
        "3.3",
        "2021-05",
        "31 80 81 82 83 84 85 86 87",
        {
            "2021/06/2021-05_Leistungsverzeichnis.zip": "d4f19a79c46119ba6a7bbca1067bc2a26ccadb60d1b5fd8a82725f45b491e203",
            "2021/06/2021-05_Mengenermittlung.zip": "88e796ec1c26419edf4446dab24953a83b449c0983297ae9c7e25ca3500888f0",
        },
    ),
    Edition(
        "3.3",
        "2023-01",
        "31",
        {
            "2023/09/2023-01_Mengenermittlung.zip": "4301767daaddb79b5ea249f287d65eaa60debaf75dbbc6123ff44db6cd43c735"
        },
    ),
    Edition(
        "3.4",
        "2026-09",
        "31 80 81 82 83 84 85 86 87",
        {
            "2026/12/2026-09_Leistungsverzeichnis.zip": "68fab5432252165b2f94e7fa6ea9ba5478f58c6aafe2f41d465e7322853f0987",
            "2026/12/2026-09_Mengenermittlung.zip": "ef2a0e4860c172a269cc35e30e2729f5c0239ba71adb7466b661f76f65265b89",
        },
    ),
]


# The editions with bills of quantities. One edition has only quantity takeoffs.
BILLS = [edition for edition in EDITIONS if "83" in edition.phases]

# All supported versions and phases.
CASES = [(edition, phase) for edition in EDITIONS for phase in edition.phases.split()]


def _each(cases: list[tuple[Edition, str]]) -> pytest.MarkDecorator:
    ids = [f"{e.version}-{e.date}-X{p}" for e, p in cases]
    return pytest.mark.parametrize(("edition", "phase"), cases, ids=ids)


# Runs a test once per version and phase.
each_version_and_phase = _each(CASES)
# Only version 3.1 has no quantity takeoffs.
each_with_takeoffs = _each([(e, p) for e, p in CASES if e.version != "3.1"])
# Runs a test once per edition with bills of quantities.
each_edition = pytest.mark.parametrize(
    "edition", BILLS, ids=lambda e: f"{e.version}-{e.date}"
)

XML_SPACE = " \t\r\n"


def _download(path: str, sha256: str) -> bytes:
    with urllib.request.urlopen(UPLOADS + path, timeout=60) as response:
        data = response.read()
    if hashlib.sha256(data).hexdigest() != sha256:
        msg = f"{UPLOADS + path} has changed: unexpected checksum"
        raise ValueError(msg)
    return data


def _schema_path(edition: Edition, phase: str, folder: Path) -> Path:
    """The schema of a phase, downloaded to `folder` if it is not there."""
    folder /= edition.date
    for path, sha256 in edition.archives.items():
        done = folder / f"{sha256}.done"
        if done.exists():
            continue
        folder.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(io.BytesIO(_download(path, sha256))) as archive:
            for name in archive.namelist():
                if name.endswith(".xsd"):
                    (folder / Path(name).name).write_bytes(archive.read(name))
        done.touch()
    # Version 3.1 has one schema for all phases but 84.
    own = [*folder.glob(f"GAEB_DA_XML_{phase}*.xsd")]
    return (own or [*folder.glob("GAEB_DA_XML[ .]*xsd")])[0]


class Schema(NamedTuple):
    """The XSD of a version and phase, which decides what is valid."""

    root: XsdElement
    validator: etree.XMLSchema

    def problem(self, xml: str) -> str | None:
        """Why the XML is not valid, or `None` if it is."""
        document = etree.fromstring(xml)
        ids = {node.get("ID", "").strip(XML_SPACE) for node in document.iter()}
        for node in document.iter():
            # libxml2 does not check that a reference has a target, and refuses
            # white space around a date or time, which XML Schema allows.
            target = node.get("IDRef")
            if target is not None and target.strip(XML_SPACE) not in ids:
                return f"reference {target!r} to no ID"
            if node.text and re.fullmatch(r"\s*-?\d+[-:]\d\d.*\s*", node.text):
                node.text = node.text.strip(XML_SPACE)
        if self.validator.validate(document):
            return None
        why = str(self.validator.error_log[0])
        # In an ID, libxml2 accepts only the letters of the 4th edition of XML 1.0.
        return None if "xs:ID" in why and not why.isascii() else why


class Schemas:
    """Loads each schema when it is first needed."""

    def __init__(self, folder: Path) -> None:
        self._folder = folder
        self._loaded: dict[Path, Schema] = {}

    def load(self, edition: Edition, phase: str) -> Schema:
        """The schema of a version and phase."""
        path = _schema_path(edition, phase, self._folder)
        if path not in self._loaded:
            # `lax`, because some restrictions in the schemas of 3.4 are invalid.
            root = xmlschema.XMLSchema10(path, validation="lax").elements["GAEB"]
            validator = etree.XMLSchema(etree.parse(path))
            self._loaded[path] = Schema(root, validator)
        return self._loaded[path]
