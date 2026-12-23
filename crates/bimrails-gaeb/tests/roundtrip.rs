//! Documents survive reading and writing in all versions, and the rules of the
//! versions and phases hold. The documents are written for these tests.

#![allow(clippy::unwrap_used, reason = "helpers of the tests")]

use bimrails_gaeb::{
    Content, Document, Entry, Error, Item, TextNode, Version, read_str, write_string,
};

/// The versions with the texts of `Version` and `VersDate`.
const VERSIONS: [(&str, &str); 5] = [
    ("3.1", "2007-11"),
    ("3.1", "2009-12"),
    ("3.2", "2013-10"),
    ("3.3", "2021-05"),
    ("3.4", "2026-09"),
];

const V3_1: (&str, &str) = VERSIONS[1];
const V3_2: (&str, &str) = VERSIONS[2];
const V3_4: (&str, &str) = VERSIONS[4];

const ADDRESS: &str = "<Address><Name1>N</Name1><Street>S</Street><PCode>1</PCode>\
                       <City>C</City></Address>";
/// The project, which 3.1 needs, and the start of the award.
const PROJECT: &str = "<PrjInfo><NamePrj>P</NamePrj></PrjInfo><Award>";
const TEXT: &str = "<Description><CompleteText><DetailTxt><Text><p><span>long</span></p></Text>\
                    </DetailTxt><OutlineText><OutlTxt><TextOutlTxt><p><span>short</span></p>\
                    </TextOutlTxt></OutlTxt></OutlineText></CompleteText></Description>";

/// A document in canonical form with content for `Award` after the phase.
fn document((version, date): (&str, &str), phase: &str, award: &str) -> String {
    let namespace = if version == "3.1" {
        "200407".to_owned()
    } else {
        format!("DA{phase}/{version}")
    };
    format!(
        "<GAEB xmlns=\"http://www.gaeb.de/GAEB_DA_XML/{namespace}\"><GAEBInfo>\
         <Version>{version}</Version><VersDate>{date}</VersDate><Date>2026-01-02</Date>\
         </GAEBInfo><Award><DP>{phase}</DP>{award}</Award></GAEB>"
    )
}

/// A bill of quantities with this content of `BoQBody`.
fn bill(content: &str) -> String {
    format!(
        "<BoQ ID=\"B\"><BoQInfo><Name>B</Name><LblBoQ>Bill</LblBoQ><OutlCompl>AllTxt</OutlCompl>\
         <BoQBkdn><Type>Item</Type><Length>4</Length><Num>Yes</Num></BoQBkdn></BoQInfo>\
         <BoQBody>{content}</BoQBody></BoQ>"
    )
}

/// A bill of quantities with one item with this content.
fn item(content: &str) -> String {
    bill(&format!(
        "<Itemlist><Item ID=\"I\" RNoPart=\"1\">{content}</Item></Itemlist>"
    ))
}

/// An additional text with this content.
fn text(content: &str) -> String {
    format!("<AddText><DetailAddText>{content}</DetailAddText></AddText>")
}

#[track_caller]
fn assert_same(text: &str) -> Document {
    let document = read_str(text).unwrap();
    assert_eq!(write_string(&document).unwrap(), text);
    document
}

/// Asserts that the document can be read but not written, for this reason.
#[track_caller]
fn assert_refused(text: &str, expected: &str) {
    match write_string(&read_str(text).unwrap()) {
        Err(error @ Error::Invalid { .. }) => {
            let error = error.to_string();
            assert!(error.contains(expected), "{error}");
        }
        other => panic!("{other:?}"),
    }
}

/// The item of a document made with [`item`].
fn first_item(document: &Document) -> &Item {
    let bill = document.bill_of_quantities.as_ref().unwrap();
    match &bill.content {
        Content::Items(entries) => match &entries[0] {
            Entry::Item(item) => item,
            other => panic!("{other:?}"),
        },
        other @ Content::Categories(_) => panic!("{other:?}"),
    }
}

