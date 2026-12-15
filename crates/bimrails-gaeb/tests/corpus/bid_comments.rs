use bimrails_gaeb::{
    AlternativeData, BidData, Derivation, Diagnostic, Document, IssueData, Schema,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn offer(doc: &Document, phase: &str, bid: BidData) -> Result<Derivation, Diagnostic> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    if phase == "84" {
        return doc.prepare_bid(&issue, &bid);
    }
    let statuses = bid
        .prices
        .keys()
        .map(|id| (id.clone(), "Modified".into()))
        .collect();
    doc.prepare_alternative(
        &issue,
        &AlternativeData {
            bid,
            statuses,
            permitted: true,
            reference_name: None,
        },
    )
}

fn reject(doc: &Document, mode: &str, key: &str, bid: &BidData) -> Result<(), Box<dyn Error>> {
    let mut invalid = bid.clone();
    if mode == "markup" {
        invalid = BidData::default();
        invalid.comments.insert(key.into(), vec!["Text".into()]);
    } else if mode == "Yes" {
        invalid.comments = [("unknown".into(), vec!["Text".into()])].into();
    }
    for phase in ["84", "85"] {
        let err = offer(doc, phase, invalid.clone())
            .err()
            .ok_or("accepted forbidden comment")?;
        assert_eq!(err.code, "phase.comment", "{phase} {mode}");
        if mode == "Yes" {
            let mut bad = bid.clone();
            bad.comments = [("position_1_0".into(), vec!["A\u{1}B".into()])].into();
            let err = offer(doc, phase, bad)
                .err()
                .ok_or("accepted XML control character")?;
            assert!(matches!(
                err.code,
                "xml.syntax" | "xml.encoding" | "phase.comment"
            ));
        }
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let mut bid =
        super::preparation::reference(&fs::read_to_string(root.join("preparation/data.tsv"))?)?;
    bid.comments = [
        (
            "position_1_0".into(),
            vec![
                "Entwässerung < 5 % & größer".into(),
                "Öffnung\nMaß prüfen".into(),
            ],
        ),
        (
            "position_1_10".into(),
            vec!["Tür > 2 m, \"Süd\" & 'West'\r\nStückpreis".into()],
        ),
    ]
    .into();
    let cases = fs::read_to_string(root.join("bid_comments/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 26);
    let mut schemas = HashMap::new();
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, file, version, phase, mode, source, key] = fields.as_slice() else {
            return Err("invalid bidder comment manifest".into());
        };
        if let Entry::Vacant(entry) = schemas.entry(xsd) {
            entry.insert(Schema::compile(xsd)?);
        }
        let raw = fs::read(file)?;
        let doc = Document::read(&raw);
        assert!(schemas[xsd].validate(&doc).is_empty(), "{file}");
        let id = doc.profile().ok_or("missing profile")?;
        assert_eq!((id.version, id.phase), (version, phase));
        if mode == "reply" {
            let bytes = fs::read(source)?;
            let request = Document::read(&bytes);
            let result = offer(&request, phase, bid.clone())?;
            assert!(result.open.is_empty(), "{file}: {:?}", result.open);
            assert!(result.document.as_bytes() == raw, "{file}");
            let issues = if phase == "84" {
                request.check_bid(&result.document)?
            } else {
                request.check_alternative(&result.document)?
            };
            assert_eq!(issues, [], "{file}");
            assert!(request.as_bytes() == bytes);
        } else {
            reject(&doc, mode, key, &bid)?;
        }
        assert!(doc.as_bytes() == raw);
    }
    Ok(())
}
