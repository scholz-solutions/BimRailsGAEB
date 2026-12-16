# Decisions

Where the official documents leave a choice open, the choice and its reason.

## K2, K3, K11, K13: identity, schema verdicts, threads, isolation

- **IDREF resolution (K3).** After `test_mutations` removed an `Order/…/Quotation`,
  libxml2 accepted a document whose `PriceModification/Quotation/@IDRef` named
  no `xs:ID`. System.Xml and the Python `xmlschema` package both reject it.
  XSD 1.0 Part 1 §3.3.4, Validation Rule "Validation Root Valid (ID/IDREF)",
  requires every IDREF to match an ID, so libxml2 is wrong: it records IDs
  while validating against a schema but resolves IDREFs only for DTDs.
  `Schema` therefore runs a supplementary check after libxml2 accepts a
  document (`schema/references.rs`). It looks the values up in libxml2's own
  ID table (`id()` in XPath), which holds exactly the attributes the schema
  types as `xs:ID`, and reports at the referencing element. The IDREF
  attribute names are read from the compiled schema set: every name whose
  every declaration is `xs:IDREF`. In all pinned GAEB schemas that is
  `IDRef` (123 declarations); none declares `xs:IDREFS`, an element of type
  `xs:IDREF` or a type derived from it, so those forms are not handled.
  The values come from a scan of the bytes and are looked up in batches of
  4096 distinct tokens (`id('a b …')` must return as many elements, since
  an element carries at most one `xs:ID`). The former single XPath over
  all attributes exceeded libxml2's limit of ten million nodes per node set
  in the 246 MB copy of K14 and reported `cannot resolve IDREF values`.
  The scan also tokenizes correctly: libxml2 2.9.14's `id()` keeps leading
  whitespace in the first token, so `IDRef=" A "` was reported as dangling
  although System.Xml accepts it (checked with the reference validator).
- **Streaming validation (K3, K14).** libxml2 builds a tree of about eight
  times the input for validation (1.9 GB for 246 MB). A document is
  therefore first validated as a stream (`validate_file` on a temporary
  file only the owner can read; the `libxml` crate streams only from a
  path) on a context of its own: libxml2 2.9 keeps a stream's locator in the
  context, and a later tree validation on it read freed memory (crash on
  the first invalid document). A stream checks the same constraints except
  that libxml2 records `xs:ID` values only on attribute nodes of a tree: a
  duplicate `xs:ID` passes (verified on a copy of `2008-003.X86`) and the
  IDREF check has no ID table. `schema/identity.rs` closes both gaps where
  the element name decides whether an attribute is `xs:ID`; this holds in
  all pinned GAEB schema sets except those with `xs:redefine` (X31, X50,
  X51), which always use the tree. The stream's verdict counts only if
  libxml2 accepts the document, every element is in the target namespace
  (other namespaces may hold unassessed wildcard content), no `xsi:type`
  or `xml:id` occurs, the `xs:ID` values are unique and every IDREF names
  one of them, and the declaration names UTF-8 (the tree parser ignores a
  declared encoding of the normalized bytes, a stream would follow it).
  Otherwise the tree validates as before, so every diagnostic still comes
  from the tree. Compared on all 44 publisher files and 334 mutated
  copies (duplicate and malformed IDs, dangling and padded IDREFs,
  `xsi:type`, `xml:id`, a foreign declared encoding, a missing element),
  the verdicts and diagnostics equal the previous ones except for the padded
  IDREFs above and the columns described next.
- **Byte order mark.** quick-xml counts positions after a byte order mark,
  so `locate` built its marked copy three bytes off and every schema
  diagnostic of a file with a BOM lost its column. Positions now add the
  mark; the eleven BOM files among the publisher files show the column of the
  offending start tag.
- **Editor and dangling references.** Since that fix, the editor refuses a
  replacement that removes an ID still referenced elsewhere with
  `xsd.validation`. `edits.entries` accepts that code exactly when an
  `IDRef` outside the replaced subtree names an ID inside it.
- **Identity constraints (K3).** The only active `xs:unique`
  (`UniqueCtlgSustainability`, 3.4) selects `.` and so cannot be violated;
  the other one is commented out. ID uniqueness and IDREF resolution are the
  identity constraints the violations property exercises. The schemas declare
  no `length`, `minLength` or `maxExclusive` facet; `minExclusive` occurs only
  in `tgPositiveFloatWithoutZero` (3.4) on branches the drawn inputs did not
  reach, so it stays unproven.
- **Expected locations (K3).** A value, attribute or content violation is
  expected at the start tag of its element; a missing child at the next
  sibling or the parent; a surplus occurrence at the added copy; a duplicate
  ID at the later element. Start tags are located with expat, independent of
  libxml2.
