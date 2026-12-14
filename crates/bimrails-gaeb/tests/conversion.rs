//! Byte preservation at XML token boundaries.
use bimrails_gaeb::Document;

#[test]
fn scoped_bindings() {
    let source = "\u{feff}<?xml version='1.0'?>\r\n\
        <g:GAEB xmlns:g='http://www.gaeb.de/GAEB_DA_XML/DA83/3.3' xmlns:o='urn:other'>
        <g:GAEBInfo><g:Version><![CDATA[3.3]]></g:Version><g:VersDate>2021-05</g:VersDate></g:GAEBInfo>
        <g:Award><g:DP>83</g:DP><!-- <VersDate>2021-05</VersDate> -->
        <o:ext xmlns:g='urn:other' value='http://www.gaeb.de/GAEB_DA_XML/DA83/3.3'>
        <g:Version>3.3</g:Version><o:VersDate>2021-05</o:VersDate></o:ext>
        </g:Award></g:GAEB>";
    let doc = Document::read(source.as_bytes());
    let forward = doc.convert("3.4").expect("X83 supported");
    let expected = source
        .replacen("DA83/3.3", "DA83/3.4", 1)
        .replace("CDATA[3.3]", "CDATA[3.4]")
        .replacen("2021-05", "2026-09", 1);
    assert_eq!(forward.document.as_bytes(), expected.as_bytes());
    let reverse = forward.document.convert("3.3").expect("return to 3.3");
    assert_eq!(reverse.document.as_bytes(), doc.as_bytes());
}

#[test]
fn explicit_release_for_quantity_determination() {
    let source = r#"<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA31/3.3">
    <GAEBInfo><Version>3.3</Version><VersDate>2021-05</VersDate></GAEBInfo>
    <QtyDeterm><DP>31</DP></QtyDeterm></GAEB>"#;
    let doc = Document::read(source.as_bytes());
    let forward = doc.convert("3.3").expect("2023 edition");
    assert_eq!(
        forward.document.as_bytes(),
        source.replace("2021-05", "2023-01").as_bytes()
    );
    let back = forward
        .document
        .convert_release("3.3", "2021-05")
        .expect("2021 edition");
    assert_eq!(back.document.as_bytes(), doc.as_bytes());
    assert!(doc.convert_release("3.3", "2013-10").is_err());
}
