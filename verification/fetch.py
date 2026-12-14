"""Reproduce the external test corpus without redistributing DIN or BVBS files."""

import hashlib
import shutil
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from zipfile import ZipFile


def fetch(root: Path, record: str) -> None:
    name, digest, url = record.split("\t")
    archive = root / "downloads" / name
    if not archive.exists():
        with urllib.request.urlopen(url, timeout=90) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"Unexpected download for {url}")
        archive.write_bytes(data)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != digest:
        raise ValueError(f"Unexpected local file {archive}")
    if archive.suffix == ".zip":
        folder = root / "files" / archive.stem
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
    with ThreadPoolExecutor(max_workers=4) as pool:
        list(pool.map(lambda row: fetch(root, row), records))
    shutil.copyfile(
        Path(__file__).with_name("catalog.xml"), root / "downloads/catalog.xml"
    )
    # The 2007 X84 ZIP references both siblings from the full 2007 package.
    for dependency in ["xml.xsd", "xmldsig-core-schema.xsd"]:
        shutil.copyfile(root / "files/39" / dependency, root / "files/40" / dependency)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
