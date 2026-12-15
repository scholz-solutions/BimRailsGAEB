//! Public API checks driven by the independently validated manifest.
#[path = "corpus/alternative_awards.rs"]
mod alternative_awards;
#[path = "corpus/alternatives.rs"]
mod alternatives;
#[path = "corpus/award_pairs.rs"]
mod award_pairs;
#[path = "corpus/awards.rs"]
mod awards;
#[path = "corpus/bid_comments.rs"]
mod bid_comments;
#[path = "corpus/bid_discounts.rs"]
mod bid_discounts;
#[path = "corpus/bid_headers.rs"]
mod bid_headers;
#[path = "corpus/bid_intent.rs"]
mod bid_intent;
#[path = "corpus/bids.rs"]
mod bids;
#[path = "corpus/bill_numbering.rs"]
mod bill_numbering;
#[path = "corpus/bill_summary.rs"]
mod bill_summary;
#[path = "corpus/billing.rs"]
mod billing;
#[path = "corpus/bvbs_ava.rs"]
mod bvbs_ava;
#[path = "corpus/bvbs_import.rs"]
mod bvbs_import;
#[path = "corpus/bvbs_offer.rs"]
mod bvbs_offer;
#[path = "corpus/bvbs_tender.rs"]
mod bvbs_tender;
#[path = "corpus/bvbs_text.rs"]
mod bvbs_text;
#[path = "corpus/calculations.rs"]
mod calculations;
#[path = "corpus/complement_keys.rs"]
mod complement_keys;
#[path = "corpus/components.rs"]
mod components;
#[path = "corpus/confirmation.rs"]
mod confirmation;
#[path = "corpus/conversion.rs"]
mod conversion;
#[path = "corpus/conversion_headers.rs"]
mod conversion_headers;
#[path = "corpus/cost_approaches.rs"]
mod cost_approaches;
#[path = "corpus/difference_awards.rs"]
mod difference_awards;
#[path = "corpus/differences.rs"]
mod differences;
#[path = "corpus/embedded.rs"]
mod embedded;
#[path = "corpus/encoding.rs"]
mod encoding;
#[path = "corpus/encoding_edits.rs"]
mod encoding_edits;
#[path = "corpus/estimates.rs"]
mod estimates;
#[path = "corpus/extraction.rs"]
mod extraction;
#[path = "corpus/fuzz.rs"]
mod fuzz;
#[path = "corpus/handles.rs"]
mod handles;
#[path = "corpus/inquiry.rs"]
mod inquiry;
#[path = "corpus/invoice_lump.rs"]
mod invoice_lump;
#[path = "corpus/invoice_markup.rs"]
mod invoice_markup;
#[path = "corpus/invoice_totals.rs"]
mod invoice_totals;
#[path = "corpus/invoices.rs"]
mod invoices;
#[path = "corpus/item_digits.rs"]
mod item_digits;
#[path = "corpus/lot_edits.rs"]
mod lot_edits;
#[path = "corpus/markup.rs"]
mod markup;
#[path = "corpus/markup_changes.rs"]
mod markup_changes;
#[path = "corpus/measurements.rs"]
mod measurements;
#[path = "corpus/moving.rs"]
mod moving;
#[path = "corpus/order_reply.rs"]
mod order_reply;
#[path = "corpus/order_rules.rs"]
mod order_rules;
#[path = "corpus/orders.rs"]
mod orders;
#[path = "corpus/preparation.rs"]
mod preparation;
#[path = "corpus/price_breakdown.rs"]
mod price_breakdown;
#[path = "corpus/purchase.rs"]
mod purchase;
#[path = "corpus/purchase_calls.rs"]
mod purchase_calls;
#[path = "corpus/reb_editions.rs"]
mod reb_editions;
#[path = "corpus/reconcile.rs"]
mod reconcile;
#[path = "corpus/relations.rs"]
mod relations;
#[path = "corpus/remark_answers.rs"]
mod remark_answers;
#[path = "corpus/renumber.rs"]
mod renumber;
#[path = "corpus/section_bids.rs"]
mod section_bids;
#[path = "corpus/sequences.rs"]
mod sequences;
#[path = "corpus/sub_alternatives.rs"]
mod sub_alternatives;
#[path = "corpus/sub_offers.rs"]
mod sub_offers;
#[path = "corpus/sub_texts.rs"]
mod sub_texts;
#[path = "corpus/subnumbers.rs"]
mod subnumbers;
#[path = "corpus/supplement_awards.rs"]
mod supplement_awards;
#[path = "corpus/supplements.rs"]
mod supplements;
#[path = "corpus/sustainability.rs"]
mod sustainability;
#[path = "corpus/tender.rs"]
mod tender;
#[path = "corpus/time_bid.rs"]
mod time_bid;
#[path = "corpus/time_contract.rs"]
mod time_contract;
#[path = "corpus/tree_edits.rs"]
mod tree_edits;
#[path = "corpus/type_probes.rs"]
mod type_probes;
use bimrails_gaeb::{Document, Schema};
use std::fs;

