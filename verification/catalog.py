"""The rule catalog loop: requirements, the passages that state them, and the
open disagreements of the independent second extraction (DECISIONS.md, "Rule
catalog")."""

import csv
import re
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).parent
DIGEST = re.compile(r"^[0-9a-f]{12}$")
REASONS = ("descriptive", "permission", "process", "xsd", "duplicate", "fragment")


def table(name: str) -> list[dict[str, str]]:
    """Data rows of a tab-separated table in verification/; `#` lines are comments."""
    with (HERE / name).open(encoding="utf-8", newline="") as source:
        lines = (line for line in source if line.strip() and not line.startswith("#"))
        return list(csv.DictReader(lines, delimiter="\t"))


def targets(reference: str) -> list[str]:
    """Requirement ids a passage states; empty for `none: <reason>`."""
    return [] if reference.startswith("none: ") else reference.split()


def outside(disagreements: list[dict[str, str]]) -> set[str]:
    """Requirements whose basis lies outside the Fachdokumentation (an XSD
    annotation, REB-VB), as settled in disagreements.tsv."""
    return {
        row["id"]
        for row in disagreements
        if row["field"] == "basis" and row["resolution"].startswith("basis: ")
    }


def passage_problems(
    passages: list[dict[str, str]], ids: set[str], elsewhere: set[str]
) -> list[str]:
    """Why passages.tsv fails the completeness check."""
    problems = []
    seen = set()
    for row in passages:
        where = (
            f"{row['version']} §{row['section']} {row['item']} p.{row['page']}".strip()
        )
        if not DIGEST.match(row["digest"]):
            problems.append(f"digest {where}: {row['digest']!r}")
        if (
            key := (
                row["version"],
                row["page"],
                row["section"],
                row["item"],
                row["digest"],
            )
        ) in seen:
            problems.append(f"repeated {where}")
        seen.add(key)
        reference = row["reference"]
        if reference.startswith("none: "):
            if not reference.removeprefix("none: ").startswith(REASONS):
                problems.append(f"reason {where}: {reference}")
        elif not (found := targets(reference)) or any(t not in ids for t in found):
            problems.append(f"unmapped {where}: {reference!r}")
    covered = {t for row in passages for t in targets(row["reference"])}
    if uncovered := sorted(ids - covered - elsewhere):
        problems.append(f"requirements without a passage: {uncovered}")
    return problems


@dataclass(frozen=True)
class Status:
    passages_unmapped: int
    disagreements_open: int
    reviewed: int
    requirements: int

    def __str__(self) -> str:
        return (
            f"rule catalog: passages unmapped: {self.passages_unmapped}, "
            f"disagreements open: {self.disagreements_open}, "
            f"requirements reviewed: {self.reviewed}/{self.requirements}"
        )


def status() -> Status:
    requirements = table("requirements.tsv")
    ids = {row["id"] for row in requirements}
    unmapped = [
        row
        for row in table("passages.tsv")
        if not row["reference"].startswith("none: ")
        and not (targets(row["reference"]) and set(targets(row["reference"])) <= ids)
    ]
    return Status(
        passages_unmapped=len(unmapped),
        disagreements_open=sum(
            not row["resolution"] for row in table("disagreements.tsv")
        ),
        reviewed=sum(row["reviewed"] == "yes" for row in requirements),
        requirements=len(requirements),
    )
