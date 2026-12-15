# Verification

`just test-python` checks byte retention with Hypothesis through the installed bindings.
`just verify` needs the .NET 10 SDK. It downloads [pinned inputs](sources.tsv),
generates documents from the XSD with Hypothesis and compares validation with
System.Xml. Until the library has an XSD validator, full verification fails at K3.
Use `just verify --without-k3` for the remaining checks or add `--match _83_3.3 --examples 5` for a subset.

The suite removes stated item totals before comparing recalculated amounts with
the originals. This only covers positions with a quantity and a unit price.
`target/gaeb-data/coverage.tsv` separates reachable types from isolated probes.
Run `uv run python verification/scaling.py target/gaeb-data` for K14.
