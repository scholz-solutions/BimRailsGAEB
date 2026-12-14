import tomllib
from pathlib import Path

import bimrails_gaeb

WORKSPACE_MANIFEST = Path(__file__).parents[3] / "Cargo.toml"


def test_version_matches_rust_crate():
    with WORKSPACE_MANIFEST.open("rb") as manifest:
        expected = tomllib.load(manifest)["workspace"]["package"]["version"]

    assert bimrails_gaeb.version() == expected
