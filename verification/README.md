# Conformance checks

From the checkout, with Rust, uv and a JDK (tested with 21), choose an
external directory for the original documents and generated cases.

```sh
uv sync --locked
uv run --no-sync python verification/fetch.py ../gaeb-data
uv run --no-sync python verification/check.py ../gaeb-data
uv run --no-sync python -m mypy.stubtest bimrails_gaeb
uv run --no-sync mypy --strict bindings/python/python
```

[GAEB downloads](https://www.gaeb.de/de/service/downloads/gaeb-datenaustausch/)
and [BVBS certification](https://bvbs.de/zertifizierungen/) are the sources
for the SHA-256 manifest. The numbers are local source IDs. Keep this directory
outside Git. Use only a trusted schema bundle. The library does no downloading.

## Test design and scope

- The generator walks the effective element, group, attribute and type
  declarations. It constructs small instances for every entry schema and
  phase, then alters namespace, header, date, version or DP. Combined mutations
  require exact source positions for three errors in one document.
  Separate branch cases cover optional declarations and alternatives.
- Python xmlschema runs in lax mode solely to traverse the components because
  it rejects some GAEB restriction chains in strict mode. The independent
  JDK XSD 1.0 validator compiles the unmodified schemas, treats compilation
  warnings as failures, and judges each case. Unexpected generation results
  fail the run. The Rust validator uses xsd-schema in XSD 1.0 mode.
- For GAEB 3.1 the X84 archive from 2007 references the two companion
  schemas included in the general 2007 archive. The verification setup
  supplies those files locally. The JDK catalog resolves the signature
  schema's W3C DTD locally. Instance documents cannot load external resources.
- A 3.1 sample is checked against the release under which it is published.
  Archives 34 and 42 contain some identical documents. Retain both occurrences
  because the schema releases differ. BVBS X31 from 2021 uses that year's XSD.
  Schema validity and consistency of the phase indicators are separate results.
- Python checks C14N 2.0 with comments. C14N 1.0 in libxml2 rejects the
  relative MWM namespace in two BVBS samples. Both APIs additionally require
  byte equality, including comments, BOM, whitespace and unknown content.
- The Rust integration test is invoked explicitly by the checker, after
  producing the independent verdicts. Normal offline cargo tests require
  no copyrighted inputs. No aggregate pass for K1–K16 is inferred.

## Reachable declarations

For each release and phase, `branches.py` follows a shortest path to each
declaring type, including recursive edges, and combines paths when their
choice constraints allow it. Other mandatory content is completed with
terminating branches. The generator excludes particles with maxOccurs zero.
It assigns optional attributes as well as required attributes.

`reach.py` separately enumerates declarations from the effective content
models. It then walks the serialized XML again with schema defaults disabled.
A missing declaration fails the run. `coverage.tsv` compares the original
minimal case with the additional branch suite for each archive and phase.
A type is counted once per entry point even if used by several declarations.
Direct types include anonymous types and the types of attributes. Adding rows
counts a shared declaration again in each release and phase that uses it.

The denominator is the set reachable from GAEB in that profile. A library
also defines types for other phases. Named types outside the observed type
and base-type chains are listed in the last column. Imported signature
content and unconstrained wildcards are outside the GAEB traversal.
Coverage of declarations does not establish coverage of all facet values,
business rules or combinations. The independent validator must accept
every branch document before either product API is checked.

## Rebuilding the identity table

```sh
uv run --no-sync python verification/profiles.py ../gaeb-data > crates/bimrails-gaeb/src/profiles.rs
cargo fmt
```

The phase identifier comes from the official entry file and its namespace,
or the DP enumeration in the shared legacy schemas. X50 and X51 are bases
for the .1 and .2 entry schemas. The decimal name list projects possible
decimal fields for inspection. It does not resolve ambiguous local names
to a context-specific type or imply that an instance is valid.

## CI scope

Routine development uses the repository's existing path-filtered Ubuntu
26.04 checks. The separate platform workflow runs on explicit dispatch.
[GitHub requires the workflow on the default branch](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow)
before dispatch is available. Pin the revision under test when comparing
results across platforms.

[PyO3's stable ABI](https://pyo3.rs/main/building-and-distribution)
allows one wheel per OS and architecture for regular CPython 3.11–3.15.
Each of the three platform jobs builds it once. The first interpreter runs
the generator, independent validator, Rust corpus test and Python checks.
The four others replay the same cases against the installed wheel. This
avoids a second editable build and a sixth Python corpus run. A separate
free-threaded build would require a compatible ABI.

## Decimal oracle and mutation testing

For each schema-valid instance, Xerces supplies the effective type of each
element. The oracle selects decimal types excluding integer descendants,
records the original character data and evaluates the number with Java
BigDecimal. Both APIs check field order, count, name, lexical form and value.
This also catches omitted fields. The projection in the reader disambiguates
Length and Value using the declaring parent element. The generated list
includes simple-content extensions such as tgCtlgAssignQuantity. The JDK
probe uses both restriction and extension when checking decimal ancestry
because the 3.1 OrderItem quantity has an anonymous extension type.

After generating the cases, run cargo-mutants against the public Rust corpus
test. Set GAEB_CASES to an absolute path because mutants run in temporary
checkouts.

```sh
export GAEB_CASES="$(realpath ../gaeb-data/cases.tsv)"
cargo mutants -p bimrails-gaeb --profile release --jobs 3 \
    --output ../gaeb-data --cargo-test-arg=--test=corpus -- -- --ignored
```

See `mutants.out/missed.txt`, `unviable.txt` and `timeout.txt` under the
output directory. Uncompilable mutations do not count as detected.

## Price checks

The test harness reads X86 item IDs and published IT values directly from
GAEB and BVBS samples. Both APIs must compute those values from the other
fields, including positions marked as cancelled. Different releases can
contain copies of a bill. Counts are occurrences, not unique contracts.
The tests also modify copies of X83 and X84 inputs to exercise individual
business rules. Xerces validates the modified XML independently.

The published example in GAEB 3.4 section 4.6.17 illustrates why the two
rounding steps matter. The line calculation is also used on the earlier
3.1 samples where no equivalent general rounding section was identified.
These samples alone do not establish parity with independent AVA software
for complete totals, price comparisons or cost analysis.

## Invitations and bids

The BVBS Bauausführung samples provide published IT, category and bill totals.
The checks take the results directly from X84 and compare each row and each
subtotal on both APIs. The application code calculates them from X83 quantities
and X84 prices. The surcharge of EUR 85,000 in 3.3 is covered by BVBS criterion
1.14 and the net total of EUR 2,000,000 by 2.4. The 3.1 files also run despite
their independent schema failures. Pair consistency is a separate property.

The 2024 X83 (source 52) requests bidder fields 60 and 61. The 2021 X84
(source 53) also includes 62 and 63. We report both additional fields under
GAEB 3.3 §4.6.16. A separate generated copy omits the description containing
those extra fields so prices can be compared. Neither original is modified.
The test records this as an interpretation of the different release dates,
not a ruling by BVBS.

A second version of the 3.2 bid exchanges two published prices and their
corresponding totals for equal quantities in the same category. This checks
column order without computing new reference amounts. Seven other variants
change individual aspects of the reply while retaining XSD validity.

## Damaged input and external identifiers

Each generated entry point also gets a reproducible truncation, an invalid
UTF-8 byte after a multibyte character, a forbidden DTD with an external
entity, and a schema location hint pointing to the reserved .invalid domain.
A local entry schema is always supplied separately. The JDK parser rejects
DTDs before validation by design. That rejection is a parser policy result,
not an XSD constraint. Both APIs must retain all original bytes even on
failure. Canonicalization only runs on XML that can be parsed without a DTD.
For X84 the generator additionally corrupts an ID and requires the error
location to point to the attribute.

[Mutation results for 9f1f8c2](mutations-9f1f8c2.txt) list missed and
uncompilable mutations for the 666-case corpus on that revision. The
subsequent additions to the bid and parser suites are outside that measurement.

## Multiple datatype violations

Each branch document produces a second instance with invalid simple values.
The generator replaces values only when the effective type rejects a fixed
marker. It leaves Version and DP intact. Xerces collects all errors with a
SAX error handler. Its end-tag positions must coincide exactly with the
marked fields. For these compact ASCII instances, the oracle translates
those columns to the corresponding opening tags. The two public APIs must
each report precisely the same set of affected positions. Multiple violated
facets at a single field count as one position in this measurement.