#[test]
fn one_model_serves_all_versions() {
    let content = format!("<Qty>1.000</Qty><QU>m2</QU>{TEXT}");
    let (first, rest) = VERSIONS.split_first().unwrap();
    let mut expected = assert_same(&document(*first, "81", &item(&content)));
    for version in rest {
        let read = assert_same(&document(*version, "81", &item(&content)));
        expected.version = read.version;
        assert_eq!(read, expected);
    }
}

#[test]
fn changing_the_version_writes_the_other_version() {
    let content = item(&format!("<Qty>1.000</Qty><QU>m2</QU>{TEXT}"));
    let mut read = read_str(&document(V3_1, "81", &content)).unwrap();
    read.version = Version::V3_4;
    assert_eq!(write_string(&read).unwrap(), document(V3_4, "81", &content));
}

#[test]
fn version_3_0_is_read_as_3_1() {
    let old = document(("3.0", ""), "81", "").replace("DA81/3.0", "200407");
    assert_eq!(read_str(&old).unwrap().version, Version::V3_1_2009);
}

#[test]
fn version_and_phase_are_needed() {
    for (text, expected) in [
        ("<GAEB/>", "missing: GAEBInfo/Version"),
        (
            "<GAEB><GAEBInfo><Version>3.4</Version></GAEBInfo></GAEB>",
            "missing: Award/DP",
        ),
        (
            "<GAEB><GAEBInfo><Version>9</Version></GAEBInfo></GAEB>",
            "invalid value: \"9\"",
        ),
        ("", "missing: root element"),
        ("<GAEB>", "missing: end tag"),
    ] {
        assert_eq!(read_str(text).unwrap_err().to_string(), expected);
    }
}

#[test]
fn broken_files_are_errors() {
    let given = document(V3_4, "81", "");
    assert!(read_str(&given).is_ok());
    let nested = "<x>".repeat(1000) + &"</x>".repeat(1000);
    for broken in [
        given.replace("</DP>", "</XX>"),
        given.replace("</DP>", "&unknown;</DP>"),
        given.replace("<DP>", "<DP a=\"1\" a=\"2\">"),
        given.replace("</DP>", &format!("</DP>{nested}")),
        format!("{given}{given}"),
        format!("text{given}"),
        format!("{given}text"),
    ] {
        assert!(read_str(&broken).is_err(), "{broken}");
    }
}

#[test]
fn other_notations_of_xml_are_written_canonically() {
    let content = "<p style=\"a\"><span>1 &lt; 2 A&amp;</span><br></br></p>";
    let expected = document(V3_4, "81", &text(content));
    let other = "<!-- c --><p style='a'><span>1 &lt; 2 &#x41;<![CDATA[&]]></span><br/></p>";
    let other = document(V3_4, "81", &text(other))
        .replace("</", "</g:")
        .replace("xmlns=", "xmlns:g=")
        .split('<')
        .map(|tag| match tag.chars().next() {
            Some(c) if c.is_alphabetic() => format!("<g:{tag}"),
            Some(_) => format!("<{tag}"),
            None => String::new(),
        })
        .collect::<String>();
    let other = format!("\u{feff}<?xml version='1.0'?>{other}");
    assert_eq!(write_string(&read_str(&other).unwrap()).unwrap(), expected);
}

#[test]
fn phases_restrict_what_is_written() {
    let price = item("<Qty>1</Qty><QU>m</QU><UP>2.000</UP><Description></Description>");
    assert_refused(
        &document(V3_4, "83", &price),
        "GAEB/Award/BoQ/BoQBody/Itemlist/Item[1]/UP: not allowed",
    );
    assert_refused(&document(V3_1, "80", ""), "Award/DP: value \"80\"");
    assert_refused(&document(VERSIONS[0], "87", ""), "Award/DP: value \"87\"");
}

#[test]
fn unit_price_components_keep_their_number() {
    let content = format!(
        "<Qty>1</Qty><QU>m</QU><UP>3.000</UP><UPComp2>1.000</UPComp2><UPComp6>2.000</UPComp6>{TEXT}"
    );
    let read = assert_same(&document(
        V3_4,
        "86",
        &format!("<OWN>{ADDRESS}</OWN><CTR>{ADDRESS}</CTR>{}", item(&content)),
    ));
    let price = first_item(&read).price.as_ref().unwrap();
    let given = price.components.iter().map(Option::is_some);
    assert_eq!(
        given.collect::<Vec<_>>(),
        [false, true, false, false, false, true]
    );
}