- **Contradictions (K2).** The expected identity error is derived from the
  namespaces the official entry XSDs declare: `gaeb.namespace` for an unknown
  namespace, `gaeb.version` when `GAEBInfo/Version` is not the namespace's
  version, `gaeb.phase` when the namespace declares no profile for the family
  and `DP`. Only identity codes may appear; `gaeb.edition` may accompany a
  changed version because `VersDate` then disagrees too.
- **Network probe (K13).** No network namespace is available in the dev
  container. The properties point every external reference at a local TCP
  listener (and at a local file holding a marker) and require zero
  connections and no marker in any output. The listener proves at setup that
  it notices a connection. Entity payloads stay small (four levels of the
  billion-laughs pattern): the library refuses DTDs, so size adds nothing.
- **Fuzzing (K13).** Random byte replacements run through every document
  operation of the Python API (read, validate, rules, differences, convert,
  derive, model, editor). `cargo fuzz` is not added: it needs a nightly
  toolchain and libFuzzer in CI, and the core is reached only through the
  same operations the Hypothesis property already drives.
- **GIL release (K11).** A Python thread records timestamps while one
  operation runs on a publisher X83 file scaled to about 4 MB (items repeated
  with free numbers and fresh IDs). The switch interval is raised to 0.5 s,
  so the thread can only run inside the operation if the operation releases
  the GIL; a timestamp in the middle half of the operation is required.
  A pure-Python control (`sum(range(...))`) shows none.
- **CI.** `ci.yml` runs `stubtest` and `ty` on the bindings for
  every pull request on each CPython release, not only in the final
  verification workflow.

## K6, K10: answer pairs, stated totals, price comparison, differences

- **Published pairs (K6).** No library output decides which published files
  belong together. `pairs.related` pairs two files of the same version and
  `VersDate` when the publisher's metadata agrees wherever both sides carry
  it: project name and label, bill name and `OWN/AwardNo`; files without a
  project name pair only within one archive. The source must be the latest
  related export issued no later than the answer (`GAEBInfo/Date`, `Time`).
  An X81 is paired as the X83 it is issued as (GAEB 3.1 §4.3, 3.2–3.4 §3.3);
  81→82 and 81→83 are not answer pairs. These rules exclude three
  apparent pairs: the 2008 X81 against the 2009 X84, the 3.3 Bauausführung X83
  (2024) against the X84 (2021), and the BVBS 3.3 AVA X84, which was exported
  three minutes before its X81. The published X86s are not awards of the
  published X84s (another contractor, exported earlier), so `check_award` has
  no published pair. What remains: five bid pairs (3.1, 3.2 AVA, 3.2
  Bauausführung, the 2008 export, 3.1 Bauausführung), the 3.3 framework set
  (time bid, time award, call off) and two measurement pairs (X86→X31).
- **Generated pairs (K6).** No foreign X87, X93–X97 exists. Answers to
  generated X86, X93, X94 and X96 are built with lxml from the transfer rule
  of their phase: same content in the target namespace and the same edition,
  a new `ProgSystem` and `Date`, `CallOrder V` dropped from a quotation and a
  purchase order set to CO, COfromOffer or CreateCOfromOffer, and an X96 on an
  X94 restricted to supplied items with a positive quantity (GAEB 3.2–3.4
  §9.1). The oracle must accept the result; the rest is rejected.
- **Mutation codes (K6).** Each mutation in `pairs.MUTATIONS` names the rule
  it breaks and the code it must produce per check; an empty set marks a
  change the rule permits (a call-off position gets a new OZ and states the
  required quantity, GAEB 3.2–3.4 §5.3). The finding must be located at the changed node or the
  position that contains it, except for a removed position, which has no
  node left. Supplements in a confirmation are left alone: the contractor
  may change them (GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3).
- **Copied GAEBInfo (K6).** GAEB 3.2 §11.2.3, 3.3 §11.2.2 and 3.4 §12.2.2 let
  every program write its own `GAEBInfo`. An answer whose `GAEBInfo` equals
  a source's in every child except `Version` and `VersDate` was not written
  by the answering program; the pair checks report it as `pair.gaebinfo`.
  GAEB 3.1 has no such rule, so the check is off for 3.1
  (`Translator::own_header`).
- **X94→X96 (K6).** An order on a quotation (GAEB 3.1 §7.1, 3.2–3.4 §9.1)
  is checked like a purchase: `CallOrder` CO, COfromOffer or
  CreateCOfromOffer, the quotation's terms, items known, unique and supplied,
  a positive quantity. `CallOrder` may be absent.
- **X89 sequence (K6).** GAEB 3.3 §8.1.1 makes the invoice and payment
  history of earlier invoices optional and leaves the invoice structure to
  the client, so it states no rule that relates one X89 to the previous one.
  No check was added, and no foreign X89 exists to test one.
