# Mutants the property suite does not detect

`verification/mutants.py` applies each cargo-mutants mutant of
`crates/bimrails-gaeb`, rebuilds the extension and runs the whole property
suite; it refuses pytest arguments that select part of the suite unless
`--subset` is given, and refuses to start on a crate with uncommitted
changes (a run killed with SIGKILL leaves its mutant in the file).
`.github/workflows/mutants.yml` runs all mutants weekly in 120 shards and
the mutants of changed lines on each pull request, with `--examples 5`,
and publishes `missed.txt`. This file triages the local samples.

## Baseline

The unmutated tree must pass before a mutant counts as caught. With three
examples per property it did not: `test_rule[text.outline]` found only
schema-invalid mutants and the editing session never accepted
`move_before`, so every mutant would have been "caught". The workflow
therefore runs five examples, which also covers `test_business_rules`
(the old selection `-k 'not test_coverage'` was dropped). Two failures of
the unmutated tree were fixed before these samples:

- `test_model` raised `gaeb.decimal` for a schema-invalid quantity such as
  `"\xa010.765"`; the model of an invalid document may be missing, so the
  property now accepts the error exactly when System.Xml rejects the value.
- `test_coverage` could not compile its probe schema, which includes
  `GAEB_DA_XML_84%203.1%202009-12.xsd`: the IDREF scan read
  `schemaLocation` without decoding percent escapes (fixed in the core).

## Sample 1: `rules/numbering.rs`

The same 46 of its 74 mutants as the first run: the first 13 in source
order (the `oz.*` rules on the breakdown) and the 33 in
`CategoryNumbers`, `allowed`, `Level` and `Sequence`. The first run used
`-k "test_rules or test_editing or test_entries"` and missed 19 of 43
viable mutants, all test gaps. With the whole suite, whose
`test_business_rules` plants every `oz.*` violation with lxml:

```sh
uv run python verification/mutants.py --file crates/bimrails-gaeb/src/rules/numbering.rs \
  --re 'Sequence|Level::|CategoryNumbers|in allowed|allowed ->' \
  --re 'numbering.rs:(32|42|55|64):|numbering.rs:78:17|numbering.rs:77:' \
  -- --examples 5
```

Result: 41 caught, 2 missed, 3 unviable (a let chain cannot take `||`;
`Default` does not exist for two return types): 95 % of 43 viable
mutants. Both missed mutants were test gaps, not equivalent, and are now
caught (verified by applying each and running `test_business_rules`):

| Line | Mutation | Why it survived | Fix |
| --- | --- | --- | --- |
| 205 | `allowed` → `true` | `tgRNoPart` admits only letters, digits and `_`, so no schema-valid document reaches `allowed`; the case planted only `_`, which the all-underscore clause also flags. | `oz.category-characters` also plants `-` and `.` (schema-invalid documents, still checked). |
| 356 | `key < prev` → `<=` (`oz.order`) | A duplicate OZ then also reported `oz.order`, which the `oz.duplicate` case allowed. | The case copies the nearest preceding position, so `oz.order` is no longer allowed with it. |

## Sample 2: `pricing.rs`

All 35 mutants (line amounts, rounding, surcharges, adjustments, totals),
same command with `--file crates/bimrails-gaeb/src/pricing.rs --re
'pricing.rs:'`. Result: 33 caught, 0 missed, 2 unviable (`Default` does
not exist for `LineAmounts`): 100 % of 33 viable mutants. The certified
unit price breakdowns, the printout totals and the invoice amounts
compare every price product against independent sources.

The 81 mutants took 4.3 hours in three shards (two minutes for a caught
mutant, about 25 minutes for a missed one, which runs the whole suite).
