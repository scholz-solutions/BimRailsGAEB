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
wheel. The directory `verification` holds the tests and `codegen` the code
generator; neither is shipped.

### How a file moves through the library

```mermaid
flowchart LR
  bytes[XML bytes] -- decode, parse --> read[read by the shape<br/>of the source XSD]
  read --> central[central model]
  central -- edit, derive, evaluate, check rules --> central
  central --> write[write by the shape<br/>of the target XSD]
  write --> c14n[Canonical XML 2.0]
```

A file is parsed and read into the central model, which looks the same for
every version and phase. What the file may hold is decided by its XSD, the one
version and phase it declares: the generated code has a shape of every type
for every XSD, and reading follows the shape of the source XSD. Everything
the library does with a document works on the central model: editing,
deriving the next phase, computing amounts and checking business rules.
Writing goes the other way: it follows the shape of the target XSD and writes
Canonical XML 2.0. Saving in the same XSD and converting to another version
are the same step with a different target.

An edited, converted or derived document is not read from its own text.
Writing leaves the model as the target XSD holds it: what the XSD has no
place for leaves the model, and each element takes its place in the written
text. The document is built from that model and from what the writer noted
on the way. Only where the model cannot say what a reader of the text would
find is the text read: where an element is written as it was kept, where
text begins or ends with white space, or where two XSDs of one profile could
read it.

### Why Canonical XML 2.0

Canonical XML 2.0 gives every XML content exactly one spelling: attribute
order, quoting, escaping and whitespace are fixed, and comments are dropped.
The library uses its default settings. Because the spelling is fixed, the
library keeps nothing of how the input was written. It keeps the content in
the model and writes the canonical spelling from it. A file that already is
Canonical XML 2.0 therefore comes out byte for byte as it went in. That is
also how the tests prove that nothing gets lost on the way through the models.

Numbers are the one place where content and spelling meet: `1.50` and `1.5`
are the same value, but Canonical XML keeps text as it is. The models store
the written text next to the exact value, so `1.50` is written as `1.50`.

### Generated and hand-written code

```mermaid
flowchart LR
  subgraph dev[Development only: not shipped]
    gaeb[XSDs from gaeb.de] -- download, checksum --> codegen[codegen/rust.py]
  end
  codegen -- writes, committed --> generated[generated/]
  model[model.rs: hand-written] -- implements open functions --> generated
```

The structure of GAEB is not written by hand. `codegen/rust.py` reads
the official XSDs with the Python library xmlschema. For every GAEB type it
generates one Rust type of the central model, which holds the union of the
type's fields over all XSDs, one function that reads it and one that writes
it. What differs between XSDs is data: per XSD in which the type looks
different, the generator writes a shape, a table of the attributes and child
elements the type has there, in the order of the XSD, with how often each may
occur, its length and digit limits and the shape of each child. The two
functions follow the shape they are given, so a type that 34 XSDs spell in 34
ways is still read and written by one function each. Reading checks the order
and number of the child elements against the same table. Some GAEB types carry
another name in some XSDs, such as
the quantity determination types with the suffix QD or a misspelled element
in 3.1. The XSDs cannot say that two names mean the same thing, so
`codegen/hints.toml` lists these names, as data and nothing else, and the
generator treats them as one type or one field. Where the same child element
has a different type in different XSDs, the generator emits a function
without a body. Its body is
written by hand in `model.rs`, and the crate does not compile until it exists.
Content that has no way into the target XSD is reported as a loss.

The generated code is committed, so the crate builds without the network and
without the XSDs, which are not in the repository. The merge queue runs
`codegen/rust.py --check` and fails if the committed code is out of date.

### Parts that do not fit the XSD

A file can be well-formed XML and still break its XSD, for example with a
foreign element, child elements in an order the XSD does not allow or a
missing required element. Such a part is kept as unchanged XML at the nearest
model object that fits, and a warning names it. It cannot be edited. GAEB
derives no type from another, so an `xsi:type` attribute, which in XML
selects a derived type, is an error, and its element is kept the same way. Written
in the same XSD it comes out unchanged; written in another XSD it is listed as
a loss.

A file that is not well-formed XML is not a GAEB problem. The library only
decodes the bytes (UTF-8, or UTF-16 with a byte order mark) and hands the
text to the parser. If the parser fails, there is exactly one diagnostic,
which says that the file is not well-formed XML and passes on the parser's
message and position. Nothing else runs.

