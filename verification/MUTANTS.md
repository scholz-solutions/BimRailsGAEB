# Mutants the property suite does not detect

`verification/mutants.py` applies each cargo-mutants mutant of
`crates/bimrails-gaeb`, rebuilds the extension and runs the property suite;
`.github/workflows/mutants.yml` runs all 4767 mutants weekly in 120 shards
and the mutants of changed lines on each pull request, and publishes
`missed.txt`. This file triages the local sample.

## Sample: `rules/numbering.rs`

46 of its 74 mutants: the first 13 in source order (the `oz.*` rules on the
breakdown) and the 33 in `CategoryNumbers`, `allowed`, `Level` and
`Sequence`. Command:

```sh
uv run python verification/mutants.py --file crates/bimrails-gaeb/src/rules/numbering.rs \
  --re 'Sequence|Level::|CategoryNumbers|in allowed|allowed ->' \
  -- --examples 5 -k "test_rules or test_editing or test_entries"
```

Result: 24 caught, 19 missed, 3 unviable (a let chain cannot take `||`;
`Default` does not exist for two return types). Detected: 24 of 43 viable
mutants, 56 %. All 19 missed mutants are test gaps, none is equivalent:

| Line | Mutation | Why it survives |
| --- | --- | --- |
| 42 | `> 14` → `==`, `<`, `>=` (`oz.width`) | No property plants a breakdown wider than 14 characters or checks that a valid one raises no `oz.width`. |
| 55 | `> 5` → `==`, `<`, `>=` (`oz.depth`) | Same for more than five hierarchy levels. |
| 64 | `==` → `!=` (`oz.lot`) | Same for a lot below the first level. |
| 77, 78 | `delete !`, `==` → `!=`, `\|\|` → `&&` (`oz.item`) | Same for a breakdown without a single item level. |
| 205 | `allowed` → `true` | No property plants characters outside the OZ alphabet. |
| 272, 273 | `Level::accepts` → `true`, `&&` → `\|\|` | No property plants an empty or non-numeric part on a numeric level. |
| 291 | `\|\|` → `&&`, `==` → `!=` (`Level::encode`) | Padding changes the sort key, not equality: duplicates are still found, and nothing checks `oz.order`. |
| 352 | `\|\|` → `&&` (invalid index) | No property plants an index wider than one character or on a breakdown without an index level. |
| 356 | `<` → `==`, `>`, `<=` (`oz.order`) | `test_rules` checks only that `oz.duplicate` is reported exactly where expected; `oz.order` has no expectation from an independent source. |

The gaps share one cause: `test_rules` checks one rule (`oz.duplicate`)
against an independent expectation; the other `oz.*` rules are only
checked to carry a code, a source and a location. A property that plants
each violation with lxml, or that requires no finding on the official
files, would catch these mutants.
