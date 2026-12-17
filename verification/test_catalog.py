"""The rule catalog covers every normative passage of the Fachdokumentation.

- Every passage in passages.tsv names the requirements it states, or why it
  states none, and every requirement has a passage.
- The reviewed column holds only yes or no, and every requirement names its
  pages.
"""

import bimrails_gaeb as gaeb
from catalog import Status, outside, passage_problems, severities, status, table

REVIEW = {"yes", "no"}


def test_passages_are_mapped() -> None:
    """Every passage is mapped to existing requirements or carries a reason,
    and every requirement is stated by at least one passage unless its basis
    lies outside the Fachdokumentation."""
    ids = {row["id"] for row in table("requirements.tsv")}
    elsewhere = outside(table("requirements.tsv"))
    problems = passage_problems(table("passages.tsv"), ids, elsewhere)
    assert not problems, "\n".join(problems)


def test_review_column() -> None:
    """`reviewed` is yes or no; a human sets yes after reading the page."""
    rows = table("requirements.tsv")
    wrong = [row["id"] for row in rows if row["reviewed"] not in REVIEW]
    assert not wrong, f"reviewed must be yes or no: {wrong}"
    assert all(row["page"].strip() for row in rows), "every requirement needs a page"


def test_status() -> None:
    """No passage is unmapped."""
    current: Status = status()
    assert current.passages_unmapped == 0


def test_severity() -> None:
    """The severity of a rule follows from the wording of its source."""
    expected = severities()
    wrong = [
        (rule.code, rule.severity)
        for rule in gaeb.business_rules()
        if rule.severity != expected.get(rule.code, "error")
    ]
    assert not wrong, wrong
