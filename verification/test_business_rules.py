"""Every registered business rule detects a targeted violation.

For each rule code, a document of the rule's scope (an official publisher
file or a document generated from the phase's XSD) is mutated as the rule
text describes (see rule_violations.py). The mutant must report the rule within
the mutated object; the unmutated twin must not report it there; other new
findings are limited to rules the same change necessarily breaks.
"""

import csv
import re
from collections import Counter
from collections.abc import Iterator, Sequence
from contextlib import suppress
from dataclasses import dataclass
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
import pytest
import rule_violations as violations
from check import Reference, located, render
from foreign import Original
from generate import plans
from hypothesis import HealthCheck, given, reject, settings
from hypothesis import strategies as st
from hypothesis.errors import Unsatisfiable
from lxml import etree as ET
from paths import within
from profiles import Entry, entries
from test_profiles import oracle, published, root  # noqa: F401

HERE = Path(__file__).parent
CATALOG = HERE.parent / "crates" / "bimrails-gaeb" / "rules"
PARSER = ET.XMLParser(remove_blank_text=True, no_network=True, resolve_entities=False)


def registered() -> dict[str, list[gaeb.BusinessRule]]:
    rules: dict[str, list[gaeb.BusinessRule]] = {}
    for rule in gaeb.business_rules():
        rules.setdefault(rule.code, []).append(rule)
    return rules


@dataclass(frozen=True)
class Inventory:
    """One requirement of a Fachdokumentation and how it is checked."""

    id: str
    reference: str
    versions: str
    requirement: str
    disposition: str
    detail: str
    basis: str
    page: str
    reviewed: str


def inventory() -> list[Inventory]:
    with (HERE / "requirements.tsv").open(encoding="utf-8", newline="") as source:
        rows = csv.reader(source, delimiter="\t")
        next(rows)
        return [Inventory(*row) for row in rows if row and not row[0].startswith("#")]


# Rules the library can only observe in a pair of documents.
PAIRED = {row.detail.split(":")[0] for row in inventory() if row.disposition == "pair"}
# Rules no schema-valid document of their scope can violate.
UNREACHABLE = {
    "item.free-split": "every XSD of the scope puts QtyTBD and Qty/QtySplit in alternative branches of one choice (3.1 X84: QtyTBD maxOccurs 0)",
}
# Rules without a usable base: no official sample of their scope carries the
# object, and XSD-generated documents are already inconsistent there.
# They remain unproven.
UNPROVEN: dict[str, str] = {}
# Rules whose base another property builds, because no official sample of
# their scope carries the object and XSD-generated documents are inconsistent
# there: invoices billed from oracle-valid contracts, and the certified X86
# with the takeoff rows of its x31 and the printed sums.
ELSEWHERE = {
    **dict.fromkeys(
        (
            "invoice.amount",
            "invoice.approval",
            "invoice.discount",
            "invoice.image",
            "invoice.total",
        ),
        "proven by test_invoices.py on invoices billed from oracle-valid contracts",
    ),
    "measurement.total": "proven by test_bvbs.py::test_takeoff_total_rule",
}
# Rules on the BVBS:Explanation extension (3.4 §7.6), which the official XSD
# does not admit: their documents are never schema-valid.
EXTENSION = {"measurement.explanation", "measurement.length", "measurement.comment"}
# Diagnostics carry 16-bit line numbers; later lines have no exact location.
LINES = 65534


def scope(code: str) -> set[tuple[str, str]]:
    return {
        (version, phase)
        for rule in registered()[code]
        for version in rule.versions
        for phase in rule.phases
    }


@dataclass
class Base:
    """A schema-valid document of the rule's scope, normalized to one element per line."""

    row: Entry
    raw: bytes
    label: str


def normalized(raw: bytes) -> bytes:
    tree = ET.fromstring(raw, PARSER)
    return ET.tostring(tree, pretty_print=True, xml_declaration=True, encoding="utf-8")


