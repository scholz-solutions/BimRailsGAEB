"""Pytest options, Hypothesis profile and requirement status summary for the verification suite."""

from pathlib import Path

import pytest
from catalog import status
from hypothesis import settings


def pytest_addoption(parser: pytest.Parser) -> None:
    parser.addoption("--gaeb-data", type=Path, default=Path("target/gaeb-data"))
    parser.addoption("--examples", type=int, default=5)
    parser.addoption(
        "--randomize",
        action="store_true",
        help="draw new examples on every run instead of a fixed selection",
    )
    parser.addoption(
        "--oracle-timeout",
        type=float,
        default=120.0,
        help="seconds to wait for each answer of the reference validator",
    )
    parser.addoption(
        "--scaling",
        action="store_true",
        help="time operations on official bills and 100-fold copies",
    )
    parser.addoption("--scaling-samples", type=int, default=7)
    parser.addoption(
        "--practice",
        type=Path,
        default=None,
        help="folder of files from AVA programs for test_practice.py (level 3)",
    )


@pytest.fixture(scope="session")
def root(pytestconfig: pytest.Config) -> Path:
    """The folder of the pinned XSDs and publisher files."""
    path: Path = pytestconfig.getoption("gaeb_data")
    return path.resolve()


def pytest_configure(config: pytest.Config) -> None:
    # Without a parent the profile inherits the active one, which Hypothesis
    # switches to its derandomized "ci" profile when CI is set.
    settings.register_profile(
        "gaeb",
        parent=settings.get_profile("default"),
        max_examples=config.getoption("examples"),
        derandomize=not config.getoption("randomize"),
        database=None,
        deadline=None,
        print_blob=True,
    )
    settings.load_profile("gaeb")


def pytest_terminal_summary(terminalreporter: pytest.TerminalReporter) -> None:
    # Only a person marks a requirement reviewed, so the count is reported, not enforced.
    terminalreporter.write_line(str(status()))
