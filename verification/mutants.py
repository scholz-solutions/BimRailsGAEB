"""Run the property suite against cargo-mutants mutants of the Rust core.

cargo-mutants generates and lists the mutants; it would judge them with
`cargo test`, but the evidence is the Python property suite. So each mutant
is applied to the source, the extension is rebuilt with maturin and pytest
runs on it. A mutant is caught when pytest fails, missed when it passes,
unviable when it does not build. Outcomes are appended to `outcomes.tsv`
in the output directory as they come, so an interrupted run can resume.

    uv run python verification/mutants.py --shard 3/40 -- --examples 5
    uv run python verification/mutants.py --in-diff changes.diff
    uv run python verification/mutants.py --file 'src/decimal.rs' -- --examples 5

Arguments after `--` go to pytest. Every mutant faces the whole property
suite: a selection (`-k`, `-m`, `--deselect`, `--ignore` or test paths)
would count mutants as missed that an excluded property detects, so it
needs `--subset`, and its result is then no detection rate. The source tree
is restored after each mutant, also on error or interrupt; run it on a
clean checkout.
"""

import argparse
import json
import os
import signal
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent
PACKAGE = "bimrails-gaeb"


class Mutant(NamedTuple):
    name: str
    file: Path
    start: tuple[int, int]
    end: tuple[int, int]
    replacement: str


def listed(options: argparse.Namespace) -> list[Mutant]:
    command = ["cargo", "mutants", "--list", "--json", "--package", PACKAGE]
    if options.shard:
        command += ["--shard", options.shard]
    if options.in_diff:
        command += ["--in-diff", str(options.in_diff)]
    for glob in options.file:
        command += ["--file", glob]
    for pattern in options.re:
        command += ["--re", pattern]
    out = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True)
    return [
        Mutant(
            m["name"],
            ROOT / m["file"],
            (m["span"]["start"]["line"], m["span"]["start"]["column"]),
            (m["span"]["end"]["line"], m["span"]["end"]["column"]),
            m["replacement"],
        )
        for m in json.loads(out.stdout)
    ]


def offset(text: str, line: int, column: int) -> int:
    """Character offset of a one-based line and column."""
    lines = text.split("\n")
    return sum(len(s) + 1 for s in lines[: line - 1]) + column - 1


def mutated(source: str, mutant: Mutant) -> str:
    start = offset(source, *mutant.start)
    end = offset(source, *mutant.end)
    return source[:start] + mutant.replacement + source[end:]


def run(command: list[str], timeout: float, log: Path) -> int | None:
    """Exit code, or None after the timeout. Kills the whole process group."""
    with log.open("a", encoding="utf-8") as out:
        print("$", " ".join(command), file=out, flush=True)
        process = subprocess.Popen(
            command,
            cwd=ROOT,
            stdout=out,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        try:
            return process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            return None
        finally:
            # Also on interrupt: pytest's reference validator must not outlive it.
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGKILL)
                process.wait()


def build(options: argparse.Namespace, log: Path) -> int | None:
    command = [
        *("maturin", "develop", "--uv", "--release"),
        *("-m", "bindings/python/Cargo.toml"),
    ]
    return run(command, options.build_timeout, log)


def test(options: argparse.Namespace, log: Path) -> int | None:
    command = [
        *(sys.executable, "-m", "pytest", "verification"),
        *("-x", "-q", "-p", "no:cacheprovider", "--tb=line"),
        *options.pytest,
    ]
    return run(command, options.timeout, log)


def outcome(options: argparse.Namespace, log: Path) -> str:
    if build(options, log) != 0:
        return "unviable"
    code = test(options, log)
    if code is None:
        return "timeout"
    return "missed" if code == 0 else "caught"


def judge(options: argparse.Namespace, mutant: Mutant, log: Path) -> str:
    original = mutant.file.read_text(encoding="utf-8")
    try:
        mutant.file.write_text(mutated(original, mutant), encoding="utf-8")
        return outcome(options, log)
    finally:
        mutant.file.write_text(original, encoding="utf-8")


NARROWING = ("-k", "-m", "--deselect", "--ignore", "--ignore-glob")


def narrows(pytest: list[str]) -> bool:
    """Whether pytest arguments select only part of the property suite."""
    return any(
        arg.startswith(NARROWING) or "::" in arg or arg.startswith("verification")
        for arg in pytest
    )


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--shard", help="k/n, as in cargo mutants")
    parser.add_argument("--in-diff", type=Path, help="only mutants in this diff")
    parser.add_argument("--file", action="append", default=[], help="file glob")
    parser.add_argument("--re", action="append", default=[], help="name regex")
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "mutants")
    parser.add_argument("--timeout", type=float, default=1800, help="pytest seconds")
    parser.add_argument("--build-timeout", type=float, default=1200)
    parser.add_argument("--skip-baseline", action="store_true")
    parser.add_argument(
        "--subset",
        action="store_true",
        help="allow pytest arguments that run only part of the property suite",
    )
    parser.add_argument("pytest", nargs="*", help="pytest arguments after --")
    options = parser.parse_args()
    if narrows(options.pytest) and not options.subset:
        parser.error("pytest arguments select part of the suite; pass --subset")
    return options


def pristine() -> bool:
    """Whether the crate matches the commit; SIGKILL can leave a mutant behind."""
    command = ["git", "diff", "--quiet", "HEAD", "--", f"crates/{PACKAGE}"]
    return subprocess.run(command, cwd=ROOT, check=False).returncode == 0


def main() -> int:
    options = arguments()
    if not pristine():
        print(
            f"crates/{PACKAGE} has uncommitted changes; restore it first",
            file=sys.stderr,
        )
        return 2
    # Turn SIGTERM into SystemExit, so `judge` restores the mutated file.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(128 + signal.SIGTERM))
    options.out.mkdir(parents=True, exist_ok=True)
    table = options.out / "outcomes.tsv"
    done = {}
    if table.exists():
        rows = (line.split("\t") for line in table.read_text().splitlines())
        done = {name: result for name, result, _ in rows}
    mutants = [m for m in listed(options) if m.name not in done]
    log = options.out / "log.txt"
    print(f"{len(mutants)} mutants to test, {len(done)} already done", flush=True)
    baseline = mutants and not options.skip_baseline
    if baseline and (build(options, log) != 0 or test(options, log) != 0):
        print(f"the unmutated tree fails; see {log}", file=sys.stderr)
        return 2
    for i, mutant in enumerate(mutants, 1):
        start = time.monotonic()
        result = judge(options, mutant, log)
        seconds = time.monotonic() - start
        with table.open("a", encoding="utf-8") as out:
            print(mutant.name, result, f"{seconds:.0f}", sep="\t", file=out)
        done[mutant.name] = result
        print(f"[{i}/{len(mutants)}] {result:8} {mutant.name}", flush=True)
    # Leave the installed extension unmutated.
    if mutants:
        build(options, log)
    missed = sorted(name for name, result in done.items() if result == "missed")
    (options.out / "missed.txt").write_text("".join(f"{n}\n" for n in missed))
    counts = Counter(done.values())
    viable = counts["caught"] + counts["missed"] + counts["timeout"]
    rate = (counts["caught"] + counts["timeout"]) / viable if viable else 1.0
    print(", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    scope = "a subset of the property suite" if options.subset else "the property suite"
    print(f"{scope} detected {rate:.1%} of {viable} viable mutants")
    return 0


if __name__ == "__main__":
    sys.exit(main())
