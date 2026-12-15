# bimrails-gaeb handoff

Branch `work` at `f82db64` addresses both findings from the review of
`7e8c5e7`. Full K1–K16 conformance remains unverified.

## API changes

- `4822552` moves family operations to the five typed models. This breaks
  existing callers. For an Award, change `doc.editor(schema)` to
  `doc.model().editor(schema)`. Rust exposes a typed `Translated` view via
  `Model::Award`. Translators keep the XML tree for lossless conversion.
- `f82db64` adds `award.item(id, number, quantity, unit, short_text, index=None)`
  and `award.category(id, number, label)`. Use Python `Decimal` for quantity
  and Rust `ItemData` for position fields. Empty categories get a total of
  `0.00` when required. Use `BillEntry.read` for special cases.

## Last verification

On Ubuntu 26.04 with CPython 3.14, 353 selected cases passed for models,
pricing, editing and byte retention. After refining XSD generation, the
65 entry cases passed again. These counts overlap. Across 36 eligible
profiles, five examples each appended a category and then an item.
System.Xml validated the result after each operation.

Cargo fmt, Clippy with warnings denied, cargo test, Rustdoc, stubtest
and strict mypy passed.

## Resume here

1. Follow the [setup](README.md#development) and rebuild with `just dev`.
   With .NET 10, run `just verify -k test_entries --examples 5` to reproduce
   the targeted check.
2. Map gaps in business rules, BVBS criteria, document pairs and transitions
   (K4–K7) to official sources. K10 still needs independent calculation
   software for full verification.
3. Before acceptance, run the [full suite](verification/README.md).
   Outstanding evidence includes Rust mutation detection, scaling,
   binding overhead and the full OS and CPython matrix.

Keep business logic in Rust. Use Hypothesis over the public Python bindings
with official GAEB and BVBS inputs only. Keep private files out of the
repository and avoid hand-written test scenarios.
