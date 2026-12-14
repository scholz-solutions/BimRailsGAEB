//! Public reader regression tests, independent of external archives.
use bimrails_gaeb::{Decimal, Document};

#[test]
fn no_dtd_expansion() {
    for data in [
        "<!DOCTYPE GAEB><GAEB/>",
        "<!DOCTYPE GAEB SYSTEM 'https://example.invalid/test'><GAEB/>",
        "<!DOCTYPE GAEB [<!ENTITY x 'value'>]><GAEB>&x;</GAEB>",
        "<GAEB>&undefined;</GAEB>",
    ] {
        let doc = Document::read(data.as_bytes());
        assert_eq!(doc.diagnostics()[0].code, "xml.syntax");
        assert_eq!(doc.as_bytes(), data.as_bytes());
    }
}

#[test]
fn decimals_preserve_lexical_form() {
    for s in [
        "+000.0100",
        "1.",
        ".50",
        "-0.00",
        " -000.123456789012345678901234567890123456 ",
    ] {
        let amount = Decimal::parse(s).expect("decimal");
        assert_eq!(amount.lexical(), s);
    }
    let one = Decimal::parse("+001.000").expect("one");
    assert_eq!(one.value(), &bigdecimal::BigDecimal::from(1));
    for s in [
        "NaN", "Inf", "1e10", ".", "1,5", "1_000", "++1", "--2", "1.1.1", "1 2",
    ] {
        assert!(Decimal::parse(s).is_none());
    }
}

#[test]
fn namespace_and_structural_context_matter() {
    let source = br#"<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA83/3.3" xmlns:f="urn:vendor">
        <GAEBInfo><Version>3.3</Version></GAEBInfo>
        <Award><f:DP>84</f:DP><DP>8<!-- fragment -->3</DP>
        <UP>+000.100</UP><f:Qty>9</f:Qty></Award></GAEB>"#;
    let doc = Document::read(source);
    assert_eq!(doc.profile().expect("phase").phase, "83");
    assert_eq!(doc.decimals().len(), 1);
    assert_eq!(doc.decimals()[0].number.lexical(), "+000.100");
    for i in 0..source.len() {
        let mut bytes = source.to_vec();
        bytes[i] ^= 0xff;
        let corrupt = Document::read(&bytes);
        assert!(corrupt.profile().is_none());
        assert_eq!(corrupt.as_bytes(), bytes);
    }
}
