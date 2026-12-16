# Architecture

## Bird's eye view

GAEB DA XML is the exchange format for bills of quantities, bids, contracts,
orders and invoices in German construction, in versions 3.1 to 3.4. A bill of
quantities (Leistungsverzeichnis, element `BoQ`) lists the work to be priced,
position by position. Each step of an exchange is a phase with its own file
type, declared in the element `DP`, such as X83 for a tender and X84 for the
bid that answers it. GAEB publishes an XSD per version and phase, and a
Fachdokumentation with rules the XSD cannot express. The files are contract
documents, so nothing may be lost and amounts must stay exact.

The library reads a file, checks it against the XSD and the Fachdokumentation,
edits it, converts it to another version, derives the next phase and compares
files. All logic is in the Rust crate. Python calls the same code.

The crate is the library that users install, as a Rust crate or as a Python
wheel. The directory `verification` holds the tests and is not shipped.

### Reading: one original, three views

```mermaid
flowchart LR
  bytes[original XML bytes] --> translator
  translator --> models[family models]
  translator --> obs[observations]
  translator --> tree[element tree]
  models --> evaluate[evaluate: amounts, comparisons, input checks]
  obs --> rules[rules: findings]
  tree --> convert[version conversion]
```

`Document::read` keeps the original bytes unchanged. The translator is the
only component that reads XML, and it derives three views from those bytes.
Each view serves one purpose, and none is ever written back:

- **Family models** show the business content in the same form for every
  version: positions, quantities, prices and amounts. They hold only valid
  content and no XML. Code that evaluates a document uses them, for example to
  compute totals, compare bids or check a caller's prices before a bid is
  derived.
- **Observations** are values the translator records for the rules, with
  their byte offset in the file. Rules need what the models leave out: invalid
  values, the raw spelling of numbers and OZ, and the location for each
  finding. Rules never see XML and do not read a document's family models; they
share only value types such as `Decimal` and OZ parts with them.
- **The element tree** (`Exchange`) maps the elements of one version to the
  next and is used only to convert a document to another version.

### Writing: new bytes, never from the models

```mermaid
flowchart LR
  bytes[original XML bytes] -- splice changed ranges --> edit[Editor]
  bytes -- splice changed ranges --> convert[convert]
  bytes -- copy GAEB content --> derive[derive]
  edit --> out[new XML bytes]
  convert --> out
  derive --> out
  out --> doc[new Document]
  out -- validate --> schema[SchemaValidator]
```

Every change produces new bytes from the original, which are read as a new
`Document`:

- `Editor` and `convert` replace only the byte ranges they change. Comments,
  unknown elements and the spelling of numbers stay as they were.
- `derive` writes the document for the next phase, for example a bid (X84)
  from a tender (X83). It copies the GAEB content of the source XML and adds
  the caller's input after checking it against the family model. Content it
  cannot carry over is reported as a loss.

The family models are not used to write, because a model does not contain
everything a file contains. Writing from a model would drop the rest.

### Library and development

```mermaid
flowchart LR
  subgraph library[Library: shipped]
    rust[Rust crate bimrails-gaeb]
    python[Python module bimrails_gaeb] -- calls --> rust
  end
  subgraph dev[Development only: not shipped]
    verification[verification test suite] -- tests --> python
    oracle[Oracle.cs .NET validator] -- expected verdicts --> verification
  end
```

All logic is in the Rust crate. The Python module converts values and calls
the same code. The test suite uses only the Python module and takes its
expected results from independent sources such as `Oracle.cs`.

## Entry points

The public API starts at a few types:

- `Document::read` takes bytes and always returns a `Document`. Problems in the
  file become `Diagnostic`s, each with a code, a message and a location.
- `Document::model` returns a `Model`, which tells the document's family and
  gives typed access to its content.
- `Document::check_rules` returns the rule findings. `convert` changes the
  version, `derive` writes the document for the next phase, and `differences`
  compares two documents element by element.
- `Editor` is a working copy of a document. It inserts, moves, renumbers and
  removes positions and categories and returns a new `Document` after each
  accepted change.
- `SchemaValidator` is the trait for XSD validation. `Schema` implements it
  with libxml2.

## Code map

Each section names a directory or a group of modules, says what it does and
what it may not do. An **Architecture Invariant** is a rule the code keeps on
purpose; breaking it breaks the design, even if the tests still pass.

### `crates/bimrails-gaeb/src/translator`

The XML layer. It reads bytes into a `Document` and writes bytes back. The
XML parser roxmltree reports, for every element and attribute, the byte range
it came from. `edits` (the `Editor`) and `conversion` (version change) write
by replacing such ranges in the original bytes (`rewrite.rs`), so everything
else stays as it was. `transition` writes a follow-up phase as a new document
from the GAEB content of its source and reports what it leaves behind.

