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

#[test]
fn large_descriptions_keep_xml_boundaries() {
    let source = format!(
        r#"<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA83/3.3">
        <GAEBInfo><Version>3.3</Version></GAEBInfo><PrjInfo><NamePrj>Test</NamePrj></PrjInfo>
        <Award><DP>83</DP><BoQ><BoQInfo><Name>Test</Name></BoQInfo><BoQBody><Itemlist>
        <Item RNoPart="1"><Description><p>{0}</p></Description></Item>
        <Item RNoPart="2"><Description><p>{0}</p></Description></Item>
        <Item RNoPart="3"><Description><p>{0}</p></Description></Item>
        <Item RNoPart="4"><Description><p>{0}</p></Description></Item>
        <Item RNoPart="5"><Description><p>{0}</p></Description></Item>
        <Item RNoPart="6"><Description><p>{0}</p></Description></Item>
        <Item RNoPart="7"><Qty>+2.000</Qty></Item>
        </Itemlist></BoQBody></BoQ></Award></GAEB>"#,
        "Größe\n".repeat(12_000)
    );
    for insert in ["", "<!-- <Description> -->", "<![CDATA[</Description>]]>"] {
        let xml = source.replacen("<p>", &format!("<p>{insert}"), 1);
        let doc = Document::read(xml.as_bytes());
        assert_eq!(doc.as_bytes(), xml.as_bytes());
        assert_eq!(doc.decimals().len(), 1);
        assert!(xml[doc.decimals()[0].offset..].starts_with("<Qty>+2.000</Qty>"));
    }
    for end in [source.find("</p>"), source.rfind("</p>")] {
        let end = end.expect("description");
        let mut xml = source.clone();
        xml.insert_str(end, "<Qty>1.200</Qty>");
        let doc = Document::read(xml.as_bytes());
        assert_eq!(doc.decimals()[0].number.lexical(), "1.200");
        for invalid in [
            "&missing;</p>",
            "]]></p>",
            "\u{1}</p>",
            "\u{fffe}</p>",
            "</q>",
            "</span>",
            "<!DOCTYPE p>",
        ] {
            let mut xml = source.clone();
            xml.replace_range(end..end + 4, invalid);
            let doc = Document::read(xml.as_bytes());
            assert_eq!(doc.diagnostics()[0].code, "xml.syntax");
        }
    }
}