#[test]
fn shared_types_take_the_names_of_their_place() {
    assert_same(&document(
        V3_4,
        "81",
        &format!(
            "<OWN>{ADDRESS}<AcctRecNo>1</AcctRecNo></OWN>\
             <Requester><RequestIDNo>2</RequestIDNo></Requester>\
             <CTR>{ADDRESS}<AcctsPayNo>3</AcctsPayNo></CTR>\
             <CnstSite><CnstSiteIDNo>4</CnstSiteIDNo></CnstSite>\
             <NotifSite><NotifSiteIDNo>5</NotifSiteIDNo></NotifSite>{}",
            bill(&format!(
                "<BoQCtgy ID=\"C\" RNoPart=\"1\"><LblTx></LblTx><ALNBGroupNo>1</ALNBGroupNo>\
                 <ALNBSerNo>0</ALNBSerNo><BoQBody><Itemlist><Item ID=\"I\" RNoPart=\"1\">\
                 <ALNGroupNo>1</ALNGroupNo><ALNSerNo>1</ALNSerNo>\
                 <UPFrom>1</UPFrom><UPTo>3</UPTo><UPWgAvg>2</UPWgAvg>{TEXT}</Item></Itemlist>\
                 </BoQBody></BoQCtgy>"
            ))
        ),
    ));
}

#[test]
fn fields_of_other_places_are_refused() {
    let mut read = read_str(&document(V3_4, "81", &format!("<OWN>{ADDRESS}</OWN>"))).unwrap();
    read.owner.as_mut().unwrap().bidder_number = Some("1".to_owned());
    let error = write_string(&read).unwrap_err().to_string();
    assert!(
        error.starts_with("GAEB/Award/OWN/BidderNo: not available"),
        "{error}"
    );
}

#[test]
fn repeated_groups_stay_together() {
    let site = "<CnstSite><CnstSiteIDNo>1</CnstSiteIDNo></CnstSite>";
    let notify = "<NotifSite></NotifSite>";
    let read = assert_same(&document(V3_4, "81", &[site, site, notify, site].concat()));
    let notified = read.sites.iter().map(|s| s.notification.is_some());
    assert_eq!(notified.collect::<Vec<_>>(), [false, true, false]);

    let change = "<WgChange><LblRefWage>W</LblRefWage>\
                  <RefItem IDRef=\"I\"></RefItem><RefBoQ IDRef=\"B\"></RefBoQ>\
                  <WgChangeRate>0.5</WgChangeRate><RefItem IDRef=\"I\"></RefItem>\
                  <WgChangeRate>0.6</WgChangeRate></WgChange>";
    let read = assert_same(&document(V3_4, "81", &(item(TEXT) + change)));
    let parts = read.wage_change.unwrap().groups;
    assert_eq!(
        parts.iter().map(|g| g.parts.len()).collect::<Vec<_>>(),
        [2, 1]
    );
}

#[test]
fn references_need_their_target() {
    let source = "<RefDescr>Ref</RefDescr><RefRNo IDRef=\"X\"></RefRNo>";
    assert_refused(
        &document(V3_4, "81", &item(source)),
        "reference \"X\" to no ID",
    );
    let twice = "<BoQCtgy ID=\"B\" RNoPart=\"1\"><LblTx></LblTx></BoQCtgy>";
    assert_refused(
        &document(V3_4, "81", &bill(twice)),
        "ID \"B\" is used twice",
    );
}

#[test]
fn content_is_a_list_of_categories_or_of_items() {
    for content in ["", "<Itemlist></Itemlist>"] {
        assert_same(&document(V3_4, "81", &bill(content)));
    }
    let category = "<BoQCtgy ID=\"C\" RNoPart=\"1\"><LblTx></LblTx></BoQCtgy>";
    let mixed = bill(&format!("{category}<Itemlist></Itemlist>"));
    assert_refused(
        &document(V3_4, "81", &mixed),
        "Itemlist/BoQCtgy[1]: not available",
    );
}

