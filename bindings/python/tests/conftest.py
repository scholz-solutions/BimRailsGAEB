"""Pytest option for a deeper run of the round trip."""

import pytest
from hypothesis import settings


def pytest_addoption(parser: pytest.Parser) -> None:
    parser.addoption(
        "--examples",
        type=int,
        default=150,
        help="generated documents per version and phase (default: 150)",
    )


def pytest_configure(config: pytest.Config) -> None:
    # Extends the active profile: with `CI` set, Hypothesis draws the same
    # documents in every run.
    settings.register_profile("round-trip", max_examples=config.getoption("examples"))
    settings.load_profile("round-trip")
