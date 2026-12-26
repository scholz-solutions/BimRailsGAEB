"""The official GAEB DA XML schemas of the phases 31, 50 to 52, 80 to 89 and
93 to 97, including those of time contracts (83Z to 86ZE).

The trade phases 93, 94, 96 and 97 have the same schema in each version, so one of them
is enough for each version. The invoice phases 89 and 89B are the same in 3.3 and 3.4,
and those of time contracts nearly are.

They are under copyright and therefore not part of the repository. The first run
downloads them from gaeb.de and compares them with pinned checksums.
"""

import hashlib
import io
import re
import urllib.request
import zipfile
from pathlib import Path
from typing import Any, NamedTuple

import pytest
import xmlschema
from lxml import etree
from xmlschema.validators import (
    XsdFractionDigitsFacet,
    XsdGroup,
    XsdMaxLengthFacet,
    XsdPatternFacets,
    XsdTotalDigitsFacet,
)

UPLOADS = "https://www.gaeb.de/wp-content/uploads/"


# What the library calls the phases. The number behind the dot of the phases 50 and 51
# says how the costs are numbered.
KINDS = {
    "31": "quantity determination",
    "50": "cost catalogue",
    "51": "cost determination",
    "52": "calculation",
    "80": "catalogue",
    "81": "specification",
    "82": "cost estimate",
    "83": "tender",
    "84": "bid",
    "85": "alternative bid",
    "86": "order",
    "83Z": "time contract tender",
    "84Z": "time contract bid",
    "86ZR": "time contract",
    "86ZE": "call order",
    "87": "order confirmation",
    "89": "invoice",
    "89B": "invoice supplement",
    "93": "price inquiry",
    "94": "quotation",
    "96": "purchase order",
    "97": "purchase order confirmation",
}
PHASES = {kind: phase for phase, kind in KINDS.items()}


def kind_of(phase: str) -> Any:
    """What the library calls a phase."""
    return KINDS[phase.split(".")[0]]


def has_costs(phase: str) -> bool:
    """Whether the files of a phase contain the costs of a project."""
    return phase[:2] in {"50", "51"}


def is_invoice(phase: str) -> bool:
    """Whether the files of a phase contain an invoice for a bill of quantities."""
    return phase.startswith("89")


def is_trade(phase: str) -> bool:
    """Whether the files of a phase contain an order between customer and supplier."""
    return phase[0] == "9"


def is_time_contract(phase: str) -> bool:
    """Whether the files of a phase contain a time contract."""
    return "Z" in phase


class Edition(NamedTuple):
    """An edition of the standard: version, date, phases and archives."""

    version: str
    date: str
    phases: str
    archives: dict[str, str]

    @property
    def name(self) -> Any:
        """The name of the edition in the library, e.g. `3.1-2009`."""
        year = f"-{self.date[:4]}" if self.version in {"3.1", "3.3"} else ""
        return f"{self.version}{year}"

    def header(self, phase: str) -> dict[str, str]:
        """The texts of the elements that name the version and phase of a file."""
        return {"Version": self.version, "VersDate": self.date, "DP": phase}

    def namespace(self, phase: str) -> str:
        """The namespace of the files of a phase."""
        if self.version == "3.1":
            name = "200706" if is_trade(phase) else "200407"
        else:
            name = f"DA{phase.split('.')[0]}/{self.version}"
        return f"http://www.gaeb.de/GAEB_DA_XML/{name}"