#[test]
fn an_outline_alone_has_no_complete_text() {
    let outline = "<Description><OutlineText><OutlTSA>Yes</OutlTSA><OutlTxt><TextOutlTxt>\
                   <p><span>short</span></p></TextOutlTxt></OutlTxt></OutlineText></Description>";
    assert_same(&document(V3_4, "81", &item(outline)));
    let neither = item("<Qty>1</Qty><QU>m</QU><Description></Description>");
    assert_refused(&document(V3_4, "83", &neither), "missing, or");
}

#[test]
fn white_space_between_words_is_kept() {
    let words = "<p><span style=\"a\">one</span><span style=\"b\"> </span><span>two</span></p>";
    assert_same(&document(V3_4, "81", &text(words)));
}

#[test]
fn text_without_span_is_read_as_span() {
    let read = |content| {
        let read = read_str(&document(V3_4, "81", &text(content))).unwrap();
        write_string(&read).unwrap()
    };
    for (given, expected) in [
        ("bare", "<span>bare</span>"),
        ("<p>\n  bare\n</p>", "<p><span>bare</span></p>"),
        (
            "<p>one <span>two</span> three</p>",
            "<p><span>one </span><span>two</span><span> three</span></p>",
        ),
    ] {
        assert_eq!(read(given), document(V3_4, "81", &text(expected)));
    }
}

#[test]
fn texts_allow_what_their_version_and_place_allow() {
    let nested_3_1 = "<ul><li><span>1</span></li><ul><li></li></ul></ul>";
    let nested_3_2 = "<ul><li><span>1</span><ul><li></li></ul></li></ul>";
    let cell = "<table><tr><th><p><image Type=\"image/png\"></image></p></th>\
                <td colspan=\"2\"><table><tr><td></td></tr></table></td></tr></table>";
    for (version, content, allowed) in [
        (V3_1, nested_3_1, true),
        (V3_2, nested_3_1, false),
        (V3_1, nested_3_2, false),
        (V3_2, nested_3_2, true),
        (V3_2, "<ul></ul>", false),
        (V3_1, "<ul></ul>", true),
        (V3_4, "<ol start=\"2\"><li></li></ol>", true),
        (V3_4, "<ul start=\"2\"><li></li></ul>", false),
        (V3_4, cell, true),
        (V3_4, "<p><p></p></p>", false),
        (
            V3_4,
            "<table><tr><th colspan=\"2\"></th></tr></table>",
            false,
        ),
        (
            V3_4,
            "<TextComplement Kind=\"Owner\" MarkLbl=\"1\"><ComplBody></ComplBody></TextComplement>",
            false,
        ),
    ] {
        let given =
            document(version, "81", &(text(content) + &bill(""))).replace("<Award>", PROJECT);
        if allowed {
            assert_same(&given);
        } else {
            assert_refused(&given, "");
        }
    }
    let list = format!(
        "<Requester>{ADDRESS}<AddText><OutlineAddText><ul></ul></OutlineAddText>\
                        <DetailAddText></DetailAddText></AddText></Requester>"
    );
    assert_refused(&document(V3_1, "81", &list), "OutlineAddText/ul[1]");
}

#[test]
fn a_bid_keeps_only_the_text_complements() {
    let bid = |content| {
        let bill = item(&format!(
            "<Description><CompleteText><DetailTxt><Text>{content}</Text></DetailTxt>\
             </CompleteText></Description>"
        ));
        let bill = bill
            .replace("<LblBoQ>Bill</LblBoQ><OutlCompl>AllTxt</OutlCompl>", "")
            .replace(
                "</BoQBkdn>",
                "</BoQBkdn><Totals><Total>1.00</Total></Totals>",
            );
        document(V3_4, "84", &format!("<CTR>{ADDRESS}</CTR>{bill}"))
    };
    let complement = "<p style=\"a\"><TextComplement Kind=\"Bidder\" MarkLbl=\"1\">\
                      <ComplBodyDec Value=\"1.5\"></ComplBodyDec><ComplBody><span>1.5</span>\
                      </ComplBody></TextComplement></p>";
    let read = assert_same(&bid(complement));
    let detail = first_item(&read).description.as_ref().unwrap();
    assert!(detail.outline.is_none());
    assert_refused(
        &bid("<p><span>text</span></p>"),
        "p[1]/span[1]: not allowed",
    );
}