- **Stated totals (K10).** The repository holds no PDF and no PDF reader.
  The reference results are the result fields the publishers' AVA software
  wrote into their X84 and X86 files: `IT` of each item, `Totals` of each
  category and of the bill (`test_evaluation.py::test_stated_totals`). The
  library reads a copy whose result fields are masked (`prices.masked`), so
  it cannot pass by copying them. With `TotAfterDisc`, `Total` is the
  category's sum before its own discount; with `Total` alone, either reading
  is accepted, the former computed from the library's rounded amounts of the
  category's active contents. Excluded alternatives (`prices.active`) state
  0.00 or a nominal amount and are not compared. An offer X84 omits what its
  request fixes (Qty, QU, Provis, alternative group, markup type; GAEB 3.3
  §11.2.3); those fields are taken from the request position with the same
  OZ.
- **Price comparison with several bids (K10).** Bids are the publisher's X84
  and copies of it with redrawn unit prices. A row's expected contribution
  is the published `IT` (zero for excluded items) or, for a redrawn item,
  Qty × UP rounded half up to cents (GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17
  points 1, 2). Only items whose published `IT` already follows that rule,
  that carry no item discount and lie in no markup base are redrawn. The
  expected bill total is the published one plus the changes of items with no
  discount or lump sum on any enclosing level. Count, minimum, maximum and
  mean come from Python's `decimal` (mean rounded half away from zero to
  cents, as GAEB leaves statistics open). These are references because the
  published amounts come from the publishers' programs and the rest from the
  Fachdokumentation's rounding rule in an independent arithmetic. The
  library has no rank; the order of the bid totals is compared instead.
- **Differences (K10).** No GAEB document defines a difference. The
  expected result is the documented contract of `Document.differences`,
  recomputed with lxml: attributes, nonblank text nodes and empty elements
  by indexed path, compared as two maps. Version, release and phase and
  their ancestors are not edited, since they decide the document type.
- **X50, X51, X52 and invoices (K10).** The pinned sources hold no foreign
  X50, X51, X52, X89 or X93–X97 documents, only their schemas. No
  third-party implementation is available under terms that allow running it
  as a reference here; the GAEB toolbox and the commercial AVA programs are
  closed. Reconciliation and invoice amounts stay unproven by foreign data;
  their transitions are covered by the generated properties only, and the
  X50, X51 and X52 by documents built by rule (see "Costing" below).

## K4, K5: business rules and BVBS criteria

- **Inventory (K4).** `requirements.tsv` (see "Rule catalog") lists every
  requirement of the rule tables (3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4
  §12.2.3) and of the normative prose with one disposition: `rule` (a
  registered code), `pair` (observable only in a pair of documents, K6), `xsd`
  (the official XSD already enforces it), `semantics` (built into a
  computation, not a finding) or `none` (not machine-checkable, with the
  reason). `test_inventory_matches_registered_rules` ties it to
  `business_rules()`: each rule row names registered codes within their
  versions and citing one of the row's sections; each registered code is
  inventoried.
- **Violation property (K4).** `test_rule[code]` mutates an official sample or
  an XSD-generated document of the rule's scope as the rule text describes
  (`rule_violations.py`), requires the finding within the mutated object, none
  of the same code there in the unmutated twin, no other new codes than the
  ones the same change necessarily breaks, and at least one schema-valid
  mutant (System.Xml). Sources beyond 65534 lines are skipped because
  diagnostics carry 16-bit lines (architecture review 5.3).
- **Unreachable:** `item.free-split`: every XSD of the scope puts `QtyTBD`
  and `Qty`/`QtySplit` in alternative branches of one choice (3.1 X84:
  `QtyTBD` maxOccurs 0), so no valid document violates it.
- **Extension rules:** `measurement.explanation`, `.length` and `.comment`
  concern `BVBS:Explanation` (3.4 §7.6), which no official XSD admits; their
  mutants are counted as detected without schema validity.
- **Unproven:** `measurement.total` (no official X80–X89B sample has takeoff
  rows; XSD-generated rows are not REB-evaluable), `invoice.amount`,
  `invoice.approval`, `invoice.discount`, `invoice.total` (no official X89 or
  X89B sample; generated invoices are inconsistent or give no reference
  finding). The 13 pair-only codes are K6 evidence.
- **Supplement positions** (Item 8, 3.4 §4.6.3): a position inside a `BoQ` or
  `BoQCtgy` that carries `CONo` is a supplement position and needs its own
  `CONo` (`item.supplement-number`).
- **§7.3 takeoff total** (`measurement.total`) applies to X80–X89B, where `Qty`
  is the billed quantity; it is skipped when the REB evaluation fails, since
  then no sum exists to compare.
- **UPFracDig** (`item.price-decimals`): only when `PrjInfo/UPFracDig` is
  declared. Without it the XSD allows three decimals, and the certified BVBS
  AVA files use them.
- **Sub-descriptions are not billed** (3.4 §4.4.2): `semantics`; line amounts
  take only the item's own fields. No separate property was built.
- **NoUPComps in X84** (`boq.components`): an X84 carries prices only; its
  labels belong to the X83, so the rule applies to X80–X83, X85, X86.
