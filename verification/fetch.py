"""Reproduce the external test corpus from pinned publisher files."""

import hashlib
import http.client
import shutil
import sys
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from zipfile import ZipFile


def download(url: str) -> bytes:
    request = urllib.request.Request(
        url, headers={"User-Agent": "BimRailsGAEB-conformance/0.1"}
    )
    for delay in (0, 3, 10, 30):
        time.sleep(delay)
        try:
            with urllib.request.urlopen(request, timeout=90) as response:
                data: bytes = response.read()
                return data
        except (OSError, http.client.HTTPException) as exc:
            print(f"Download failed for {url}: {exc}", flush=True)
            if delay == 30:
                raise
    raise RuntimeError(url)


def fetch(root: Path, record: str) -> None:
    name, digest, url = record.split("\t")
    archive = root / "downloads" / name
    data = archive.read_bytes() if archive.exists() else download(url)
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"Unexpected data for {url}")
    if not archive.exists():
        archive.write_bytes(data)
    folder = root / "files" / archive.stem
    if archive.suffix == ".zip":
        extract(archive, folder)
    else:
        # Publications such as AVA printouts are used as they are.
        folder.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(archive, folder / archive.name)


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


def main(root: Path) -> None:
    (root / "downloads").mkdir(exist_ok=True, parents=True)
    records = Path(__file__).with_name("sources.tsv").read_text().splitlines()
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda row: fetch(root, row), records))
    # The 2007 X84 ZIP references both siblings from the full 2007 package.
    for dependency in ["xml.xsd", "xmldsig-core-schema.xsd"]:
        shutil.copyfile(root / "files/39" / dependency, root / "files/40" / dependency)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