### Locations

Every diagnostic and every loss names its place as a path in the document,
such as `/GAEB/Award/BoQ/BoQBody/Itemlist/Item[3]/Qty`, and the OZ of the
position where there is one. A path stays valid after canonical writing and
exists for edited and derived documents, which have no input bytes. Only the
single diagnostic for XML that is not well-formed has a line and column,
because there is no document yet.

`locations` builds one index of all elements: parent, name, position among
its siblings, and the number parts and IDs that make up the OZ. The index is
filled from the parse tree when a document is read, and by the writer when a
document is written from its model. Rules, losses, edits and the schema
validator resolve their places through this index.

### Library and development

```mermaid
flowchart LR
  subgraph library[Library: shipped]
    rust[Rust crate bimrails-gaeb]
    python[Python module bimrails_gaeb] -- calls --> rust
  end
  subgraph dev[Development only: not shipped]
    codegen[codegen generator] -- generated code --> rust
    verification[verification test suite] -- tests --> python
    oracle[Oracle.cs .NET validator] -- expected verdicts --> verification
  end
```

All logic is in the Rust crate. The Python module converts values and calls
the same code. The test suite uses only the Python module and takes its
expected results from independent sources such as `Oracle.cs`.

## Entry points

The public API starts at a few types:

- `Document::read` takes bytes and always returns a `Document` that holds the
  central model. Problems in the file become `Diagnostic`s, each with a code,
  a message and a path. `to_bytes` writes Canonical XML 2.0.
- `Document::model` gives typed access to the central model.
- `Document::check_rules` returns the rule findings. `convert` writes the
  document in another version, `derive` produces the document for the next
  phase, and `differences` compares two documents.
- `Editor` is a working copy of a bill: every edit takes `&mut self`, and
  `document` gives the document as of the last accepted edit. Element keys
  from `Editor::element` follow their element through later edits. The Python
  package puts the working copy behind a lock, because Python objects are
  shared between threads.
- `SchemaValidator` is the trait for XSD validation. `Schema` implements it
  with libxml2.

## Code map

Each section names a directory or a group of modules, says what it does and
what it may not do. An **Architecture Invariant** is a rule the code keeps on
purpose; breaking it breaks the design, even if the tests still pass.

### `crates/bimrails-gaeb/src/generated`

Code written by `codegen/rust.py`, never by hand. `central.rs` holds the
types of the central model, `xsd/` one module per GAEB type with its shape in
every XSD and the functions that read and write it, and `schemas.rs` the list
of the XSDs. The functions the generator cannot write are declared in
`open.rs` without a body.

**Architecture Invariant:** files in `generated/` are only changed by running
the generator. The order and occurrence of GAEB elements appear only here.
Other code names an element only to reach a field of the central model.

### `crates/bimrails-gaeb/src/model.rs`

The hand-written part of the central model: the fields whose XSD types
differ, the bodies of the open functions from `generated/`, the parts kept
as written and the record of what a target XSD cannot hold. Writing can
settle the model, so that it holds what was written and nothing else. It also
holds the walk over the central model that the rest of the crate uses to visit
elements, read their text and find where each was read from.

### `crates/bimrails-gaeb/src/shape.rs`

What a shape is: the attributes and the content model of a type in one XSD,
and the check whether a sequence of child elements is what the content model
allows. XSD content models are deterministic, so the check needs neither
backtracking nor a compiled automaton. It knows no GAEB names.

### `crates/bimrails-gaeb/src/xml.rs`

What the generated code needs from XML: it reads roxmltree nodes into the
central model by a shape, notes the parts that do not fit, and writes
Canonical XML 2.0. The writer can note where each element is in the text it
writes. It knows no GAEB names.

### `crates/bimrails-gaeb/src/translator`

Turns bytes into a `Document` and a `Document` into Canonical XML 2.0. It
decodes the bytes, lets roxmltree parse them, picks the XSD from the
namespace, `GAEBInfo/Version` and `DP`, and runs the generated reading. On
the way out it runs the generated writing and the canonical writer. Only the
identity of a file and the length limits of its numbers are read from the
parse tree; every other fact comes from the central model. `written` builds
the document of a model that was written with an XSD, without parsing the
text again. Next to the central model a document keeps only the digits of
its numbers as the file wrote them, because the model holds a number by its
value.