EDITIONS = [
    Edition(
        "3.1",
        "2007-11",
        "81 82 83 84 85 86 93",
        {
            "2022/11/schema_gaeb-da-xml-3.1_20-11-2007_X81-X83_u_X85-X88.zip": "ec84698441a94f2e88fde9e746f95e3cf9dd005bd775e83a99444e366195bdc6",
            "2022/11/schema_gaeb-da-xml-3.1_20-11-2007_X84.zip": "29a75aba2c1a425e0baaee7985a2bd04b9a039f86e8f08d6759ebe5f892b84e1",
            "2022/11/schema_gaeb-da-xml-3.1_20-11-2007_X93_X94_X96_X97.zip": "15d29cdf43d50ea9ab337c5f8e8c62dc709658282fad7b165e4f6ada15561348",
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
        "31 52 80 81 82 83 84 85 86 87 89 94",
        {
            "2019/04/Handel.zip": "571dba986fe7b8d9aca05ae24ab0956e72cf070a7dcb61a4ecc034d4406e647d",
            "2019/04/Kalkulation_3.2_2013-10.zip": "7fa4ee0701c5faef5b7a84c833161984bc2a7845173b3e9010f178713e8d3081",
            "2019/04/Leistungsverzeichnis.zip": "b655e955db75df43c82f49bea0a4246c19f25bcb2ad01186a6a14ffdae03fe76",
            "2019/04/Mengenermittlung_3.2_2013-10.zip": "f360a10886d164d7b4ddf297d3327b9e70a9b1194e50f76c4e59f88cf02d9267",
            "2019/04/Rechnung_3.2_2013-10.zip": "0250a104e048ee48249f3e457f598bf7fa5e215f01397a20cd5ead74da1775c4",
        },
    ),
    # Only the files of time contracts have this edition of 3.2.
    Edition(
        "3.2",
        "2014-03",
        "83Z 84Z 86ZR 86ZE",
        {
            "2019/04/Zeitvertrag_3.2_2014-03.zip": "7b99e84c7726eaa7ac67cf4100b9058f9a853475a200e906aefd7687efb2beed"
        },
    ),
    Edition(
        "3.3",
        "2021-05",
        "31 50.1 50.2 51.1 51.2 52 80 81 82 83 84 85 86 87 83Z 86ZE 89B 96",
        {
            "2021/06/2021-05_Handel.zip": "7b9a8d2decd1a80fee8a0ec749f09bbd856c6ffa64ec757f7267405e3f51b60f",
            "2021/06/2021-05_Kosten_und_Kalkulation.zip": "41fc1b1f0b999ffcf2c6d2766167cbacc7c0ba7f7d400d269be087e0a7898b70",
            "2021/06/2021-05_Leistungsverzeichnis.zip": "d4f19a79c46119ba6a7bbca1067bc2a26ccadb60d1b5fd8a82725f45b491e203",
            "2021/06/2021-05_Mengenermittlung.zip": "88e796ec1c26419edf4446dab24953a83b449c0983297ae9c7e25ca3500888f0",
            "2021/06/2021-05_Rechnung.zip": "fe54f6da6ccf5da36bb78bd07a97d5d7fe14d03c515459a4e9f45316595e91f1",
            "2021/06/2021-05_Zeitvertrag.zip": "169335068c52cb9159546eb125cb5984ccfca1a73fbbd218d9ea85f1c000ff42",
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
        "31 50.1 50.2 51.1 51.2 52 80 81 82 83 84 85 86 87 84Z 86ZR 89 97",
        {
            "2026/12/2026-09_Handel.zip": "3e6c53ecda0cde3f2a377af9a7c72c25f551ab5fcf383bda766a3487a2b2c9cd",
            "2026/12/2026-09_Kosten_und_Kalkulation.zip": "6e1ec6f3e8ec2d54f055d33399d10273c2f8d952c319210081f65a3d1429cbda",
            "2026/12/2026-09_Leistungsverzeichnis.zip": "68fab5432252165b2f94e7fa6ea9ba5478f58c6aafe2f41d465e7322853f0987",
            "2026/12/2026-09_Mengenermittlung.zip": "ef2a0e4860c172a269cc35e30e2729f5c0239ba71adb7466b661f76f65265b89",
            "2026/12/2026-09_Rechnung.zip": "58574da0b9f821a4dc6c5df3ee72386b282578d873f93d2ac0fefb97054b35f4",
            "2026/12/2026-09_Zeitvertrag.zip": "c025b3d14a98a2bb3ff93744548e280ed7d9d03956ad438b9597875729fbe002",
        },
    ),
]


# The supported versions and phases, without those whose schema is the same as another
# one or nearly so. The top of this file names them.
CASES = [(edition, phase) for edition in EDITIONS for phase in edition.phases.split()]


def _each(cases: list[tuple[Edition, str]]) -> pytest.MarkDecorator:
    ids = [f"{e.version}-{e.date}-X{p}" for e, p in cases]
    return pytest.mark.parametrize(("edition", "phase"), cases, ids=ids)


# Runs a test once per version and phase.
each_version_and_phase = _each(CASES)
# Runs a test once per version and phase in which a client asks for bids.
each_tender = _each([(e, p) for e, p in CASES if p in {"83", "83Z"}])
# The phases of the trade and of time contracts have no calculated amounts.
each_with_amounts = _each(
    [(e, p) for e, p in CASES if not is_trade(p) and not is_time_contract(p)]
)
# Neither version 3.1 nor costs, calculations, the trade and time contracts have
# quantity takeoffs.
each_with_takeoffs = _each(
    [
        (e, p)
        for e, p in CASES
        if e.version != "3.1" and p[0] not in "59" and not is_time_contract(p)
    ]
)
# Runs a test once per version in which a client works on a bill of quantities: on a
# tender, and on a calculation, which can contain items for master agreements.
each_bill = _each([(e, p) for e, p in CASES if p in {"52", "83"}])

XML_SPACE = " \t\r\n"

# How long a value may be and which form it has.
LIMITS = (
    XsdMaxLengthFacet,
    XsdTotalDigitsFacet,
    XsdFractionDigitsFacet,
    XsdPatternFacets,
)


def _download(path: str, sha256: str) -> bytes:
    attempts = 3
    for attempt in range(1, attempts + 1):
        try:
            with urllib.request.urlopen(UPLOADS + path, timeout=60) as response:
                data = response.read()
            break
        except OSError:  # no connection, or it was too slow
            if attempt == attempts:
                raise
    if hashlib.sha256(data).hexdigest() != sha256:
        msg = f"{UPLOADS + path} has changed: unexpected checksum"
        raise ValueError(msg)
    return data


def download_schemas(folder: Path) -> None:
    """Downloads the schemas of all editions that are not in `folder` yet."""
    for edition in EDITIONS:
        own = folder / edition.date
        own.mkdir(parents=True, exist_ok=True)
        for path, sha256 in edition.archives.items():
            done = own / f"{sha256}.done"
            if done.exists():
                continue
            with zipfile.ZipFile(io.BytesIO(_download(path, sha256))) as archive:
                for name in archive.namelist():
                    if name.endswith(".xsd"):
                        # The trade schema of 3.1 lacks the type of this factor.
                        factor = b'name="Multiplicator"'
                        fixed = factor + b' type="tgDecimal_6_4"/>'
                        xsd = archive.read(name).replace(factor + b"/>", fixed)
                        # In 3.2 the invoice, which contains the phase, is optional.
                        invoice = b'name="Invoice" type="tgInvoice"'
                        xsd = xsd.replace(invoice + b' minOccurs="0"', invoice)
                        (own / Path(name).name).write_bytes(xsd)
            done.touch()


def _schema_path(edition: Edition, phase: str, folder: Path) -> Path:
    folder /= edition.date
    # Version 3.1 has one schema for the trade phases, and one for all others but 84.
    name = "Order" if edition.version == "3.1" and is_trade(phase) else phase
    own = [*folder.glob(f"GAEB_DA_XML_{name}[_. ]*xsd")]
    return (own or [*folder.glob("GAEB_DA_XML[ .]*xsd")])[0]


class Schema(NamedTuple):
    """The XSD of a version and phase, which decides what is valid."""

    root: Any  # an `XsdElement`, whose annotations do not know lxml
    relaxed: Any  # the same, but nothing is required
    # libxml2 cannot load the schemas of the phases 50 and 51, because they redefine
    # types that were not defined, but only included, in the schema they redefine.
    validator: etree.XMLSchema | None

    def problem(self, xml: bytes) -> str | None:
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
        if document.findtext("{*}Award/{*}DP") == "84" and any(
            len(it) == 0 for it in document.iter("{*}Description")
        ):
            # In 3.1, the only other option of a choice has `maxOccurs="0"`. Therefore
            # libxml2 and xmlschema wrongly take the whole choice for optional.
            return "description without its required text"
        if self.validator is None:
            error = next(self.root.iter_errors(document), None)
            return None if error is None else f"{error.path}: {error.reason}"
        if self.validator.validate(document):
            return None
        why = str(self.validator.error_log[0])
        # In an ID, libxml2 accepts only the letters of the 4th edition of XML 1.0.
        return None if "xs:ID" in why and not why.isascii() else why

    def without_place(self, xml: bytes) -> list[str]:
        """What the schema does not allow in the XML, however incomplete that is.

        Texts and numbers that are too long or have another form do not count.
        """
        errors = self.relaxed.iter_errors(etree.fromstring(xml))
        return [
            f"{error.path}: {error.reason}"
            for error in errors
            if not isinstance(error.validator, LIMITS)
        ]


def _root(path: Path) -> Any:
    # `skip`, because xmlschema rejects most of the official schemas.
    return xmlschema.XMLSchema10(path, validation="skip").elements["GAEB"]


def _relaxed_root(path: Path) -> Any:
    root = _root(path)
    schemas = root.maps.namespaces[root.target_namespace]
    groups = {it for own in schemas for it in own.iter_components(XsdGroup)}
    # The first element of a sequence says which option of a choice it is.
    options = {it for group in groups if group.model == "choice" for it in group}
    first = {it[0] for it in options & groups if it.model == "sequence"}
    for group in groups:
        group.min_occurs = 0
        for part in {*group} - first:
            part.min_occurs = 0
            for attribute in getattr(part, "attributes", {}).values():
                attribute.use = "optional"
    return root


class Schemas:
    """Loads each schema when it is first needed."""

    def __init__(self, folder: Path) -> None:
        self._folder = folder
        self._loaded: dict[Path, Schema] = {}

    def load(self, edition: Edition, phase: str) -> Schema:
        """The schema of a version and phase."""
        path = _schema_path(edition, phase, self._folder)
        if path not in self._loaded:
            is_chained = phase[:2] in {"50", "51"}
            validator = None if is_chained else etree.XMLSchema(etree.parse(path))
            self._loaded[path] = Schema(_root(path), _relaxed_root(path), validator)
        return self._loaded[path]