- **Texts in X50/X51:** text additions of cost elements outside the BoQ are
  observed like those of positions (3.3/3.4 §§10.1–10.3.2).
- **Certified files with findings:** real deviations, the Fachdokumentation
  stays normative (`EXCEPTIONS` in `test_business_rules.py`):
  Musterdatei_3.1_2008-003.X86 labels its item level (BoQBkdn 1),
  Musterdatei_3.1_2008-004.X86 and the 3.1 Bauausführung X84 state category
  totals without VAT (3.1 §5.4 Totals 2), and the BVBS 3.2 files pad numeric
  OZ parts with leading zeros (3.2 §4.2.1).
- **BVBS criteria (K5).** `bvbs.tsv` maps each criterion of the four BVBS 3.3
  Prüfkriterien to a test or to N/A with a reason; most are interactive steps
  of a certified application (import view, price entry, export, printout,
  GAEBXml-Checker). The criteria documents and the certification printouts
  are PDFs and are not part of the corpus. Expectations come from the sample
  files themselves: AVA totals through `test_stated_totals` (K10), unit price
  decimals, currency and version from the stated fields, the contract sum of
  the Mengenermittlung X86 from its stated category totals, and every
  position, markup item and title from the sample's own items.
- **Mengenermittlung without printouts (K5).** No published file states the
  result of a takeoff: the X86 beside the BVBS x31 (3.3: 58, 3.2: 77) carry
  the contract quantities, which match none of the takeoff sums. Criteria
  2.4 to 2.6 are therefore proven on drawn rows (`test_takeoff_rows`):
  formula 91 rows with decimal summands and integer factors, whose value is
  recomputed with `decimal` and has at most three decimals; comments; and
  auxiliary values (marker H) with and without their formula 91 call. The
  expectations are the recomputed values and relations between the totals
  before and after: a comment adds nothing, an auxiliary value counts only
  through its call. The fixed-field formulas (01 to 32) of the sample rows
  are not recomputed: no public text defines them, so their values have no
  independent expectation.

## Rule catalog

- **One source of rule metadata.** Code, source, message, versions and phases
  of every registered rule live only in `crates/bimrails-gaeb/rules/rules.tsv`
  and the phase groups in `rules/phases.tsv`; `build.rs` turns them into
  constants. A missing row fails to compile, an unused one warns as dead code
  (a warning fails CI), and `test_catalog_matches_registered_rules` compares
  the table with `business_rules()`. The check logic stays hand-written, and
  no test expectation is taken from the catalog: expectations still come from
  the XSDs, independent recomputation and the publishers' files.
- **Why a loop.** The catalog and the code were derived from the
  Fachdokumentation by an AI. An AI finds its own errors poorly without
  external feedback, so each step below rests on something other than its
  judgement of its own work.
- **B1, completeness.** `passages.tsv` lists every normative passage found by
  a deterministic scan of the four Fachdokumentationen: rule table rows,
  sentences with a signal word or a zu-infinitive, and sentences of "Regeln"
  chapters. The scan runs outside the repository; the table holds only a
  digest of the normalised text, so no text of the specification and no PDF
  dependency enter the repository. Each passage names the requirements of
  `requirements.tsv` it states, or `none: <reason>` (descriptive, permission,
  process, xsd, duplicate, fragment). `test_passages_are_mapped` requires
  every passage to be mapped, every target to exist and every requirement to
  have a passage, except the four whose basis lies outside the
  Fachdokumentation (R108 REB-VB 23.003, R127, R129 and R130 the XSD
  annotations), each recorded as a `basis` row in `disagreements.tsv`. A new
  edition changes the digests and shows up as unmapped passages.
- **B2, correctness.** A fresh agent without access to the catalog, the code
  and the tests extracts versions, phases, condition and checkability from
  the passages of each requirement. Every difference to the catalog is a row
  of `disagreements.tsv` with its resolution; `test_disagreements_are_resolved`
  requires a resolution for each. The second extraction is also an AI and
  proves nothing; it points the human review at the contested rows. The
  first run gave 62 differences; resolutions marked "inferred" or "review
  first" go to the reviewer first. Among them: the rule tables name X80–X86,
  while the catalog applies some table rows to further phases; where
  chapter 4 restates the row, its stated scope X80–X89 (3.2–3.4 §1) carries
  it, otherwise the extension is an inference.
- **B3, human review.** `requirements.tsv` carries the pages of its passages
  and a `reviewed` column. Only a person sets `yes`, after reading the page;
  the order is contested rows first, then `none` mappings, then the rest.
- **B4, B5, external feedback.** The certified files must meet the rules
  (a rule rejecting one hints at a misreading, checked against the passage,
  not the test), and `test_rule` requires a finding on schema-valid
  violation documents, with mutation testing behind both.
- **End of a run.** No unmapped passage, no open disagreement, B4 and B5
  green. Every pytest run ends with `rule catalog: passages unmapped: n,
  disagreements open: n, requirements reviewed: x/N`.
