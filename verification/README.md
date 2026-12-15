# Verification

Run from the repository root with Rust, uv and the .NET 10 SDK.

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
[Checksums](sources.tsv) pin the inputs. System.Xml checks the original XSD.
`coverage.tsv` counts reachable declarations per release and phase and lists
unused named types. Relative namespaces in two samples require C14N 2.0.
`conversion/audit/results.tsv` contains System.Xml verdicts for converted outputs.

The 2021 BVBS X84 includes bidder labels 62 and 63 absent from the 2024 X83.
The original pair must report both. A separate copy omits them for pricing.
[gaebboss-core](https://crates.io/crates/gaebboss-core/0.4.0) independently
prices three BVBS tenders and 15 X86 orders. Regenerate the DuckDB reference with `uv run verification/rounding.py > verification/rounding.tsv`.

After generation, replay selected operations on both APIs without the SDK.
This is a development check. The full run always regenerates the corpus.

```sh
uv run --no-sync python verification/check.py ../gaeb-data --only invoices
```

## Mutations

Results by mutation ID for both APIs are
[1–20 and REB](mutations-812c0f7.txt), [21–36](mutations-827e167.txt),
[37–50](mutations-2d7c459.txt), [51–66](mutations-3221dc0.txt),
[67–75](mutations-bb9308a.txt), [76–82](mutations-f7329ad.txt),
[83–95](mutations-4114279.txt), [96–100](mutations-a666e64.txt),
[101–106](mutations-c7970c7.txt), [107–112](mutations-f486f42.txt),
[113–122](mutations-2002be4.txt), [123–127](mutations-bb54d99.txt),
[128–133](mutations-7c2999e.txt), [134–141](mutations-0b46673.txt),
[142–160](mutations-0eedb92.txt),
[161–169](mutations-c925905.txt),
[170–173](mutations-32a0b2e.txt),
[174–178](mutations-28e1ae6.txt),
[179–184](mutations-f371fcf.txt)
and [185–187](mutations-bfbe6f1.txt).

```sh
uv run --no-sync python verification/operation_mutants.py . ../gaeb-data ../operations-run
uv run --no-sync python verification/reb_mutants.py . ../gaeb-data ../reb-run
```

```sh
export GAEB_CASES="$(realpath ../gaeb-data/cases.tsv)"
cargo mutants -p bimrails-gaeb --profile release --jobs 3 \
  --output ../gaeb-data --cargo-test-arg=--test=corpus -- -- --ignored
```

[Results for 92947b1](mutations-92947b1.txt) cover 1,907 cases.