#[test]
#[ignore = "requires verification/check.py and external GAEB/BVBS archives"]
fn conformance() {
    let path = std::env::var("GAEB_CASES").expect("GAEB_CASES");
    let path = std::path::Path::new(&path);
    let manifest = fs::read_to_string(path).expect("case manifest");
    assert_ne!(manifest, "");
    check_rates().expect("VAT references");
    let mut previous = "";
    let mut compiled = None;
    for (index, line) in manifest.lines().enumerate() {
        let row: Vec<_> = line.split('\t').collect();
        let &[xsd, file, version, phase, family, kind, verdict] = row.as_slice() else {
            panic!("bad manifest row {line}")
        };
        if xsd != previous {
            compiled = Some(Schema::compile(xsd).expect("compile XSD"));
            previous = xsd;
        }
        let bytes = fs::read(file).expect("instance");
        let doc = Document::read(&bytes);
        verify_round_trip(&doc, &bytes, file);
        if matches!(
            kind,
            "utf8"
                | "entity"
                | "truncated"
                | "dp-space"
                | "duplicate-release"
                | "release"
                | "duplicate-dp"
                | "nested-dp"
                | "duplicate-header"
                | "missing-header"
                | "phase"
                | "catalogue-dp"
                | "namespace"
                | "version"
                | "multiple"
        ) {
            assert!(!doc.diagnostics().is_empty(), "{file}");
            assert!(doc.profile().is_none(), "{file}");
        } else {
            check_business(&doc, kind, phase, path, index).expect("business reference");
            assert!(
                doc.diagnostics().is_empty(),
                "{file}: {:?}",
                doc.diagnostics()
            );
            let id = doc.profile().expect("identified");
            assert!(bimrails_gaeb::profiles().contains(&id));
            assert_eq!(
                (id.version, id.phase, id.family),
                (version, phase, family),
                "{file}"
            );
        }
        let errors = compiled.as_ref().expect("compiled schema").validate(&doc);
        if verdict == "True" {
            let reference = path
                .with_file_name("cases.tsv.data")
                .join("decimals")
                .join(format!("{index}.tsv"));
            let expected = fs::read_to_string(reference).expect("XSD decimal oracle");
            verify_decimals(&doc, &expected, file).expect("decimal reference");
        }
        verify_locations(kind, &bytes, &errors).expect("generated source");
        verify_lexical(kind, path, index, &errors).expect("System.Xml locations");
        assert_eq!(
            errors.is_empty(),
            verdict == "True",
            "{file}: {:?}",
            errors.first()
        );
        assert!(
            errors
                .iter()
                .all(|e| e.line > 0 && e.column > 0 && !e.code.is_empty()),
            "{file}"
        );
    }
}

macro_rules! operations {
    ($($name:ident),* $(,)?) => {
        $(
            #[test]
            #[ignore = "requires the independently validated corpus"]
            fn $name() {
                let path = std::env::var("GAEB_CASES").expect("GAEB_CASES");
                let root = std::path::Path::new(&path).parent().expect("manifest directory");
                $name::check(root).expect(stringify!($name));
            }
        )*
    };
}

