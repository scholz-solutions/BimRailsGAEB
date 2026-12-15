"""Integrity of local inputs and independent references used for replay."""

from hashlib import file_digest, sha256
from pathlib import Path

from fetch import REFERENCE_PRINTS


def fingerprint(root: Path) -> str:
    digest = sha256()
    for entry in sorted(root.iterdir()):
        if entry.name in {"oracle", "downloads", "corpus.sha256"}:
            continue
        if entry.suffix == ".log" or entry.match("timing-*.tsv"):
            continue
        paths = sorted(entry.rglob("*")) if entry.is_dir() else [entry]
        for path in paths:
            if path.is_file():
                digest.update(path.relative_to(root).as_posix().encode() + b"\0")
                with path.open("rb") as stream:
                    digest.update(file_digest(stream, "sha256").digest())
    for name in sorted(REFERENCE_PRINTS):
        source = root / "downloads" / name
        digest.update(name.encode("ascii") + b"\0" + source.read_bytes())
    return digest.hexdigest()


def verify_corpus(root: Path) -> None:
    receipt = root / "corpus.sha256"
    if not receipt.is_file() or receipt.read_text(encoding="ascii") != fingerprint(
        root
    ):
        raise ValueError(
            "Missing or changed corpus. Regenerate with verification/check.py."
        )