@cache
def generated(row: Entry) -> list[bytes]:
    model = violations.model(row.xsd)
    entry = model.elements["GAEB"]
    return [
        normalized(ET.tostring(render(row, entry, sample, violations.first)))
        for sample in plans(entry)
    ]


def pool(files: Path, code: str, case: violations.Case) -> Iterator[Base]:
    wanted = scope(code)
    for original in published(files):
        if (original.version, original.phase) in wanted:
            raw = normalized(original.path.read_bytes())
            if raw.count(b"\n") < LINES:
                yield Base(as_entry(files, original), raw, str(original.path.name))
    for row in entries(files):
        if (row.version, row.phase) in wanted:
            for n, raw in enumerate(generated(row)):
                yield Base(row, raw, f"{row.xsd.name} X{row.phase} sample {n}")


def as_entry(files: Path, original: Original) -> Entry:
    return next(
        r for r in entries(files) if r.xsd == original.xsd and r.phase == original.phase
    )


def found(findings: Sequence[gaeb.Diagnostic], code: str, node: ET._Element) -> bool:
    return any(d.code == code and within(d.path, node) for d in findings)


VALID: dict[tuple[str, str], bool] = {}


def valid_base(reference: Reference, base: Base) -> bool:
    key = (str(base.row.xsd), base.label)
    if key not in VALID:
        VALID[key] = reference.validate(base.row.xsd, base.raw) is not None
    return VALID[key]


CODES = sorted(set(registered()) - PAIRED)


def mutant(
    case: violations.Case, base: Base, index: int, draw: st.DataObject
) -> tuple[str, bytes] | str:
    """The mutated document and the anchor path, or why the site was skipped."""
    twin = ET.fromstring(base.raw)
    anchor = case.mutate(
        violations.Context(base.row, draw.draw), case.sites(twin)[index]
    )
    if anchor is None:
        return "not applicable"
    path = twin.getroottree().getpath(anchor)
    # Elements the mutation inserted have no source line and no location in
    # the twin; otherwise the anchor's lines are its twin location.
    before = gaeb.Document(base.raw).check_rules()
    if anchor.sourceline is not None and found(before, case.code, anchor):
        return "twin already reports"
    return path, normalized(ET.tostring(twin))


def detect(
    reference: Reference, case: violations.Case, base: Base, path: str, raw: bytes
) -> str:
    """Assert the finding at the anchor and no unrelated new finding."""
    code = case.code
    anchor = ET.fromstring(raw).getroottree().xpath(path)[0]
    document = gaeb.Document(raw)
    findings = document.check_rules()
    located(findings)
    valid = reference.validate(base.row.xsd, raw) is not None
    # A part the XSD does not admit is warned and kept unread, so no business
    # rule sees it; only the BVBS extension is read from such a part.
    unfit = found(document.warnings, "xsd.unfit", anchor)
    if not valid and code not in EXTENSION and unfit:
        reference.record(f"rule {code}", "warned as unfit (schema-invalid)")
        return "warned as unfit in invalid mutant"
    assert found(findings, code, anchor), (
        code,
        base.label,
        path,
        [(d.code, d.path) for d in findings],
    )
    before = gaeb.Document(base.raw).check_rules()
    new = Counter(d.code for d in findings) - Counter(d.code for d in before)
    assert set(new) <= {code, *case.also}, (code, base.label, new)
    reference.record(
        f"rule {code}", "detected" if valid else "detected (schema-invalid)"
    )
    return "detected in valid mutant" if valid else "detected in invalid mutant"


