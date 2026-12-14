# Verification

Run from the repository root with Rust, uv and JDK 21.

```sh
uv sync --locked
uv run --no-sync python verification/fetch.py ../gaeb-data
uv run --no-sync python verification/check.py ../gaeb-data
uv run --no-sync python verification/scaling.py ../gaeb-data
uv run --no-sync python -m mypy.stubtest bimrails_gaeb
uv run --no-sync mypy --strict bindings/python/python
```

[GAEB](https://www.gaeb.de/de/service/downloads/gaeb-datenaustausch/) and
[BVBS](https://bvbs.de/zertifizierungen/) files stay outside Git.
[Checksums](sources.tsv) pin the inputs. Xerces checks the original XSD.
`coverage.tsv` counts reachable declarations per release and phase and lists
unused named types. Relative namespaces in two samples require C14N 2.0.
`conversion/audit/results.tsv` contains Xerces verdicts for converted outputs.

The 2021 BVBS X84 includes bidder labels 62 and 63 absent from the 2024 X83.
The original pair must report both. A separate copy omits them for pricing.
A locked [gaebboss](https://pypi.org/project/gaebboss/0.4.0/) run independently
prices three BVBS tenders and 46 X86 items. Regenerate the DuckDB reference with `uv run verification/rounding.py > verification/rounding.tsv`.

## Mutations

```sh
export GAEB_CASES="$(realpath ../gaeb-data/cases.tsv)"
cargo mutants -p bimrails-gaeb --profile release --jobs 3 \
  --output ../gaeb-data --cargo-test-arg=--test=corpus -- -- --ignored
```

[Results for 9f1f8c2](mutations-9f1f8c2.txt) cover the earlier 666 cases.