#[test]
fn a_label_is_plain_text_in_3_1() {
    let award = |label: &str, rest: &str| {
        format!(
            "<AwardInfo><MastAgrInfo><MastAgrLbl>{label}</MastAgrLbl>\
             <MastAgrBeg>2026-01-01</MastAgrBeg>{rest}</MastAgrInfo></AwardInfo>{}",
            bill("")
        )
    };
    let rest = "<MastAgrDur>12</MastAgrDur>";
    let given = document(V3_1, "81", &award("Label", rest)).replace("<Award>", PROJECT);
    let mut read = assert_same(&given);
    read.version = Version::V3_4;
    let written = write_string(&read).unwrap();
    assert!(written.contains("<MastAgrLbl><span>Label</span></MastAgrLbl>"));

    let info = read.award.as_mut().unwrap();
    let label = info.master_agreement.as_mut().unwrap().label.as_mut();
    label.unwrap().content.push(TextNode::LineBreak);
    read.version = Version::V3_1_2009;
    let error = write_string(&read).unwrap_err().to_string();
    assert!(error.contains("only plain text"), "{error}");
}

#[test]
fn special_characters_are_escaped_canonically() {
    let special =
        "<p style=\"&lt;>&amp;&quot;&#x9;&#xA;&#xD;.\"><span>&lt;&gt;&amp;\"\n</span></p>";
    assert_same(&document(V3_4, "81", &text(special)));
}

#[test]
fn characters_outside_xml_are_refused() {
    let mut read = read_str(&document(V3_4, "81", "")).unwrap();
    read.creation.software = Some("a\u{1}".to_owned());
    let error = write_string(&read).unwrap_err().to_string();
    assert!(
        error.contains("ProgSystem: character '\\u{1}' not allowed"),
        "{error}"
    );
}

#[test]
fn a_style_sheet_belongs_to_the_texts_of_a_description() {
    let style = "<DetailTxt><Style type=\"text/css\">p {}</Style><Text>";
    let given = |version| {
        let item = item(&format!("<Qty>1.000</Qty><QU>m2</QU>{TEXT}"));
        document(version, "81", &item.replace("<DetailTxt><Text>", style))
    };
    let read = assert_same(&given(V3_2));
    let detail = &first_item(&read).description.as_ref().unwrap().detail;
    assert_eq!(
        detail.as_ref().unwrap().style_sheet.as_deref(),
        Some("p {}")
    );
    let old = given(V3_1).replace("<Award>", PROJECT);
    assert_refused(&old, "DetailTxt/Style: not available");
}

#[test]
fn a_table_row_holds_only_cells() {
    let table = |row: &str| document(V3_4, "81", &text(&format!("<table><tr>{row}</tr></table>")));
    assert_same(&table(
        "<th align=\"left\"><span>a</span></th><td colspan=\"2\"><p><span>b</span></p></td>",
    ));
    assert_refused(&table("lost"), "tr[1]/span[1]: not available");
    assert_refused(&table("<th colspan=\"2\"></th>"), "th[1]/@colspan");
}

#[test]
fn a_number_may_be_left_open() {
    let complement = |number: &str| {
        let item = item(&format!("<Qty>1.000</Qty><QU>m2</QU>{TEXT}"));
        let complement = format!(
            "<TextComplement Kind=\"Bidder\" MarkLbl=\"1\"><ComplCaption></ComplCaption>{number}\
             <ComplBody></ComplBody><ComplTail></ComplTail></TextComplement></DetailTxt>"
        );
        document(V3_4, "81", &item.replace("</DetailTxt>", &complement))
    };
    assert_same(&complement("<ComplBodyInt></ComplBodyInt>"));
    assert_same(&complement("<ComplBodyInt Value=\"7\"></ComplBodyInt>"));
    assert_refused(
        &complement("<ComplBodyInt Value=\"7.5\"></ComplBodyInt>"),
        "ComplBodyInt/@Value",
    );
}

