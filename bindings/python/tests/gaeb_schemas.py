"""The official GAEB DA XML schemas of the phases 80 to 87.

They are copyrighted and not part of the repository, so they are downloaded
from gaeb.de once and checked against a pinned checksum.
"""

import hashlib
import io
import urllib.request
import zipfile
from pathlib import Path
from typing import NamedTuple

UPLOADS = "https://www.gaeb.de/wp-content/uploads/"


class Edition(NamedTuple):
    """An edition of the standard: version, date, phases and archives."""

    version: str
    date: str
    phases: str
    archives: dict[str, str]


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
        "80 81 82 83 84 85 86 87",
        {
            "2019/04/Leistungsverzeichnis.zip": "b655e955db75df43c82f49bea0a4246c19f25bcb2ad01186a6a14ffdae03fe76"
        },
    ),
    Edition(
        "3.3",
        "2021-05",
        "80 81 82 83 84 85 86 87",
        {
            "2021/06/2021-05_Leistungsverzeichnis.zip": "d4f19a79c46119ba6a7bbca1067bc2a26ccadb60d1b5fd8a82725f45b491e203"
        },
    ),
    Edition(
        "3.4",
        "2026-09",
        "80 81 82 83 84 85 86 87",
        {
            "2026/12/2026-09_Leistungsverzeichnis.zip": "68fab5432252165b2f94e7fa6ea9ba5478f58c6aafe2f41d465e7322853f0987"
        },
    ),
]


def _download(path: str, sha256: str) -> bytes:
    with urllib.request.urlopen(UPLOADS + path, timeout=60) as response:
        data = response.read()
    if hashlib.sha256(data).hexdigest() != sha256:
        msg = f"{UPLOADS + path} has changed: unexpected checksum"
        raise ValueError(msg)
    return data


def schema_path(edition: Edition, phase: str, cache: Path) -> Path:
    """The schema of a phase, downloaded to `cache` if it is not there."""
    folder = cache / edition.date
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
