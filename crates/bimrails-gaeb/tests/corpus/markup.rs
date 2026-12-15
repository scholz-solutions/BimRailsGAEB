use bimrails_gaeb::{BidData, Bidder, Decimal, Document, IssueData, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn prepare(request: &Document, terms: &str) -> Result<Document, Box<dyn Error>> {
    let mut data = BidData {
        bidder: Some(Bidder {
            name: "Test".into(),
            street: "Weg 1".into(),
            postal_code: "01234".into(),
            city: "Ort".into(),
        }),
        ..BidData::default()
    };
    for line in terms.lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        let &[id, field, rate, _, _] = fields.as_slice() else {
            return Err("invalid markup reference".into());
        };
        let values = match field {
            "UP" => &mut data.prices,
            "Markup" => &mut data.markups,
            _ => return Err("invalid rate".into()),
        };
        values.insert(id.to_owned(), Decimal::parse(rate).ok_or("amount")?);
    }
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let result = request.prepare_bid(&issue, &data)?;
    assert_eq!(result.open, []);
    Ok(result.document)
}

fn compare_amounts(answer: &Document, result: &Document, key: &str) {
    for name in ["UP", "ITMarkup", "Markup", "IT", "Total"] {
        let values = |doc: &Document| {
            doc.decimals()
                .iter()
                .filter(|f| f.name == name)
                .map(|f| f.number.value().clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(values(answer), values(result), "{key} {name}");
    }
}

fn wrong_amounts(path: &Path, request: &Document, schema: &Schema) -> Result<(), Box<dyn Error>> {
    let wrong = Document::read(&fs::read(path.with_extension("wrong.X84"))?);
    assert_eq!(schema.validate(&wrong), []);
    let expected = fs::read_to_string(path.with_extension("issues"))?;
    let found = request.check_bid(&wrong)?;
    let actual = found
        .iter()
        .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
        .collect::<Vec<_>>();
    assert_eq!(
        actual,
        expected.lines().collect::<Vec<_>>(),
        "{}",
        path.display()
    );
    Ok(())
}

fn taxes(out: &Path, schemas: &HashMap<&str, Schema>) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(out.join("tax.tsv"))?;
    assert_eq!(cases.lines().count(), 50);
    for line in cases.lines() {
        let row: Vec<_> = line.split('\t').collect();
        let &[xsd, path, point] = row.as_slice() else {
            return Err("invalid VAT case".into());
        };
        let doc = Document::read(&fs::read(path)?);
        assert_eq!(doc.diagnostics(), []);
        assert_eq!(schemas[xsd].validate(&doc), [], "{path}");
        let expected = point
            .split(',')
            .filter(|p| *p != "-")
            .map(|p| format!("markup.vat@{p}"));
        let issues = doc.check_rules()?;
        let actual = issues
            .iter()
            .map(|d| format!("{}@{}:{}", d.code, d.line, d.column));
        assert!(actual.eq(expected), "{path}: {issues:?}");
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let out = root.join("markup");
    let cases = fs::read_to_string(out.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 30);
    let mut schemas = HashMap::new();
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[key, v, x, y, z] = fields.as_slice() else {
            return Err("invalid markup case".into());
        };
        let path = out.join(key);
        let terms = fs::read_to_string(path.with_extension("terms"))?;
        let request = Document::read(&fs::read(path.with_extension("X83"))?);
        let answer = Document::read(&fs::read(path.with_extension("X84"))?);
        let order = Document::read(&fs::read(path.with_extension("X86"))?);
        let result = prepare(&request, &terms)?;
        assert!(result.as_bytes() == fs::read(path.with_extension("bid.X84"))?);
        for (doc, schema, phase) in [
            (&request, x, "83"),
            (&answer, y, "84"),
            (&result, y, "84"),
            (&order, z, "86"),
        ] {
            let profile = doc.profile().ok_or("unidentified")?;
            assert_eq!((profile.version, profile.phase), (v, phase));
            assert_eq!(doc.diagnostics(), []);
            assert_eq!(doc.check_rules()?, []);
            let compiled = match schemas.entry(schema) {
                Entry::Occupied(hit) => hit.into_mut(),
                Entry::Vacant(vacant) => vacant.insert(Schema::compile(schema)?),
            };
            assert_eq!(compiled.validate(doc), [], "{key}");
        }
        for offer in [&answer, &result] {
            assert_eq!(request.check_bid(offer)?, []);
        }
        wrong_amounts(&path, &request, &schemas[y])?;
        compare_amounts(&answer, &result, key);
        let rows = request.compare_bids(&[&answer, &result])?;
        let table = fs::read_to_string(path.with_extension("tsv"))?;
        for column in 0..2 {
            super::bids::table(&rows, &table, column)?;
        }
        let totals = order.bill_totals()?;
        assert_eq!(totals.len(), 1);
        let amount = terms.split('\t').next().ok_or("sum")?;
        assert_eq!(totals[0].net, Some(amount.parse()?));
    }
    taxes(&out, &schemas)
}