The operations on a document live here too. `edits` changes positions and
categories in a copy of the central model, `conversion` writes the model with
the XSD of another version, and `transition/` holds one module per route
between phases, each a sequence of business steps on a copy of the central
model. Each step changes the generated types directly: a bid sets the prices
of `Item`, a contract award takes over the bid's `Totals`. Where a step needs
a calculation across many positions, such as the totals of a bid or the
amounts of an invoice, it builds a short-lived view that borrows from the
central model, computes with it and is dropped; no view holds a copy of the
document.

**Architecture Invariant:** roxmltree is the only XML parser that reads
content, and the canonical writer in `xml` is the only place that writes XML.
No other module builds XML as text.

### `award`, `invoice`, `order`, `measurement`, `cost`, `bill`

Business logic on the central model, one module per document family:

- `Award`: bills of quantities from tender to contract (X52, X80 to X88).
- `Invoice`: invoices (X89).
- `Order`: trade orders between contractor and supplier (X93, X94, X96, X97).
- `QtyDeterm`: quantity takeoffs (X31).
- `ElementalCosting`: cost estimates by building element (X50, X51).

`bill` holds what the families share: positions, the sections that group
them (the bill and its categories, with their totals) and the ordinal number
OZ, which identifies a position by its category path and item number. A
position is a view that borrows an item or a markup item from the central
model; what it states to be priced, such as quantity, unit price and
discount, is borrowed from it in turn when a rule or a calculation asks. A
request that uses an OZ twice is still read, checked and can be renumbered;
only a bid, an alternative or a contract that answers it is refused, because
these name the positions of the request by OZ.

`award::read` builds the bill a check or calculation of an award document
works on: the numbered positions, the passages a bidder completes and the
sections with their totals. It borrows from the central model and lives for
one operation.

**Architecture Invariant:** business logic works on the central model only
and contains no XML types and no element names.

### `decimal`, `pricing`

`decimal` stores every number with its original spelling, so `1.50` stays
`1.50`, and compares numbers by value. `pricing` computes amounts exactly and
rounds where the Fachdokumentation prescribes.

### `rules`

Business checks from the Fachdokumentation. Each rule is one row in
`rules/rules.tsv`: a code, the versions and phases it applies to, and the
section of the Fachdokumentation it implements. `build.rs` turns the rows into
Rust constants at build time.

The rules are grouped by what they judge, one module per group: `items`
the quantity, unit, price, total and content of single positions,
`numbering` the OZ mask and the numbers it governs, `structure` the layout of
a bill and its references, `text` the additions and styles of descriptions,
and `costs`, `invoice`, `order`, `takeoff` and `sustainability` their part of
a document.
Each module has a function `check` that walks the central model once when
`Document::check_rules` runs, and nothing of the walk is kept. A rule has one
of two forms. Where several rules judge the same subject, each is a row of a
table: the constant of the rule and a function that says whether the subject
breaks it. The subject is a type of the central model, such as a cost type,
or a view that borrows from it, such as an item with the item it refers to.
Where a finding belongs to one rule and the walk itself knows it, such as a
key that occurs twice or a sum that differs, the walk reports the constant
of the rule. Either way a rule that does not cover the version and phase of
the document is left out, and a new rule is a new row in `rules.tsv` and one
new row of a table or one new report.

```mermaid
flowchart LR
  tsv[rules.tsv] -- build.rs --> constants[rule constants]
  central[central model] -- one walk per group --> check[check of a group]
  constants --> check
  check --> findings[findings]
```

Only the rules on the digits of numbers do not walk the model: they are a
table over the digits the translator noted when it read the file.

The checks across two documents (`check_bid`, `check_award`,
`check_order` and the others) are rows of the same table; their phases name
the document a finding is reported on. Phases are values of the type `Phase`,
never strings: the phase groups of `rules/phases.tsv`, the routes of
`transition` and every comparison use it, and `build.rs` rejects a phase that
no XSD declares.

**Architecture Invariant:** every rule names its section. Rules report
findings and never change the document.

### `transition`

Which phase may follow which, for example a bid (X84) after a tender (X83).
Each permitted route is a constant in `transition.rs`, with the elements it
carries over. Its business steps are in `translator/transition/`, and the
result is written with the XSD of the target phase. What that XSD cannot hold
is reported as a loss, so nothing disappears silently.

