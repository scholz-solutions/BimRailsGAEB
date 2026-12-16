"""The rule catalog covers every normative passage of the Fachdokumentation.

- Every passage in passages.tsv names the requirements it states, or why it
  states none, and every requirement has a passage.
- Every difference in disagreements.tsv has a resolution.
- The reviewed column holds only yes or no, and every requirement names its
  pages.
"""

from catalog import Status, outside, passage_problems, status, table

REVIEW = {"yes", "no"}


def test_passages_are_mapped() -> None:
    """Every passage is mapped to existing requirements or carries a reason,
    and every requirement is stated by at least one passage unless its basis
    lies outside the Fachdokumentation."""
    ids = {row["id"] for row in table("requirements.tsv")}
    elsewhere = outside(table("disagreements.tsv"))
    problems = passage_problems(table("passages.tsv"), ids, elsewhere)
    assert not problems, "\n".join(problems)


def test_disagreements_are_resolved() -> None:
    """Every difference found by the second extraction has a resolution."""
    ids = {row["id"] for row in table("requirements.tsv")}
    rows = table("disagreements.tsv")
    unknown = [row["id"] for row in rows if row["id"] not in ids]
    open_ = [
        f"{row['id']} {row['field']}" for row in rows if not row["resolution"].strip()
    ]
    assert not unknown, f"unknown requirements {unknown}"
    assert not open_, f"open disagreements {open_}"


def test_review_column() -> None:
    """`reviewed` is yes or no; a human sets yes after reading the page."""
    rows = table("requirements.tsv")
    wrong = [row["id"] for row in rows if row["reviewed"] not in REVIEW]
    assert not wrong, f"reviewed must be yes or no: {wrong}"
    assert all(row["page"].strip() for row in rows), "every requirement needs a page"


def test_status() -> None:
    """No passage is unmapped and no difference is open."""
    current: Status = status()
    assert current.passages_unmapped == 0
    assert current.disagreements_open == 0
