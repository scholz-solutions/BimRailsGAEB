"""Reproduce the external test corpus from pinned publisher files."""

import argparse
import hashlib
import http.client
import shutil
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from zipfile import ZipFile

REFERENCE_PRINTS = {"46.pdf", "51.pdf", "55.pdf", "56.pdf"}


def download(url: str) -> bytes:
    request = urllib.request.Request(
        url, headers={"User-Agent": "BimRailsGAEB-conformance/0.1"}
    )
    for delay in (0, 3, 10, 30):
        time.sleep(delay)
        try:
            with urllib.request.urlopen(request, timeout=90) as response:
                return response.read()
        except (OSError, http.client.HTTPException) as exc:
            print(f"Download failed for {url}: {exc}", flush=True)
            if delay == 30:
                raise
    raise RuntimeError(url)


def fetch(root: Path, record: str) -> None:
    name, digest, url = record.split("\t")
    archive = root / "downloads" / name
    if not archive.exists():
        data = download(url)
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"Unexpected download for {url}")
        archive.write_bytes(data)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != digest:
        raise ValueError(f"Unexpected local file {archive}")
    folder = root / "files" / archive.stem
    if archive.match("*.[Xx][0-9][0-9]*"):
        folder.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(archive, folder / archive.name)
    elif archive.suffix == ".zip":
        extract(archive, folder)


def extract(archive: Path, folder: Path) -> None:
    folder.mkdir(exist_ok=True, parents=True)
    with ZipFile(archive) as source:
        names = set()
        for item in source.infolist():
            leaf = Path(item.filename).name
            if item.is_dir() or leaf.startswith("._"):
                continue
            if leaf in names or leaf in {"", ".", ".."} or "\\" in leaf:
                raise ValueError(item.filename)
            names.add(leaf)
            (folder / leaf).write_bytes(source.read(item))


def main(root: Path, inputs_only: bool) -> None:
    (root / "downloads").mkdir(exist_ok=True, parents=True)
    records = Path(__file__).with_name("sources.tsv").read_text().splitlines()
    if inputs_only:
        records = [
            row
            for row in records
            if (name := row.split("\t", 1)[0]) in REFERENCE_PRINTS
            or not name.endswith(".pdf")
        ]
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda row: fetch(root, row), records))
    # The 2007 X84 ZIP references both siblings from the full 2007 package.
    for dependency in ["xml.xsd", "xmldsig-core-schema.xsd"]:
        shutil.copyfile(root / "files/39" / dependency, root / "files/40" / dependency)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    parser.add_argument(
        "--inputs-only",
        action="store_true",
        help="skip documents not used by the verification suite",
    )
    args = parser.parse_args()
    main(args.directory, args.inputs_only)