- **Found by the loop.** A repetition must not add sub-descriptions to its
  base (`ref.repetition-sub`, 3.1 §2.7.4.4, 3.2–3.4 §4.4.4). 3.2 invoices
  carry no images (`invoice.image`, 3.2 §8.3); the writer drops them when it
  derives a 3.2 X89 from an award. An offer keeps the OZ structure (R144)
  and the text complement numbers (R145) of its request, both pair checks.
  3.3/3.4 dropped the exemption of a lead description inside a repetition
  (`item.sub-description` is split by version), and 3.2 states the GAEBInfo
  provenance too (R104).
- **Not built: style values** (R142, 3.1 §5.5, 3.2/3.3 §11.3.2, 3.4
  §12.3.2). The XSD leaves `tgAttStyle` to the documentation, whose table
  gives a value range per property. The publishers' own files (GAEB
  Musterdatei 3.1 2008-001, BVBS 3.1–3.3 test files) use `border-*: 1px
  solid` and quoted values outside it, so a closed reading would reject
  them (B4); the decision is the reviewer's.

## K7: phase transitions

`verification/transitions.py` holds a route table written from the
Fachdokumentationen. The properties compare the library table in
`crates/bimrails-gaeb/src/transition.rs` against it; both list the same
routes.

- **Candidates not provided.** No route is added for these:
  - X89 → X89. A follow-up invoice is a new derivation from the X86
    (GAEB 3.3/3.4 §8.1.1). Earlier invoices come in through the caller's
    `details`, not as the source document.
  - X83/X84 → X52. §10.3.2 names no source phase for X52. It describes only
    importing an X52 into an existing bill (`import_calculation`).
  - X96 without X94. §9.1 "Lieferauftrag" starts the trade flow with no
    preceding document, so it is authoring, not a transition.
  - X50 → X51. Neither document names a predecessor for X51.
- **Routes with a condition on the source.** X96 → X96 is provided only from
  an X96 that places or creates a call order (`CallOrder` `CO` or
  `CreateCOfromOffer`; §9.1 "Abruf zu Lieferung aus Abrufauftrag"). X86 →
  X86ZE is provided only from a framework contract (SpecialType `MastAgree`
  or `MastMaintAgree`, or MastAgrInfo; §§5.1, 12.2.3). Other sources are
  rejected with `phase.transition` and a reason. For GAEB 3.1, X87 depends on
  the edition: 2007-06 has D88 and 2009-12 has X87. The 3.1 Order phases
  exist only in the 2007-06 edition, so a 2009-12 X83 derives its X93 there.
- **Supplement invitation (X86 → X83).** ContrNo and ContrDate are not taken
  over, because the invitation comes before the award. COInfo/CONo identifies
  the supplement (GAEB 3.3/3.4 §4.6.3).
- **X84 and X85.** The bid does not return owner tender terms (AlterBidPerm,
  UPFracDig). LotGrp is left out of the X84 because X84 tgLotGrp requires the
  bidder's group total, which the caller does not supply. This is a
  limitation. The X85 does not carry the award key: §4.6.1 asks only the X84
  to return it, and `check_alternative` does not compare it. A PerfDescr
  without bidder text keeps only its number under the Regeln für DA84, so the
  bid leaves it out. The 3.4 sustainability catalogue (CtlgSustainability)
  has no place in the X84; the bidder answers its indicators (§11.1.2).
- **X84Z and X96.** The X84Z returns only the bidder's answers, as in the
  published Beispiel_01, and is treated as a reduced document. An item with
  BidUpDownReq `No` has no answer and is left out. An X96 does not
  repeat the supplier's DeliveryChara (LiefKennZ) from the X94.
- **X86ZE.** Items are listed flat and numbered anew, with the original OZ in
  WICNo, as in the published Zeitvertrag X86ZE Beispiel_01. The breakdown is
  therefore not taken over.
- **X83 from 3.1 forecasts.** PredQty (the 3.1 forecast quantity) is not part
  of the X83 answer content.
- **Losses.** `Derivation.losses` names comments, processing instructions,
  foreign elements and elements unknown to the target schema. Content that the
  exchange rules omit is not a loss. The properties hold the library to this
  contract:
  - A comment, processing instruction or foreign element injected anywhere in
    the source is either written or reported exactly once, on its own or with
    the element around it. Such markup is not subject to the exchange rules,
    so it is reported even inside omitted content.
  - Losses do not overlap and are in source order.
  - For Award and Invoice targets, every source name that the target XSD does
    not declare is reported. X31, X84Z and X86ZE are reduced documents
    (§§5.2, 5.3, 7.3), and Order targets build their items from the bill
    (§9), so these are left out of the name check.
  - Content that an open entry points the caller to may be left out of the
    result, for example a 3.1 NamePrj that exceeds the Order limit.