operations!(
    alternative_awards,
    alternatives,
    supplement_awards,
    price_breakdown,
    complement_keys,
    award_pairs,
    item_digits,
    section_bids,
    awards,
    invoice_markup,
    bid_comments,
    bid_discounts,
    bid_intent,
    bid_headers,
    bids,
    cost_approaches,
    sub_offers,
    sub_alternatives,
    sub_texts,
    billing,
    bill_numbering,
    invoice_totals,
    bill_summary,
    bvbs_ava,
    bvbs_import,
    bvbs_offer,
    bvbs_tender,
    bvbs_text,
    calculations,
    components,
    confirmation,
    conversion_headers,
    conversion,
    difference_awards,
    differences,
    embedded,
    encoding,
    encoding_edits,
    estimates,
    extraction,
    fuzz,
    handles,
    inquiry,
    invoice_lump,
    invoices,
    lot_edits,
    markup,
    markup_changes,
    measurements,
    moving,
    order_reply,
    order_rules,
    orders,
    preparation,
    purchase_calls,
    purchase,
    reb_editions,
    reconcile,
    relations,
    renumber,
    sequences,
    remark_answers,
    subnumbers,
    sustainability,
    supplements,
    tender,
    time_bid,
    time_contract,
    tree_edits,
    type_probes,
);

fn verify_round_trip(doc: &Document, bytes: &[u8], file: &str) {
    assert!(bytes == doc.as_bytes(), "round trip {file}");
    assert!(bytes == doc.to_bytes().as_ref(), "owned round trip {file}");
}

fn verify_lexical(
    kind: &str,
    manifest: &std::path::Path,
    index: usize,
    errors: &[bimrails_gaeb::Diagnostic],
) -> Result<(), Box<dyn std::error::Error>> {
    use std::collections::BTreeSet;
    if !matches!(kind, "lexical" | "mixed-text" | "extra-attributes") {
        return Ok(());
    }
    let report = manifest
        .with_file_name("cases.tsv.data")
        .join("locations")
        .join(format!("{index}.tsv"));
    let mut expected = BTreeSet::<(usize, usize)>::new();
    for row in fs::read_to_string(report)?.lines() {
        let (line, column) = row.split_once('\t').ok_or("bad error position")?;
        expected.insert((line.parse()?, column.parse()?));
    }
    let actual = errors
        .iter()
        .map(|e| (e.line, e.column))
        .collect::<BTreeSet<_>>();
    assert_ne!(expected, BTreeSet::new());
    assert_eq!(actual, expected, "case {index}");
    Ok(())
}