@pytest.mark.parametrize("code", CODES)
def test_rule(oracle: Reference, root: Path, code: str) -> None:  # noqa: F811
    case = violations.CASES.get(code)
    if code in UNREACHABLE or code in UNPROVEN or code in ELSEWHERE:
        pytest.skip(UNREACHABLE.get(code) or UNPROVEN.get(code) or ELSEWHERE[code])
    assert case is not None, f"no violation derived for {code}"
    candidates = [
        (base, n)
        for base in pool(root / "files", code, case)
        for n in range(len(case.sites(ET.fromstring(base.raw))))
    ]
    assert candidates, f"no document of {sorted(scope(code))} has a site for {code}"
    outcomes: Counter[str] = Counter()

    # Most drawn sites do not admit the violation; count them as outcomes.
    @settings(suppress_health_check=[HealthCheck.filter_too_much])
    @given(st.data())
    def run(data: st.DataObject) -> None:
        base, index = data.draw(st.sampled_from(candidates))
        if code not in EXTENSION and not valid_base(oracle, base):
            outcomes["invalid base"] += 1
            reject()
        result = mutant(case, base, index, data)
        if isinstance(result, str):
            outcomes[result] += 1
            reject()
        outcomes[detect(oracle, case, base, *result)] += 1

    with suppress(Unsatisfiable):
        run()
    wanted = ["detected in valid mutant"]
    if code in EXTENSION:
        wanted.append("detected in invalid mutant")
    assert any(outcomes[w] for w in wanted), (code, dict(outcomes))


# Findings of the business rules in certified publisher files. Each is a real
# deviation from the Fachdokumentation, which stays the
# normative source.
LEADING_ZERO = "3.2 §4.2.1: numeric OZ parts without leading zeros"
EXCEPTIONS: dict[str, dict[str, int]] = {
    # 3.1 §5.4 BoQBkdn 1: LblBoQBkdn only for BoQLevel; the file labels the item level.
    "Musterdatei_3.1_2008-003.X86": {"boq.label": 1},
    # 3.1 §5.4 Totals 2: category totals without VAT in a bill with VAT.
    "Musterdatei_3.1_2008-004.X86": {"total.category-tax": 4},
    "Pruefdatei GAEB DA XML 3.1 - Bauausführung V 01 07 2010.x84": {
        "total.category-tax": 12,
        "text.bidder": 2,
    },
    # 3.1 §5.4 Description 1: bidder additions in DetailTxt without ComplTSB.
    "Musterdatei_3.1_2008-001.X84": {"text.bidder": 6},
    "2008-001.X84": {"text.bidder": 5},
    # LEADING_ZERO: the BVBS 3.2 files pad numeric OZ parts with zeros.
    "Pruefdatei GAEB DA XML 3.2 - Bauausfuehrung_83.x83": {"oz.leading-zero": 10},
    "BVBS_Pruefdatei GAEB DA XML 3.2 - Bauausfuehrung - V 11 12 2013.x84": {
        "oz.leading-zero": 10
    },
    "Pruefdatei GAEB DA XML 3.2 - Mengenermittlung - V 10 10 2014.x86": {
        "oz.leading-zero": 7
    },
    "GAEB Prüfdatei GAEB DA XML 3.2 - Texterstellung V 02 04 2020.x81": {
        "oz.leading-zero": 8
    },
    "GAEB Prüfdatei GAEB DA XML 3.2 - Texterstellung V 02 04 2020.x82": {
        "oz.leading-zero": 8
    },
}


def test_certified_files_meet_the_rules(oracle: Reference, root: Path) -> None:  # noqa: F811
    """Publisher files report only the documented deviations."""
    seen = set()
    for original in published(root / "files"):
        name = original.path.name
        findings = Counter(
            d.code for d in gaeb.Document(original.path.read_bytes()).check_rules()
        )
        assert dict(findings) == EXCEPTIONS.get(name, {}), name
        seen.add(name)
        oracle.record(
            "certified file rules", "as documented" if findings else "no findings"
        )
    assert set(EXCEPTIONS) <= seen, set(EXCEPTIONS) - seen


def sections(text: str) -> set[str]:
    """Section numbers cited after § or §§, lists and ranges included."""
    return {
        number.rstrip(".")
        for run in re.findall(r"§+([\d.,–\s-]+)", text)
        for number in re.findall(r"\d+(?:\.\d+)*", run)
    }