- **Published pairs.** The 3.1 Musterdatei 2008-001 X84 and the BVBS AVA 3.3
  X84 give a total (IT) for alternative items and for items in alternative
  groups. GAEB 3.1 §2.7.5.2 and 3.2–3.4 §4.5.2 write "Nur Einh.-Preis" there
  instead, and BVBS AVA §5.6 checks that no total is present. The library
  therefore writes none, and `test_published_pairs.py` compares totals only
  for other items. The published 3.1 X86 records no choice for alternatives or
  provisional items, so the award leaves these choices open to the caller.
  The X84 exported from an X86 has no total for an item that the X86 cancels
  (NotAppl), because the X86 holds 0.00 and not the bidder's amount.

## K14: scaling and binding overhead

- **Inputs.** The deleted benchmark timed one copied item in a collapsed
  bill, a hand-built document. `test_scaling.py` takes the largest official
  X83 and X86 bill per version, whatever its size (six bills, 28–2560
  positions, 0.1–2.8 MB), and repeats every numbered entry of each item
  list 100 times, renumbered in order, with fresh IDs. Copies leave out
  `ALNGroupNo`/`ALNSerNo`: the group number stops at 999 (`tgALNGroupNo`),
  and System.Xml rejected copies with fresh groups. Each 100× copy must be
  valid for System.Xml and libxml2 and yield the same rule codes as the
  original. The 1× input is the original file. The 100× copy of
  `2008-003.X86` has 256,000 positions and 246 MB; the reference validator
  reads it from a file (`Reference.validate_file`), because base64 in one
  JSON line exceeded the 2 GB heap of the .NET process.

- **Result** (median of 7 cold calls, ratio 100× / 1×, Rust and Python):

  | Bill | read | schema | rules | differences | write |
  | --- | --- | --- | --- | --- | --- |
  | 3.1 X83 `2008-001` (74 positions) | 31 / 33 | 31 / 28 | 47 / 34 | 21 / 22 | 7 / 8 |
  | 3.1 X86 `2008-003` (2560) | 77 / 78 | 82 / 82 | 93 / 88 | 48 / 46 | 56 / 71 |
  | 3.2 X83 (28) | 52 / 49 | 57 / 36 | 16 / 10 | 30 / 26 | 8 / 8 |
  | 3.2 X86 (74) | 40 / 44 | 63 / 59 | 55 / 46 | 22 / 23 | 7 / 9 |
  | 3.3 X83 (28) | 54 / 49 | 64 / 42 | 22 / 16 | 29 / 28 | 8 / 8 |
  | 3.3 X86 (74) | 45 / 43 | 57 / 61 | 52 / 42 | 24 / 24 | 6 / 7 |

  At 100× `2008-003.X86` takes 2.1 s to read, 1.1 s to validate, 61 ms
  for the rules, 0.66 s to compare and 47 ms to write. Python over Rust is
  0.87–1.16 for reading, validating and comparing, except 1.38–1.41 for
  validating the smallest bills at 1× (about 1 ms per call), up to 1.48
  for writing (`to_bytes` copies into a `bytes` object) and up to 1.74 for
  the rules of a small bill, where the call itself (about 10 µs) dominates.

- **Margin.** All operations are linear; the ratio approaches 100 where the
  1× call has no fixed cost left. Rules on `2008-003.X86` cost about 250 ns
  per position at either size (93–95×), dominated by `item.total` (exact
  decimal products). Under parallel load on the shared machine the same
  ratio was measured at 102× once, before the item rules ran in one pass.
  This is the operation closest to the bound.

- **What scaled badly, and the fixes.** `check_rules` reparsed the whole
  document on every call to recompute takeoff totals for
  `measurement.total`; that now happens once while reading (rules on
  `2008-003.X86`: 13.8 ms to 0.65 ms at 1×, 699 ms to 61 ms at 100×). The
  item rules made five passes over the positions; one pass reads each
  position once (70 ms to 61 ms at 100×). Schema validation built
  libxml2's tree (parse 95×, tree validation 104×, freeing the tree another
  0.9 s at 100× against 5 ms at 1×); a stream (see K3) takes 83×. The IDREF
  check failed outright at 100× (see K3).

- **Memory** (peak resident set, 246 MB copy of `2008-003.X86`). Before:
  reading 2.26 GB (the roxmltree tree is transient; a `Document` keeps
  1.07 GB: the bytes, decimals and the bill projection), schema validation
  3.42 GB and 1.9 GB more resident afterwards in the validator thread's
  heap, with a wrong result. After: reading unchanged, validation adds
  nothing measurable, `differences` holds both trees for 1.9 GB more. The
  whole K14 test peaks at 5.2 GB in Python (the lxml tree that builds the
  copy, then two documents while comparing) and 4.9 GB in the Rust example.
  The test creates documents only where it needs them and passes bytes, not
  documents, to the timing functions, so at most two documents live at once.