fn verify_locations(
    kind: &str,
    bytes: &[u8],
    errors: &[bimrails_gaeb::Diagnostic],
) -> Result<(), &'static str> {
    for diagnostic in errors {
        let report = diagnostic.to_string();
        assert!(report.contains(diagnostic.code) && report.contains(&diagnostic.message));
    }
    if kind == "utf8" {
        let before = bytes.split(|&b| b == 0xff).next().ok_or("missing prefix")?;
        let text = std::str::from_utf8(before).map_err(|_| "invalid prefix")?;
        let line = text.split('\n').count();
        let column = text
            .rsplit('\n')
            .next()
            .ok_or("missing line")?
            .chars()
            .count()
            + 1;
        assert!(
            errors
                .iter()
                .any(|e| e.code == "xml.encoding" && (e.line, e.column) == (line, column))
        );
    }
    let tags: &[&str] = match kind {
        "invalid-id" => &["ID=\"bad id\""],
        "version" => &["<Version>"],
        "release" | "duplicate-release" => &["<VersDate>"],
        "catalogue-nested" => &[r#"<CostElement ID="part""#],
        "catalogue-no-part" => &[r#"<CostElement ID="group""#],
        "phase" | "catalogue-dp" | "dp-space" | "duplicate-dp" | "nested-dp" => &["<DP>"],
        "date" | "hint-date" => &["<Date>"],
        "hint-uri" => &["xsi:schemaLocation="],
        "hint-no-ns" => &["xsi:noNamespaceSchemaLocation="],
        "duplicate-header" => &["<GAEBInfo>"],
        "multiple" => &["<Version>", "<Date>", "<DP>"],
        _ => &[],
    };
    for tag in tags {
        let text = std::str::from_utf8(bytes).map_err(|_| "invalid UTF-8")?;
        let (prefix, _) = if kind.starts_with("duplicate-") {
            text.rsplit_once(tag)
        } else {
            text.split_once(tag)
        }
        .ok_or("missing mutated tag")?;
        let line = prefix.split('\n').count();
        let column = prefix
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            + 1;
        assert!(
            errors.iter().any(|e| (e.line, e.column) == (line, column)),
            "{tag} at {line}:{column}, got {errors:?}"
        );
    }
    Ok(())
}

fn verify_decimals(doc: &Document, expected: &str, file: &str) -> Result<(), &'static str> {
    assert_eq!(doc.decimals().len(), expected.lines().count(), "{file}");
    for (field, row) in doc.decimals().iter().zip(expected.lines()) {
        let columns: Vec<_> = row.split('\t').collect();
        let &[name, lexical, value] = columns.as_slice() else {
            panic!("oracle row {row}")
        };
        assert_eq!(field.name, name);
        assert_eq!(
            field.number.lexical(),
            lexical
                .replace("\\n", "\n")
                .replace("\\r", "\r")
                .replace("\\t", "\t")
        );
        assert_eq!(
            field.number.value(),
            &value
                .parse::<bigdecimal::BigDecimal>()
                .map_err(|_| "oracle number")?
        );
    }
    Ok(())
}

fn check_business(
    doc: &Document,
    kind: &str,
    phase: &str,
    path: &std::path::Path,
    index: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let codes = fs::read_to_string(path.with_file_name("prices").join(format!("{index}.rules")))?;
    let expected = codes.lines().collect::<Vec<_>>();
    let issues = doc.check_rules()?;
    assert_eq!(issues.iter().map(|d| d.code).collect::<Vec<_>>(), expected);
    assert!(
        issues
            .iter()
            .all(|d| d.line > 0 && d.column > 0 && d.message.contains('§'))
    );
    check_rule_locations(doc, kind, &issues)?;
    if phase == "86" && matches!(kind, "foreign" | "vat") {
        check_contract(
            doc,
            &path.with_file_name("prices").join(format!("{index}.bill")),
        )?;
    }
    if phase == "86" && matches!(kind, "foreign" | "rounding" | "lump-implicit") {
        let reference =
            fs::read_to_string(path.with_file_name("prices").join(format!("{index}.tsv")))?;
        let amounts = doc.item_amounts()?;
        assert_eq!(amounts.len(), reference.lines().count());
        for (item, row) in amounts.iter().zip(reference.lines()) {
            let (id, amount) = row.split_once('\t').ok_or("invalid price reference")?;
            assert_eq!(item.id, id);
            assert_eq!(item.total, Some(amount.parse()?));
        }
    }
    Ok(())
}

fn requirement_tag(code: &str) -> &'static str {
    match code {
        "boq.label" => "<LblBoQBkdn>",
        "ref.base-use" | "ref.use-unit" => "<RefBaseItem ",
        "award.maintenance" => "<MaintInfo",
        "award.framework" => "<MastAgrInfo",
        _ => r#"<Item ID="req""#,
    }
}

fn takeoff_tag(kind: &str) -> &'static str {
    match kind {
        "takeoff-bvbs" => "<BVBS:Explanation>Äusnahme",
        "takeoff-method" => "<BoQInfo>",
        "takeoff-name" => "<Name>",
        "takeoff-data" | "takeoff-bits" | "takeoff-pad-bits" | "takeoff-padding" => "<Data>",
        "takeoff-address" | "takeoff-duplicate" => "<QTakeoff ",
        _ => "<q:Explanation ",
    }
}

