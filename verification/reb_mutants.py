"""Run one REB mutant per process against an existing independently validated corpus."""

import json
import os
import sys
import time
from pathlib import Path

from corpus import verify_corpus
from mutation_runner import SELECTOR, build, exercise

MUTATIONS = (
    ("checked", "n.digits() <= 4096", "n.digits() < 4096"),
    ("divide", "None", "Some(BigDecimal::zero())"),
    ("divide", "left / right", "left * right"),
    ("divide", "&quotient * right == *left", "true"),
    (
        "divide",
        "left.fractional_digit_count() + bits",
        "left.fractional_digit_count() - bits",
    ),
    ("integer_power", "n & 1 == 1", "n & 1 == 0"),
    (
        "integer_power",
        "checked(value * &factor)",
        "checked((value * &factor).with_prec(100))",
    ),
    ("integer_power", "factor.square()", "factor.clone()"),
    ("exact_root", "scale % i64::from(degree) != 0", "scale % i64::from(degree) == 0"),
    ("exact_root", "root.pow(degree) == digits", "true"),
    ("exact_root", "scale / i64::from(degree)", "scale"),
    (
        "exact_fraction",
        "numerator.as_bigint_and_scale().0.bit(0)",
        "!numerator.as_bigint_and_scale().0.bit(0)",
    ),
    ("exact_fraction", "integer_power(&value, numerator.to_u64()?)", "Some(value)"),
    (
        "guard_sqrt",
        "value.fractional_digit_count() + 224",
        "value.fractional_digit_count() + 222",
    ),
    ("guard_sqrt", "scale + scale.rem_euclid(2)", "scale"),
    ("guard_sqrt", "even / 2", "even / 3"),
    ("fractional_power", "Some(base.clone())", "Some(BigDecimal::one())"),
    (
        "fractional_power",
        "exact_root(base, 3).unwrap_or_else(|| base.cbrt())",
        "base.cbrt()",
    ),
    ("fractional_power", "coefficient << BITS", "coefficient << (BITS - 1)"),
    ("fractional_power", "bits.bit(bit)", "!bits.bit(bit)"),
    ("fractional_power", "value.with_prec(100)", "value.with_prec(99)"),
    ("power", "exp.is_one()", "false"),
    ("power", "magnitude > 1024", "magnitude >= 1024"),
    (
        "power",
        "base.is_zero() && !exp.is_positive()",
        "base.is_zero() && exp.is_positive()",
    ),
    ("power", "magnitude.is_integer()", "true"),
    ("power", "base.is_negative()", "false"),
    (
        "power",
        "value * fractional_power(base, &(magnitude - n))?",
        "fractional_power(base, &(magnitude - n))?",
    ),
    ("power", "exp.is_negative()", "false"),
    ("combine", "left + right", "left - right"),
    ("combine", "left - right", "left + right"),
    ("combine", "left * right", "left + right"),
    ("combine", "power(&left, right)?", "left * right"),
)

HARNESS = """//! Public REB checks against the independent, unchanged corpus.
#[path = "corpus/measurements.rs"]
mod measurements;

#[test]
fn public_api() -> Result<(), Box<dyn std::error::Error>> {
    measurements::check(std::path::Path::new(&std::env::var("REB_CORPUS")?))
}
"""


def instrument(core):
    (core / "tests/reb_mutants.rs").write_text(HARNESS, encoding="utf-8")
    path = core / "src/measurement/expression.rs"
    source = path.read_text(encoding="utf-8")
    edits = []
    for index, (function, old, new) in enumerate(MUTATIONS, 1):
        start = source.index(f"fn {function}(")
        end = source.index("\n}", start)
        assert source.count(old, start, end) == 1, (index, function, old)
        at = source.index(old, start, end)
        edits.append((at, len(old), f"mutant!({index}, {old}, {new})"))
    last = len(source)
    for at, length, replacement in sorted(edits, reverse=True):
        assert at + length <= last
        source = source[:at] + replacement + source[at + length :]
        last = at
    path.write_text(SELECTOR + source, encoding="utf-8")


PYTHON = """
import os
from pathlib import Path
import bimrails_gaeb._core as native
import measurements
assert Path(native.__file__).resolve().is_relative_to(Path(os.environ["REB_PACKAGE"]))
measurements.check(Path(os.environ["REB_CORPUS"]))
"""


def verify(repo, corpus, work, binary, package):
    os.environ.update(
        REB_CORPUS=str(corpus),
        REB_PACKAGE=str(package),
        PYTHONPATH=os.pathsep.join(map(str, [package, repo / "verification"])),
        PYTHONDONTWRITEBYTECODE="1",
    )
    rust = [str(binary), "--exact", "public_api", "--nocapture", "--test-threads=1"]
    python = [sys.executable, "-c", PYTHON]
    cases = [("baseline", "", ""), *MUTATIONS]
    results = []
    for index, (function, old, new) in enumerate(cases):
        record = {"id": index, "function": function, "before": old, "after": new}
        record["rust"] = exercise(work, rust, "rust", index)
        record["python"] = exercise(work, python, "python", index)
        print(index, record["rust"], record["python"], flush=True)
        results.append(record)
        (work / "results.json").write_text(
            json.dumps(results, indent=2), encoding="utf-8"
        )
    return results[1:]


def main():
    if len(sys.argv) != 4 or not __debug__:
        raise SystemExit("usage: reb_mutants.py REPOSITORY VALIDATED_CORPUS OUTPUT")
    repo, corpus, work = (Path(value).resolve() for value in sys.argv[1:])
    verify_corpus(corpus)
    matrix = corpus / "measurements/probe.tsv"
    count = len(matrix.read_text(encoding="utf-8").splitlines())
    work.mkdir(parents=True, exist_ok=True)
    os.environ.update(
        CARGO_BUILD_JOBS="1", CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_TEST_DEBUG="0"
    )
    start = time.monotonic()
    binary, package = build(repo, work, instrument, "reb_mutants")
    built = time.monotonic()
    records = verify(repo, corpus, work, binary, package)
    report = {
        "cases": count,
        "compiled": len(records),
        "unviable": len(MUTATIONS) - len(records),
        "build_seconds": round(built - start, 3),
        "test_seconds": round(time.monotonic() - built, 3),
    }
    for language in ("rust", "python"):
        remaining = [
            row["id"] for row in records if row[language]["status"] == "survived"
        ]
        report[language] = {
            "detected": len(records) - len(remaining),
            "survived": remaining,
            "unreached": [row["id"] for row in records if not row[language]["reached"]],
        }
    summary = json.dumps(report, indent=2)
    print(summary)
    (work / "summary.json").write_text(summary + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