The four GAEB versions name and nest some elements differently. Each version
therefore has one `Translator` value in `version.rs` that records how it
differs. Which elements may appear where in each version and phase is data in
`shapes.tsv`, generated from the official XSDs by `verification/shapes.py`.

**Architecture Invariant:** `Document` holds the original bytes and never
changes. Models and diagnostics are derived from them and never written back.
Bytes outside an edited range stay identical, so comments, encoding and the
spelling of numbers survive every edit.

**Architecture Invariant:** only `translator` and `schema` parse XML, and only
`translator` knows which version a document has.

### `award`, `invoice`, `order`, `measurement`, `cost`, `bill`

The family models. A document family is the kind of content a phase carries,
and each family has one model that looks the same in every version:

- `Award`: bills of quantities from tender to contract (X52, X80 to X88).
- `Invoice`: invoices (X89).
- `Order`: trade orders between contractor and supplier (X93, X94, X96, X97).
- `QtyDeterm`: quantity takeoffs (X31).
- `ElementalCosting`: cost estimates by building element (X50, X51).

`bill` holds what the families share: positions (`Item`), the categories that
group them (`BoQCtgy`) and the ordinal number OZ, which identifies a position
by its category path and item number.

**Architecture Invariant:** the models contain no XML types.

### `decimal`, `pricing`

`decimal` stores every number with its original spelling, so `1.50` stays
`1.50`, and compares numbers by value. `pricing` computes amounts exactly and
rounds where the Fachdokumentation prescribes.

### `rules`

Business checks from the Fachdokumentation. Each rule is one row in
`rules/rules.tsv`: a code, the versions and phases it applies to, and the
section of the Fachdokumentation it implements. `build.rs` turns the rows into
Rust constants at build time. The checks themselves are Rust functions that
look at values the translator recorded while reading.

**Architecture Invariant:** every rule names its section. Rules report
findings and never change the document.

### `transition`

Which phase may follow which, for example a bid (X84) after a tender (X83).
Each permitted route is a constant in `transition.rs`. The XML for each route
is written by one file in `translator/transition/`.

### `difference`, `reconcile`

`difference` compares two documents element by element and reports changed
paths. `reconcile` compares the amounts of two bills or cost documents
position by position, matched by OZ.

### `schema`

XSD validation with the C library libxml2, compiled only with the Cargo
feature `libxml`. libxml2 deviates from the XSD 1.0 standard in a few places,
and one module corrects each of them:

- `absent`: removes particles with `maxOccurs="0"`, which libxml2 treats as
  optional.
- `redefine`: resolves type redefinitions that span three schema files.
- `references`: checks that every `xs:IDREF` names an existing `xs:ID`.
- `identity`: detects duplicate `xs:ID` values when libxml2 validates as a
  stream, without a tree.

**Architecture Invariant:** the core depends only on the trait
`SchemaValidator`, never on libxml2. Any other validator can take its place.

### `bindings/python`

The Python extension module `bimrails_gaeb._core`, built with PyO3, a Rust
library for writing Python modules. `_core.pyi` declares its types for type
checkers.

**Architecture Invariant:** the bindings convert values and errors and contain
no business logic. They release the GIL, Python's global interpreter lock,
during document operations, so other Python threads keep running.

### `verification`

Development only, not shipped. The test suite. It treats the library as a black box and calls it only
through Python. Hypothesis, a property-based testing library, generates input
documents from the XSDs. Expected results come only from third parties: the
validator in `Oracle.cs`, which runs on Microsoft's .NET XML implementation,
the requirements of the Fachdokumentation in `requirements.tsv`, and the
official sample files listed in `sources.tsv`.

**Architecture Invariant:** no expected value comes from the code under test.
A test that only repeats what the code does cannot find a defect.

## Cross-cutting concerns

These topics affect every component:

- **Errors:** a `Diagnostic` is a finding in a document, such as a missing
  quantity. An `Error` is an operation that cannot complete, such as a
  conversion to a version that lacks the phase. Python raises an `Error` as
  `GaebError`.
- **Untrusted input:** the library loads no DTDs, resolves no URIs and never
  accesses the network. `translator/limits.rs` rejects nesting deeper than 256
  levels and numbers longer than 1024 characters before they cost memory.
- **Losses:** a conversion or a derived document can drop content the target
  cannot hold. `Conversion` and `Derivation` list it as `Loss`, and list fields
  that a party still has to fill in, such as bid prices, as `open`.
- **Threads:** the default Cargo feature `parallel` reads large documents on a
  second thread.
- **Schemas:** the official XSDs are not in the repository. `fetch.py`
  downloads them and checks their checksums.