#[test]
fn long_texts_are_written_in_linear_time() {
    let content = "<span>a</span><br></br>".repeat(100_000);
    assert_same(&document(V3_4, "81", &text(&format!("<p>{content}</p>"))));
}

#[test]
fn nothing_known_is_lost_silently() {
    // A price component without the price.
    for component in ["UPComp1", "UPComp2"] {
        let given = item(&format!(
            "<Qty>1</Qty><QU>m</QU><{component}>1</{component}>{TEXT}"
        ));
        assert_refused(&document(V3_1, "86", &given), "UPComp#: requires UP");
    }
    // Text around an unknown element.
    let given = text("<p><span>one <b>two</b> three</span></p>");
    let read = read_str(&document(V3_4, "81", &given)).unwrap();
    let written = write_string(&read).unwrap();
    assert!(written.contains("<span>one  three</span>"), "{written}");
    // A no-break space is not white space.
    let given = text("<p><span>a</span><br></br><span>\u{a0}</span></p>");
    assert_same(&document(V3_4, "81", &given));
    let bare = text("<p>\u{a0}</p>");
    let read = read_str(&document(V3_4, "81", &bare)).unwrap();
    assert!(write_string(&read).unwrap().contains("<span>\u{a0}</span>"));
}

#[test]
fn the_outline_is_read_beside_the_complete_text() {
    let outline = "<OutlineText><OutlTxt><TextOutlTxt><p><span>short</span></p></TextOutlTxt>\
                   </OutlTxt></OutlineText>";
    let detail = "<DetailTxt><Text><p><span>long</span></p></Text></DetailTxt>";
    let given = |inner: &str| item(&format!("<Description>{inner}</Description>"));
    let beside = given(&format!("<CompleteText>{detail}</CompleteText>{outline}"));
    let within = given(&format!("<CompleteText>{detail}{outline}</CompleteText>"));
    let read = read_str(&document(V3_4, "81", &beside)).unwrap();
    assert_eq!(write_string(&read).unwrap(), document(V3_4, "81", &within));
}

#[test]
fn values_are_checked_with_the_white_space_that_counts() {
    let mut read = read_str(&document(V3_4, "81", "")).unwrap();
    read.creation.certificate = Some(" Available ".to_owned());
    assert!(write_string(&read).is_err());
    read.creation.certificate = Some("Available".to_owned());
    read.creation.date = Some(" 2026-01-02 ".to_owned());
    assert!(write_string(&read).is_ok());
}

#[test]
fn a_conversion_factor_is_above_0() {
    let given = |factor| {
        let indicator = format!(
            "<Sustainability><Indicator ConversionFactor=\"{factor}\" Key=\"k\"></Indicator>\
             </Sustainability>"
        );
        document(V3_4, "81", &item(&indicator))
    };
    assert_same(&given("0.5"));
    for factor in ["0", "-1", "NaN"] {
        assert_refused(&given(factor), "Indicator[1]/@ConversionFactor");
    }
}

#[test]
fn errors_name_the_element() {
    let site = "<CnstSite><CnstSiteIDNo>1</CnstSiteIDNo></CnstSite>";
    assert_refused(
        &document(V3_4, "85", site),
        "GAEB/Award/CnstSite: not allowed",
    );
    let change = "<CONo>1</CONo><COStatus>Filed</COStatus><OutlCompl>";
    let given = bill("").replace("<OutlCompl>", change);
    assert_refused(
        &document(V3_4, "85", &given),
        "BoQ/BoQInfo/CONo: not allowed",
    );
    assert_refused(
        &document(V3_4, "81", &item("<RefRNo IDRef=\"X\"></RefRNo>")),
        "BoQBody/Itemlist/Item/RefRNo/@IDRef: reference \"X\" to no ID",
    );
}

#[test]
fn elements_of_vendors_are_ignored() {
    let given = document(V3_4, "81", &item("<Qty>1</Qty><QU>m</QU>"));
    let vendor = given.replace("<Qty>", "<MWM:Qty xmlns:MWM=\"MWM\">9</MWM:Qty><Qty>");
    let read = read_str(&vendor).unwrap();
    assert_eq!(write_string(&read).unwrap(), given);
}