- **Timing.** Rust (`examples/scaling.rs`) and Python use the same
  procedure: one warm-up call, then single calls, each after writing one
  byte per cache line of a 256 MiB buffer, median of 7. Repeating a call in
  a loop would time the small bill from the cache, which the single call on
  the large bill never sees. Ratios use medians; the test fails above 100×.

- **Operations.** Read: `Document(bytes)`. Check: `check_rules` and
  `Schema.validate`, timed separately. Compare: `differences` against a
  copy with the first and last quantity changed, so the single-edit shortcut
  does not apply. Write: `to_bytes` plus writing the file.

- **`parallel` (review 5.6).** Measured on the ten real bills above 512 KiB
  and on 100× copies, built with and without the feature and with only the
  fast read path disabled (median of 9 cold calls each). The fast read path
  in `translator/parallel.rs` never changed the result: read times with and
  without it agreed within 7 % on every file, because none of them passes
  its preconditions. It is removed (about 170 lines). The second thread that
  `both` provides stays: `differences` is 30–46 % faster with it on every
  file. For reading it is mixed: 20–50 % slower on the 0.6–0.7 MB bills and
  their 100× copies, 31 % faster on the 2.8 MB bill.

## K4, K6, K7, K10, K11: invoices, alternatives, frameworks, selections

- **Invoice evidence** (`test_invoices.py`, `invoices.py`). Contracts are
  generated X86 documents confirmed by the oracle and the publisher X86
  files. The invoice details (InvoiceHeader and the other header data of
  X89/X89B) come from documents drawn from the target XSD with their BoQ
  removed; the library takes them as caller content. Billed quantities are
  drawn per item the derivation asks for. Amounts, markups and discounted
  totals are recomputed in `invoices.py` with `decimal` from GAEB 3.3
  §§2.1.2, 4.6.17 and 8.1.3 alone; the library output is never the
  expectation. Rules are proven by mutations of the valid invoice: a changed
  IT, Total, TotAfterDisc, an unapproved supplement and a billed
  subdescription (§8.1.3.10, not billed, so no finding is the expectation).
- **Which items an invoice bills.** §8.1.3.7–8: NotAppl and unapproved
  supplements are not billed. Provisional items with a total (Provis
  WithTotal) without a ProvisAccpt decision are billed; WithoutTotal items
  and alternatives (ALNSerNo ≠ 0) are unit-price only. The rule text does not
  say how an undecided provisional item is billed; the reading follows the
  published BVBS AVA X86, which carries totals for them.
- **Markup basis.** A markup item applies to the amounts since the previous
  group of markup items (3.3 §4.5.4). The BVBS AVA 3.3 sample prints 1400,
  1400 and 100 as the bases of 1.30.20.40, 50 and 70, which fixes this
  reading for consecutive markups.
- **Lot group totals.** A LotGrp total is the sum of the net totals of its
  lots (tgLotGrp, §2.1.2). The library now writes these totals when it bills
  an invoice and checks them as `invoice.total`; before, it copied the
  contract value.
- **Empty sections.** A section that bills nothing has total 0.00; a different
  stated total is reported (`invoice.total`).
- **Eleven integer digits.** tgDecimal_13_2 allows eleven integer digits for an
  amount (§2.1.2). Caller prices and quantities that give larger IT, Total,
  TotAfterDisc or TotalGross are refused with `phase.input` instead of
  writing an invalid document; the property expects the refusal exactly when
  its own bound exceeds 10^11.
- **Generated contracts rarely bill.** Most generated X86 items lack QU or a
  description, so the invoice stays open (`phase.required`) for them; the
  publisher X86 files and the generated ones with complete items carry the
  comparisons.
- **Takeoff total rule** (`test_bvbs.py::test_takeoff_total_rule`). Drawn
  takeoff rows in the layout of the certified X31 (57) are embedded into the
  certified X86 (58) with their recomputed total as Qty, which 3.3 §7.3
  permits; a changed Qty must give exactly one `measurement.total` within
  the item.
- **Alternative and difference bids** (`test_alternatives.py`,
  `alternatives.py`). X85 answers are built with lxml from the X83 by
  §4.6.15: Identical carries only prices and bidder complements "analog X84"
  (the bidder complements in CompleteText/DetailTxt as the publisher X84
  files carry them; UPComp where UPBkdn asks for it), Modified the full item,
  N/A no text, quantity or price, New an OZ the request does not use. Award
  header fields X85 does not define (OpenDate, OpenTime, ContrNo, OWN) are
  left out according to the X85 XSD. Difference bids exist in 3.1/3.2 only;
  their base offer name is written as the Award/AddText that the library
  defines (caption "Bezugsangebot"), since neither version defines a field.
  A free-quantity item gets a drawn quantity; the request keeps its own.
- **Unknown OZ in a difference bid** must be outside the whole request, not
  only outside the transmitted positions: a difference bid leaves requested
  positions out, and a number among them is not unknown.