### `difference`, `reconcile`

`difference` compares two documents path by path as they are written in
Canonical XML 2.0 and reports the changed paths. `reconcile` compares the amounts of two bills or cost documents
position by position, matched by OZ.

### `schema`

XSD validation with the C library libxml2, compiled only with the Cargo
feature `libxml`. libxml2 deviates from the XSD 1.0 standard in a few places,
and one module corrects each of them:

- `absent`: removes particles with `maxOccurs="0"`, which libxml2 treats as
  optional.
- `redefine`: resolves type redefinitions that span three schema files. The
  generator reads the XSDs with xmlschema, which resolves them itself.
- `references`: checks that every `xs:IDREF` names an existing `xs:ID`.
- `identity`: detects duplicate `xs:ID` values when libxml2 validates as a
  stream, without a libxml2 tree.

libxml2 reports a violation only with a line number, and no line above
65535. To name the element, `locate` validates copies of the document in
which a window of elements each starts on a line of its own, and looks the
reported line up in the index of `locations`. A document of any size is
located this way.

**Architecture Invariant:** the core depends only on the trait
`SchemaValidator`, never on libxml2. Any other validator can take its place.

### `bindings/python`

The Python extension module `bimrails_gaeb._core`, built with PyO3, a Rust
library for writing Python modules. `_core.pyi` declares its types for type
checkers.

**Architecture Invariant:** the bindings convert values and errors and contain
no business logic. They release the GIL, Python's global interpreter lock,
during document operations, so other Python threads keep running.

### `codegen`

Development only, not shipped. `fetch.py` downloads the official XSDs listed
with their checksums in `schemas.tsv`, `profiles.py` assigns each XSD its
version and phase, and `rust.py` generates `crates/bimrails-gaeb/src/generated`
from the XSDs and the names in `hints.toml`. With `--check` it fails when the
committed code differs from what it would generate. Its parts are in
`rustgen`: `xsd.py` reads the XSDs and finds the types that are equal,
`shape.py` and `central.py` build the fields of each type and their union,
and the `emit_*.py` modules write the Rust code.
`licenses.py` writes the license texts of the Rust crates that are compiled
into the wheel to `bindings/python/LICENSES-rust.txt`, and `dlls.py` lists
the libraries a Windows extension module loads, so the wheel build can check
that libxml2 is linked statically.

### `verification`

Development only, not shipped. The test suite. It treats the library as a black box and calls it only
through Python. Hypothesis, a property-based testing library, generates input
documents from the XSDs. Expected results come only from third parties: the
validator in `Oracle.cs`, which runs on Microsoft's .NET XML implementation,
the requirements of the Fachdokumentation in `requirements.tsv`, and the
official sample files listed in `samples.tsv`.

**Architecture Invariant:** no expected value comes from the code under test.
A test that only repeats what the code does cannot find a defect.

## Cross-cutting concerns

These topics affect every component:

- **Errors:** a `Diagnostic` is a finding in a document, such as a missing
  quantity. An `Error` is an operation that cannot complete, such as a
  conversion to a version that lacks the phase. Python raises an `Error` as
  `GaebError`.
- **Severity:** every `Diagnostic` is an error or a hint. An error breaks the
  XSD or a rule the Fachdokumentation states as mandatory; a hint departs from
  a recommendation or is a tolerated case. The severity is a column of
  `rules/rules.tsv`, set from the wording of the rule's source, and never
  decided for a single finding.
- **Untrusted input:** the library loads no DTDs, resolves no URIs and never
  accesses the network. `translator/limits.rs` rejects nesting deeper than 256
  levels and numbers longer than 1024 characters before they cost memory.
- **Warnings:** parts of a file that do not fit its XSD are reported as
  warnings, kept unchanged and cannot be edited.
- **Losses:** a conversion or a derived document can drop content the target
  XSD cannot hold. `Conversion` and `Derivation` list it as `Loss` with its
  path, and list fields that a party still has to fill in, such as bid prices,
  as `open`.
- **Threads:** the library starts no thread unless the Cargo feature
  `parallel` is enabled; then it compares two documents and checks the prices
  of a large bid on a second thread. The Python package enables it.
- **Schemas:** the official XSDs are not in the repository. `codegen/fetch.py`
  downloads them and checks their checksums, for code generation and for the
  tests.