def row_problems(
    row: Inventory, rules: dict[str, list[gaeb.BusinessRule]]
) -> list[str]:
    """Why a rule row of requirements.tsv disagrees with the registered rules."""
    codes = [c.strip() for c in row.detail.split(":")[0].split(",")]
    if unknown := [c for c in codes if c not in rules]:
        return [f"unregistered {unknown}: {row.reference}"]
    found = [rule for c in codes for rule in rules[c]]
    problems = []
    versions = {v for rule in found for v in rule.versions}
    if not set(row.versions.split()) <= versions:
        problems.append(f"versions {row.reference} {codes}: {sorted(versions)}")
    cited = set().union(*(sections(rule.source) for rule in found))
    if not sections(row.reference) & cited:
        problems.append(f"reference {row.reference} {codes}: {sorted(cited)}")
    return problems


@cache
def emitted() -> frozenset[str]:
    """Codes written as string literals in the crate: pair checks report codes
    that are not registered rules."""
    source = HERE.parent / "crates" / "bimrails-gaeb" / "src"
    text = "\n".join(path.read_text(encoding="utf-8") for path in source.rglob("*.rs"))
    return frozenset(re.findall(r'"([a-z]+\.[a-z0-9-]+)"', text))


def test_inventory_matches_registered_rules() -> None:
    """requirements.tsv names every registered rule; every rule row is registered,
    within the row's versions and citing one of the row's sections."""
    rules = registered()
    named: set[str] = set()
    problems = []
    for row in inventory():
        if (
            row.disposition not in {"rule", "pair", "xsd", "semantics", "none"}
            or not row.detail.strip()
        ):
            problems.append(f"disposition {row}")
        if row.disposition in {"rule", "pair"}:
            codes = {c.strip() for c in row.detail.split(":")[0].split(",")}
            named.update(codes)
            if unknown := sorted(
                c for c in codes if c not in rules and c not in emitted()
            ):
                problems.append(
                    f"{row.id} names codes the library never reports {unknown}"
                )
        # Pair checks carry their own codes; only registered ones count here.
        if row.disposition == "rule":
            problems += row_problems(row, rules)
    if missing := set(rules) - named:
        problems.append(f"not inventoried {sorted(missing)}")
    if stray := (set(UNREACHABLE) | set(UNPROVEN) | set(ELSEWHERE)) - set(rules):
        problems.append(f"stray {sorted(stray)}")
    assert not problems, "\n".join(problems)


def catalog(name: str) -> list[dict[str, str]]:
    """Data rows of a table in the crate's rule catalog; `#` lines are comments."""
    with (CATALOG / name).open(encoding="utf-8", newline="") as source:
        lines = (line for line in source if line.strip() and not line.startswith("#"))
        return list(csv.DictReader(lines, delimiter="\t"))


def test_catalog_matches_registered_rules() -> None:
    """Every row of rules.tsv is registered exactly once with its metadata,
    and every registered rule has a row."""
    groups = {row["name"]: row["phases"].split() for row in catalog("phases.tsv")}
    versions = ["3.1", "3.2", "3.3", "3.4"]
    expected = Counter(
        (
            row["code"],
            row["source"],
            row["message"],
            tuple(versions if row["versions"] == "ALL" else row["versions"].split()),
            tuple(
                groups[row["phases"][1:]]
                if row["phases"].startswith("@")
                else row["phases"].split()
            ),
        )
        for row in catalog("rules.tsv")
    )
    actual = Counter(
        (
            rule.code,
            rule.source,
            rule.message,
            tuple(str(v) for v in rule.versions),
            tuple(rule.phases),
        )
        for rule in gaeb.business_rules()
    )
    assert expected == actual, (
        f"only in rules.tsv: {sorted(expected - actual)}\n"
        f"only registered: {sorted(actual - expected)}"
    )