- **Framework call-offs** (`test_frameworks.py`). X83Z → X84Z → X86ZR → X86ZE
  run with every open entry answered by drawn caller content; X86 sources
  without MastAgrInfo are refused (§5.1). Drawn X83Z/X86ZR documents often
  give every position the OZ "0"; their categories and services are
  renumbered within the BoQBkdn widths before use (and kept only if the
  oracle accepts them). WICNo is the dotted RNoPart chain, as in the
  published example 01 (2014-03); with RNoIndex the property does not fix
  the spelling. The property found that a framework whose services share an
  OZ was called off and then reported as "changed service type": the library
  now refuses such a call-off and its check reports the ambiguous OZ
  (§4.2.1).
- **An export run of its own.** An answer derived on the same date by the
  same program repeats the source's GAEBInfo and is rightly reported as
  copied (`pair.gaebinfo`). The properties draw a date different from the
  source's export date for the answer.
- **Supplement requests and inquiries** (`test_selections.py`). Supplement
  positions are marked in drawn and publisher X86 files with an own CONo
  1–998 and a COStatus from the XSD, in schema order; a position with CONo
  only on its category is not selectable (`phase.supplement`), as the library
  reads §4.6.3 "Herkunft einer Nachtragsposition". Supplier articles
  (Product/Article with ArtNo, Qty, QU) are added to drawn and publisher X83
  files; the inquiry lists them in bill order, which the rule text leaves
  open. The publisher files carry neither supplements nor articles.
- **3.4 under threads** (`test_threads.py`). No publisher issues a 3.4 X83;
  the largest 3.3 publisher request converted to 3.4 by the library is the
  input, accepted only if the 3.4 XSD validates it.
- **AVA 4.7.** `Line` does not expose unit price components; the criterion is
  proven without new API: the stated components (UPComp) of the certified
  X86 add up to UP, pass `item.price-components`, and a changed component is
  reported at its position.
- **Costing evidence** (`test_costing.py`, `costing.py`). No X50, X51 or
  X52 exists in the pinned sources. An X52 is built from an oracle-valid X52
  drawn from its XSD: its bill is replaced by a copy of the X80 (pruned to
  the X52 shape, dangling IDREFs redirected), its GAEBInfo names a program of
  its own, cost types get fresh keys or copy a complete, unique X80 type,
  and drawn positions get cost approaches and answers to requested bidder
  additions. The X80 is a generated X80 or a publisher X83/X86 of 3.2 and
  later converted to X80 (namespace, DP 80, LblBoQ from Name); publisher X84
  lack OutlCompl and are left out. X50 and X51 are built the same way from
  drawn X50/X51 documents with cost elements by rule (ElePart for x.1, EleNo
  for x.2) on bill positions; X50 has no ProjectBoQItemRef (§10.1). Every
  built document must pass the oracle, else it is not used. Expected values
  are computed with `decimal` from §10.3.2 and §4.6.17 only.
- **A missing performance (§10.3.2).** "Die Leistung kann als Divisor ...
  verwendet werden": with no Performance the value is divided by one, so
  K/E = KW / Menge. The library returned no unit cost before.
- **A blank CostApproachQU (§10.3.2).** "Wird keine Einheit übergeben, gilt
  die Einheit der Kostenart": a blank unit counts as none, and the cost
  type's unit applies.
- **Imported content (§10.3.2).** Only an existing bill takes an import.
  New cost types join the bill's; approaches replace those with the same key
  per position and the others stay; answers fill requested bidder additions
  (§4.6.16 analog). A costed line without exactly one position of its OZ is
  `cost.position`; the import refuses in the order position, duplicate key,
  unrequested addition.
- **Element totals.** An element amount is Qty x UP rounded to cents
  without a nonzero Markup, else its IT; X50 and X51 elements are matched by
  their dotted element number (§10.1).
- **ListInSubQty markups (§8.1.3.9).** "Zuschlagspositionen werden
  automatisch anteilig mit abgerechnet": a reference with SubQty bills
  billed amount x SubQty / contract Qty, rounded half up to cents. In awards
  without billing, SubQty stays a quantity priced at the unit price.
- **Lot group totals in X82 (§2.1.2, tgLotGrp).** The total of a LotGrp is
  the sum of the estimated nets of its lots; excluded positions count zero.
- **Totals beyond eleven integer digits (tgDecimal_13_2).** Bid and
  alternative bid totals (Total, TotAfterDisc, TotalGross) and section
  totals are refused with `phase.input` and a message naming the eleven
  integer digits; section totals were `phase.discount` before.

### Follow-up gaps

- No foreign X50, X51 or X52 exists; the costing evidence rests on
  documents built by rule. EKT/GKT fields and AddItem overrides in X50/X51
  are not exercised. Generated X80 documents hold at most one position;
  multi-position evidence comes from the converted publisher bills.
- `Translated::bid_totals`, the analysis API, reports totals beyond eleven
  digits without refusing them; only the writers refuse.
- Call-offs order markups (MarkupItemCTR/OWN with RefItem) only in published
  pairs; the property draws positions, hour and material items.
