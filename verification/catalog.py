"""The rule catalog: requirements and the passages of the Fachdokumentation
that state them."""

import csv
import re
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).parent
DIGEST = re.compile(r"^[0-9a-f]{12}$")
REASONS = ("descriptive", "permission", "process", "xsd", "duplicate", "fragment")
SOURCES = ("REB-VB", "Lib XSD", "X89 element table", "Registry citation")


def table(name: str) -> list[dict[str, str]]:
    """Data rows of a tab-separated table in verification/; `#` lines are comments."""
    with (HERE / name).open(encoding="utf-8", newline="") as source:
        lines = (line for line in source if line.strip() and not line.startswith("#"))
        return list(csv.DictReader(lines, delimiter="\t"))


def targets(reference: str) -> list[str]:
    """Requirement ids a passage states; empty for `none: <reason>`."""
    return [] if reference.startswith("none: ") else reference.split()


def outside(requirements: list[dict[str, str]]) -> set[str]:
    """Requirements whose basis is a source no passage states: REB-VB, an
    annotation of the Lib XSD or the X89 element table; and the pair checks
    inventoried from the citations of the rule registry, whose passages are
    not mapped yet."""
    return {row["id"] for row in requirements if row["basis"].startswith(SOURCES)}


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


# Signal words of a recommendation. Every other trigger of passages.tsv
# (muss, darf, zulässig, a rule table row, ...) states a mandatory rule.
RECOMMENDED = ("soll", "sollte", "sollen", "sollten", "empfohlen", "empfiehlt")
STRUCTURAL = ("table", "cited", "rules-section", "zu-infinitive")


def signal_words() -> dict[str, set[str]]:
    """The signal words that state each requirement, by its id."""
    words: dict[str, set[str]] = {}
    for row in table("passages.tsv"):
        if row["trigger"] not in STRUCTURAL:
            for target in targets(row["reference"]):
                words.setdefault(target, set()).add(row["trigger"])
    return words


def severities() -> dict[str, str]:
    """The severity of each rule code, from the wording of its passages.

    A rule is a hint only if every passage that states it by a signal word
    uses a word of recommendation; a rule from a rule table or stated with a
    mandatory word is an error.
    """
    words = signal_words()
    result: dict[str, str] = {}
    for row in table("requirements.tsv"):
        if row["disposition"] not in ("rule", "pair"):
            continue
        stated = words.get(row["id"], set())
        hint = bool(stated) and stated <= set(RECOMMENDED)
        for code in re.findall(r"[a-z]+\.[a-z0-9.-]+", row["detail"]):
            if not hint:
                result[code] = "error"
            else:
                result.setdefault(code, "hint")
    return result


@dataclass(frozen=True)
class Status:
    passages_unmapped: int
    reviewed: int
    requirements: int

    def __str__(self) -> str:
        return (
            f"rule catalog: passages unmapped: {self.passages_unmapped}, "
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
        reviewed=sum(row["reviewed"] == "yes" for row in requirements),
        requirements=len(requirements),
    )