fn text_tag(code: &str) -> &'static str {
    match code {
        "oz.leading-zero" => "<BoQCtgy ",
        "text.outline" | "text.short" => "<OutlTxt>",
        "text.short-bidder" => r#"<TextComplement MarkLbl="2""#,
        "text.label" => r#"<TextComplement MarkLbl="+01""#,
        _ => "<DetailTxt>",
    }
}

fn has_reference_location(kind: &str) -> bool {
    kind == "wrong-discount"
        || [
            "oz-",
            "category-",
            "position-",
            "req-",
            "markup-",
            "takeoff-",
            "text-",
        ]
        .iter()
        .any(|prefix| kind.starts_with(prefix))
}

fn reference_tag(kind: &str, code: &str) -> &'static str {
    if kind == "wrong-discount" {
        "<TotAfterDisc>"
    } else if kind.starts_with("takeoff-") {
        takeoff_tag(kind)
    } else if kind.starts_with("text-") {
        text_tag(code)
    } else if code == "oz.category-duplicate" {
        r#"<BoQCtgy ID="ozGroup""#
    } else if kind.starts_with("category-") {
        "<BoQCtgy "
    } else if kind.starts_with("markup-") {
        r#"<MarkupItem ID="surcharge""#
    } else if kind.starts_with("req-") {
        requirement_tag(code)
    } else if kind.starts_with("position-") {
        r#"<Item ID="ozTest""#
    } else {
        "<BoQInfo>"
    }
}

fn check_rule_locations(
    doc: &Document,
    kind: &str,
    issues: &[bimrails_gaeb::Diagnostic],
) -> Result<(), Box<dyn std::error::Error>> {
    if has_reference_location(kind) && !issues.is_empty() {
        let xml = std::str::from_utf8(doc.as_bytes())?;
        let mut categories = xml.match_indices("<BoQCtgy ");
        for issue in issues {
            let tag = if kind == "takeoff-bvbs" && issue.code == "oz.leading-zero" {
                let (offset, _) = categories.next().ok_or("missing padded group")?;
                let (start, _) = xml[offset..].split_once('>').ok_or("missing close")?;
                assert!(start.contains("RNoPart=\"0"));
                start
            } else {
                reference_tag(kind, issue.code)
            };
            let (prefix, _) = if matches!(kind, "takeoff-duplicate" | "takeoff-name") {
                xml.rsplit_once(tag)
            } else {
                xml.split_once(tag)
            }
            .ok_or("missing rule tag")?;
            let expected = (
                prefix.split('\n').count(),
                prefix
                    .rsplit('\n')
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .count()
                    + 1,
            );
            assert_eq!((issue.line, issue.column), expected);
        }
    }
    Ok(())
}

fn check_contract(
    doc: &Document,
    path: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let reference = fs::read_to_string(path)?;
    let fields = reference.split('\t').collect::<Vec<_>>();
    let &[id, net, gross] = fields.as_slice() else {
        return Err("invalid contract reference".into());
    };
    let totals = doc.bill_totals()?;
    let [total] = totals.as_slice() else {
        return Err("expected one bill".into());
    };
    assert_eq!(total.id, id);
    assert_eq!(total.net, Some(net.parse()?));
    assert_eq!(
        total.gross,
        if gross == "-" {
            None
        } else {
            Some(gross.parse()?)
        }
    );
    Ok(())
}

fn check_rates() -> Result<(), Box<dyn std::error::Error>> {
    use bimrails_gaeb::{Decimal, line_amounts};
    let rows = include_str!("../../../verification/rounding.tsv");
    assert_eq!(rows.lines().count(), 24);
    for row in rows.lines() {
        let values = row
            .split('\t')
            .map(Decimal::parse)
            .collect::<Option<Vec<_>>>()
            .ok_or("invalid price")?;
        let [qty, price, rate, before, discount, after] = values.as_slice() else {
            return Err("invalid price row".into());
        };
        let actual = line_amounts(qty, price, Some(rate));
        assert_eq!(&actual.before_discount, before.value(), "{row}");
        assert_eq!(&actual.discount, discount.value(), "{row}");
        assert_eq!(&actual.after_discount, after.value(), "{row}");
    }
    Ok(())
}
