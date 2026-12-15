from pathlib import Path

from hypothesis import settings


def pytest_addoption(parser):
    parser.addoption("--gaeb-data", type=Path, default=Path("target/gaeb-data"))
    parser.addoption("--examples", type=int, default=5)


def pytest_configure(config):
    settings.register_profile(
        "gaeb",
        max_examples=config.getoption("examples"),
        deadline=None,
        print_blob=True,
    )
    settings.load_profile("gaeb")
