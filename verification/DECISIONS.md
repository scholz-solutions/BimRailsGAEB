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
- **CI.** `ci.yml` runs `stubtest` and `mypy --strict` on the bindings for
  every pull request on each CPython release, not only in the final
  verification workflow.
