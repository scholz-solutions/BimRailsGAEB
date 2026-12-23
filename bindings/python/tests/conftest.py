"""Options and fixtures of all tests."""

import pytest
from gaeb_schemas import Schemas
from hypothesis import HealthCheck, settings


def pytest_addoption(parser: pytest.Parser) -> None:
    parser.addoption(
        "--examples",
        type=int,
        default=100,
        help="generated documents per test, version and phase (default: 100)",
    )


def pytest_configure(config: pytest.Config) -> None:
    # Extends the active profile: with `CI` set, Hypothesis draws the same
    # documents in every run.
    settings.register_profile(
        "gaeb",
        max_examples=config.getoption("examples"),
        deadline=None,
        suppress_health_check=[HealthCheck.too_slow, HealthCheck.data_too_large],
    )
    settings.load_profile("gaeb")


@pytest.fixture(scope="session")
def schemas(pytestconfig: pytest.Config) -> Schemas:
    return Schemas(pytestconfig.cache.mkdir("gaeb-schemas"))
