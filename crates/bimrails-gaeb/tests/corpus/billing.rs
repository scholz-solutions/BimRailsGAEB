use bimrails_gaeb::{Decimal, Derivation, Document, IssueData, Schema};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

const ISSUE: IssueData<'static> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};

fn reject(
    source: &Document,
    phase: &str,
    details: &Document,
    quantities: &BTreeMap<String, Decimal>,
    case: &Path,
) -> Result<(), Box<dyn Error>> {
    let mut ids = vec!["unknown", "section_1"];
    if case.to_string_lossy().ends_with("approved") {
        ids.extend(["position_1_0", "position_1_1"]);
    }
    for id in ids {
        let mut wrong = quantities.clone();
        wrong.insert(id.into(), Decimal::parse("1").ok_or("invalid quantity")?);
        assert!(
            source
                .prepare_invoice(phase, &ISSUE, &wrong, Some(details))
                .is_err()
        );
    }
    let complete = Document::read(&fs::read(case.join("expected.xml"))?);
    for invalid in [source, &complete] {
        assert!(
            source
                .prepare_invoice(phase, &ISSUE, quantities, Some(invalid))
                .is_err()
        );
    }
    Ok(())
}

fn outstanding(result: &Derivation) -> usize {
    result
        .open
        .iter()
        .filter(|d| d.code == "phase.quantity")
        .count()
}

fn outputs(case: &Path, source: &Document, phase: &str) -> Result<[Document; 3], Box<dyn Error>> {
    let raw = fs::read(case.join("details.xml"))?;
    let header = Document::read(&raw);
    let mut quantities = BTreeMap::new();
    let rows = fs::read_to_string(case.join("amounts.tsv"))?;
    let mut first = None;
    for line in rows.lines() {
        let (key, value) = line.split_once('\t').ok_or("invalid quantity row")?;
        first.get_or_insert(key);
        quantities.insert(
            key.to_owned(),
            Decimal::parse(value).ok_or("invalid quantity")?,
        );
    }
    let result = source.prepare_invoice(phase, &ISSUE, &quantities, Some(&header))?;
    assert_eq!(result.open, []);
    assert_eq!(source.check_rules()?, []);
    assert_eq!(source.check_invoice(&result.document)?, []);
    assert_eq!(result.document.check_rules()?, []);
    let empty = source.derive(phase, &ISSUE)?;
    assert_eq!(outstanding(&empty), quantities.len());
    reject(source, phase, &header, &quantities, case)?;
    let id = first.ok_or("empty case")?;
    quantities.insert(
        id.into(),
        Decimal::parse("0.0001").ok_or("invalid quantity")?,
    );
    assert!(
        source
            .prepare_invoice(phase, &ISSUE, &quantities, Some(&header))
            .is_err()
    );
    quantities.remove(id);
    let pending = source.prepare_invoice(phase, &ISSUE, &quantities, Some(&header))?;
    assert_eq!(outstanding(&pending), 1);
    assert!(header.as_bytes() == raw);
    Ok([result.document, pending.document, empty.document])
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("billing/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 15);
    let mut schemas = HashMap::new();
    for row in cases.lines() {
        let [x, y, version, phase, dir, partial, empty]: [&str; 7] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid billing case")?;
        let case = Path::new(dir);
        for xsd in [x, y] {
            if let Entry::Vacant(slot) = schemas.entry(xsd) {
                slot.insert(Schema::compile(xsd)?);
            }
        }
        let raw = fs::read(case.join("source.X86"))?;
        let source = Document::read(&raw);
        assert_eq!(schemas[x].validate(&source), []);
        let docs = outputs(case, &source, phase)?;
        let files = [
            ("full.xml", "1"),
            ("partial.xml", partial),
            ("empty.xml", empty),
        ];
        for ((filename, valid), doc) in files.into_iter().zip(docs) {
            let profile = doc.profile().ok_or("missing profile")?;
            assert_eq!((profile.version, profile.phase), (version, phase));
            assert_eq!(schemas[y].validate(&doc).is_empty(), valid == "1");
            assert!(doc.to_bytes().as_ref() == fs::read(case.join(filename))?);
        }
        assert!(source.as_bytes() == raw);
    }
    Ok(())
}
