# Verification

`just test-python` checks byte retention with Hypothesis through the installed bindings.
`just verify` needs the .NET 10 SDK. It downloads [pinned schemas](../codegen/schemas.tsv) and [sample files](samples.tsv),
generates documents from the XSD with Hypothesis and compares validation with
System.Xml on the original schemas. Select a property or profile with
`just verify -k conversion --examples 2` or `just verify -k X83`.

Hypothesis changes the published result fields while retaining the inputs.
Recalculated item, bid and contract amounts must match the original XML.
`target/gaeb-data/coverage.tsv` separates reachable types from isolated probes.

Each run draws a fixed selection of `--examples` per case, so pull requests
are reproducible; `--randomize` draws new examples, as `extended.yml`
does. At the end of a session every property must have reached its
outcomes: schema-valid inputs, every editor operation accepted at least once,
a detected duplicate OZ and a localized difference. The reference validator
must answer each request within `--oracle-timeout` seconds.

`uv run pytest verification/test_scaling.py --scaling -n 0` times reading,
checking, comparing, writing, converting, deriving and editing official bills
and their 100-fold copies in Rust and Python and writes
`target/gaeb-data/scaling.tsv`. It also reads the peak memory of one pass
over these operations and writes `target/gaeb-data/memory.tsv`. The largest
copy has 256,000 positions in 246 MB; a pass over it needs more than 8 GB.
`uv run pytest verification/test_practice.py --practice DIR` runs level 3
on files from practice in `DIR`, which stay outside the repository: reading
without loss, the round trip and the findings per file. It writes
`target/gaeb-data/practice.tsv`, the catalog of deviations with code,
severity, version, phase, handling and frequency; it contains no file names
and no file contents.
`verification/mutants.py` judges cargo-mutants mutants of the Rust core with
this suite; see its docstring.

Every push to a pull request runs `ci.yml`, including this suite on every
supported CPython release. A pull request is merged through the merge queue
("Merge when ready"), which in addition builds the wheel on Linux, macOS and
Windows and tests it there on every release. Random examples, the scaling run
and mutation tests run by hand: `gh workflow run extended.yml` and
`gh workflow run mutants.yml -f base=<commit>`.

`requirements.tsv` lists the requirements of the Fachdokumentation 3.1–3.4 and
how each is checked. `passages.tsv` maps every normative passage, found by a
scan of the Fachdokumentation PDFs outside the repository and stored only as a
digest, to these requirements. Only a person sets `reviewed` to `yes`.
