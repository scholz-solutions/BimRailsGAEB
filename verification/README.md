# Verification

`just test-python` checks byte retention with Hypothesis through the installed bindings.
`just verify` needs the .NET 10 SDK. It downloads [pinned inputs](sources.tsv),
generates documents from the XSD with Hypothesis and compares validation with
System.Xml on the original schemas. Select a property or profile with
`just verify -k conversion --examples 2` or `just verify -k X83`.

Hypothesis changes the published result fields while retaining the inputs.
Recalculated item, bid and contract amounts must match the original XML.
`target/gaeb-data/coverage.tsv` separates reachable types from isolated probes.

Each run draws a fixed selection of `--examples` per case, so pull requests
are reproducible; `--randomize` draws new examples, as the nightly workflow
does. At the end of a session every property must have reached its
outcomes: schema-valid inputs, every editor operation accepted at least once,
a detected duplicate OZ and a localized difference. The reference validator
must answer each request within `--oracle-timeout` seconds.
