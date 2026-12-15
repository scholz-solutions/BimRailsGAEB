use bimrails_gaeb::{Conversion, Document, Schema};
use regex::bytes::Regex;
use std::{collections::HashMap, error::Error, fs, path::Path};

struct Patterns {
    labels: Regex,
    complements: regex::Regex,
    addresses: regex::Regex,
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let patterns = Patterns {
        labels: Regex::new(r"<(LblUPComp[1-6])([/>])")?,
        complements: regex::Regex::new(
            r"(?s)(<TextComplement\b[^>]*>\s*)(.*?)(\s*</TextComplement>)",
        )?,
        addresses: regex::Regex::new(r"(?s)(<(?:CTR|Product)>\s*)?<Address>.*?</Address>")?,
    };
    let cases = fs::read_to_string(root.join("conversions.tsv"))?;
    assert_ne!(cases, "");
    let folder = root.join("conversion/audit");
    let results = fs::read_to_string(folder.join("results.tsv"))?;
    let judgments: HashMap<_, _> = results
        .lines()
        .filter_map(|row| {
            let mut fields = row.split('\t');
            let name = Path::new(fields.nth(1)?).file_name()?;
            Some((name, fields.nth(5)? == "valid"))
        })
        .collect();
    for (index, line) in cases.lines().enumerate() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[source, version, phase, release, target, reference, mode] = fields.as_slice() else {
            return Err("invalid conversion reference".into());
        };
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        if mode == "missing" {
            let error = doc.convert(target).err().ok_or("accepted missing phase")?;
            assert!(
                error.message.contains(target) && error.message.contains(phase),
                "{line}: {error}"
            );
            continue;
        }
        let forward = doc.convert(target)?;
        assert!(doc.as_bytes() == raw, "{line}");
        let output = &forward.document;
        let path = folder.join(format!("{index}.xml"));
        let valid = judgments
            .get(path.file_name().ok_or("missing output name")?)
            .ok_or("missing audit row")?;
        assert!(output.as_bytes() == fs::read(path)?, "{line}");
        assert_eq!(forward.open.is_empty(), *valid, "{line}");
        assert!(
            forward
                .open
                .iter()
                .all(|d| d.line > 0 && d.column > 0 && !d.code.is_empty()),
            "{line}"
        );
        let identity = output.profile().ok_or("missing target profile")?;
        assert_eq!(
            (identity.version, identity.phase),
            (target, phase),
            "{line}"
        );
        if (version, phase, mode) == ("3.1", "84", "forbidden") {
            assert!(
                forward.open.iter().all(|d| d.code != "gaeb.extension"),
                "{line}"
            );
        }
        report(&forward, mode, line);
        let upgrade = (version == "3.1" && phase != "84").then_some(&patterns.labels);
        let kept = retained(
            &raw,
            &fs::read(reference)?,
            &forward,
            line,
            version,
            &patterns,
        );
        let back = output.convert_release(version, release)?;
        let expected = if mode == "orderopen" { &kept } else { &raw };
        check_return(expected, &back, mode, upgrade, line);
        retained(output.as_bytes(), &kept, &back, line, target, &patterns);
    }
    check_schemas(root)
}

fn check_return(raw: &[u8], back: &Conversion, mode: &str, upgrade: Option<&Regex>, line: &str) {
    if let Some(pattern) = upgrade {
        check_labels(pattern, raw, back, line);
    }
    if matches!(
        mode,
        "agreement"
            | "annotated"
            | "linked"
            | "currencyopen"
            | "splitopen"
            | "longname"
            | "orderopen"
    ) {
        assert!(back.open.is_empty() && back.losses.is_empty(), "{line}");
        assert!(back.document.as_bytes() == raw, "{line}");
    } else if mode == "quantity" {
        single_loss(
            back,
            "/GAEB/Award/BoQ/BoQBody/Itemlist/Item/SubDescr/QtySpec",
            b"<QtySpec>Yes</QtySpec>",
            line,
        );
    } else if mode == "labels" {
        assert_eq!(back.losses.len(), 6, "{line}");
        assert!(back.open.is_empty(), "{line}");
        assert!(back.document.as_bytes() == raw, "{line}");
    } else if !matches!(mode, "project" | "forbidden") {
        assert!(back.losses.is_empty(), "{line}");
    }
}

fn check_schemas(root: &Path) -> Result<(), Box<dyn Error>> {
    let controls = fs::read_to_string(root.join("conversion/schema.tsv"))?;
    assert_ne!(controls, "");
    let mut previous = "";
    let mut schema = None;
    for line in controls.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, file, verdict] = fields.as_slice() else {
            return Err("invalid conversion verdict".into());
        };
        if xsd != previous {
            schema = Some(Schema::compile(xsd)?);
            previous = xsd;
        }
        let doc = Document::read(&fs::read(file)?);
        let errors = schema.as_ref().ok_or("missing schema")?.validate(&doc);
        assert_eq!(
            errors.is_empty(),
            verdict == "True",
            "{line}: {:?}",
            errors.first()
        );
        assert!(
            errors
                .iter()
                .all(|e| e.line > 0 && e.column > 0 && !e.code.is_empty()),
            "{file}"
        );
    }
    Ok(())
}

fn check_catalogue(result: &Conversion, context: &str) {
    assert!(result.open.is_empty(), "{context}");
    let values = ["BIM", "A &amp; B", "cost group DIN 276 2018-12"];
    assert!(
        result
            .losses
            .iter()
            .map(|loss| loss.original.as_slice())
            .eq(values.map(str::as_bytes))
    );
    assert!(
        result
            .losses
            .iter()
            .all(|loss| loss.path.ends_with("/Ctlg/CtlgType")
                && loss.reason.contains("miscellaneous"))
    );
}

fn check_modifier(result: &Conversion, context: &str) {
    assert!(result.open.is_empty(), "{context}");
    assert_eq!(result.losses.len(), 1, "{context}");
    assert_eq!(
        result.losses[0].path,
        "/GAEB/Order/OrderInfo/PriceModification"
    );
    assert_eq!(
        result.losses[0].original,
        b"<PriceModification><Multiplicator/></PriceModification>"
    );
}

fn single_loss(result: &Conversion, path: &str, value: &[u8], line: &str) {
    assert!(result.open.is_empty(), "{line}");
    assert_eq!(result.losses.len(), 1, "{line}");
    assert_eq!(result.losses[0].path, path, "{line}");
    assert_eq!(result.losses[0].original, value, "{line}");
}

const ORDER_NUMBER: &str = "<OrderPosNo>007</OrderPosNo>";

fn check_open_order(result: &Conversion, mode: &str, context: &str) {
    if mode == "orderopen" {
        assert_eq!(
            result
                .open
                .iter()
                .map(|d| (d.code, d.message.as_str()))
                .collect::<Vec<_>>(),
            [
                ("gaeb.required", "missing /GAEB/Order/OrderInfo/Inquiry"),
                ("gaeb.required", "missing /GAEB/Order/OrderItem/Qty"),
                ("gaeb.required", "missing /GAEB/Order/OrderItem/QU"),
            ],
            "{context}"
        );
        assert_eq!(result.losses.len(), 1, "{context}");
        assert_eq!(
            result.losses[0].path, "/GAEB/Order/OrderItem/OrderPosNo",
            "{context}"
        );
        assert_eq!(
            result.losses[0].original,
            ORDER_NUMBER.as_bytes(),
            "{context}"
        );
    } else {
        let (code, field) = if mode == "longname" {
            ("gaeb.length", "/PrjInfo/NamePrj")
        } else {
            ("gaeb.currency", "/OrderInfo/Cur")
        };
        assert!(result.losses.is_empty(), "{context}");
        assert_eq!(result.open.len(), 1, "{context}");
        assert_eq!(result.open[0].code, code, "{context}");
        assert!(result.open[0].message.contains(field), "{context}");
    }
}

fn check_outline(result: &Conversion, mode: &str, context: &str) {
    if mode == "outlineopen" {
        assert_eq!(result.open.len(), 1, "{context}");
        assert_eq!(
            result.open[0].message, "missing /GAEB/Award/CTR",
            "{context}"
        );
    } else {
        assert!(result.open.is_empty(), "{context}");
    }
    let losses = [
        ("/GAEB/Award/BoQ/BoQInfo/LblBoQ", "<LblBoQ>Kanal</LblBoQ>"),
        (
            "/GAEB/Award/BoQ/BoQInfo/OutlCompl",
            "<OutlCompl>OutTxt</OutlCompl>",
        ),
        (
            "/GAEB/Award/BoQ/BoQBody/Remark/Description",
            concat!(
                "<Description><OutlineText><OutlTxt><TextOutlTxt><span>Hinweis &amp; Anlage</span>",
                "</TextOutlTxt></OutlTxt></OutlineText></Description>"
            ),
        ),
    ];
    assert!(
        result
            .losses
            .iter()
            .map(|l| (l.path.as_str(), l.original.as_slice()))
            .eq(losses.map(|(path, xml)| (path, xml.as_bytes()))),
        "{context}"
    );
}

fn report(result: &Conversion, mode: &str, context: &str) {
    match mode {
        "preserve" | "required" | "labels" | "complements" | "agreement" | "description"
        | "bank" => {
            assert!(result.losses.is_empty(), "{context}");
            if mode == "required" {
                assert!(
                    result
                        .open
                        .iter()
                        .any(|d| d.message.contains("BoQ") && d.line > 0 && d.column > 0),
                    "{context}"
                );
            } else {
                assert!(result.open.is_empty(), "{context}");
            }
        }
        "iban" => single_loss(
            result,
            "/GAEB/Award/OWN/Address/Bank/IBAN",
            b"<IBAN>DE89370400440532013000</IBAN>",
            context,
        ),
        "quantity" => single_loss(
            result,
            "/GAEB/Award/BoQ/BoQBody/Itemlist/Item/Qty",
            b"<Qty>001.200</Qty>",
            context,
        ),
        "split" => single_loss(
            result,
            "/GAEB/Award/BoQ/BoQBody/Itemlist/Item/QtySplit",
            b"<QtySplit><Qty>1.2</Qty></QtySplit>",
            context,
        ),
        "modifier" => check_modifier(result, context),
        "currency" => single_loss(result, "/GAEB/Order/OrderInfo/Cur", b"<![CDATA[EUR]]>", context),
        "lots" => single_loss(result,"/GAEB/Award/BoQ/LotGrp",br#"<LotGrp ID="group"><LotGrNo>A</LotGrNo><Totals><Total>1.00</Total></Totals></LotGrp>"#,context),
        "orderopen" | "longname" | "currencyopen" => check_open_order(result, mode, context),
        "annotated" | "linked" | "splitopen" => assert!(
            result.losses.is_empty() && !result.open.is_empty(),
            "{context}"
        ),
        "catalogue" => check_catalogue(result, context),
        "outline" | "outlineopen" => check_outline(result, mode, context),
        "forbidden" => assert!(!result.losses.is_empty(), "{context}"),
        "project" => {}
        original => {
            assert_eq!(result.losses.len(), 1, "{context}");
            let path = if original.contains("xml:space") {
                "/GAEB/@xml:space"
            } else {
                "/GAEB/PrjInfo/PrjID"
            };
            assert_eq!(result.losses[0].path, path, "{context}");
            assert_eq!(result.losses[0].original, original.as_bytes(), "{context}");
            assert!(result.open.is_empty(), "{context}");
        }
    }
}

fn check_labels(labels: &Regex, raw: &[u8], back: &Conversion, context: &str) {
    let expected = labels.captures_iter(raw).map(|label| {
        format!(
            "/GAEB/Award/BoQ/BoQInfo/{}/@Type",
            String::from_utf8_lossy(&label[1])
        )
    });
    let actual = back
        .losses
        .iter()
        .filter(|loss| loss.path.contains("/LblUPComp"))
        .map(|loss| {
            assert_eq!(loss.original, br#" Type="Unknown""#, "{context}");
            loss.path.as_str()
        });
    assert!(actual.eq(expected), "{context}");
}

fn complete_text(pattern: &regex::Regex, data: &[u8]) -> Vec<u8> {
    let mut text = String::from_utf8_lossy(data)
        .replace("<MastAgrLbl><span>", "<MastAgrLbl>")
        .replace("</span></MastAgrLbl>", "</MastAgrLbl>");
    if text.contains("<OutlCompl>AllTxt</OutlCompl>") {
        text = text.replace(
            "<Description/>",
            "<Description><CompleteText><DetailTxt/></CompleteText></Description>",
        );
    }
    pattern
        .replace_all(&text, |m: &regex::Captures<'_>| {
            let mut body = m[2].to_owned();
            if !body.contains("<ComplCaption") {
                body.insert_str(0, "<ComplCaption/>");
            }
            if !body.contains("<ComplTail") {
                body.push_str("<ComplTail/>");
            }
            format!("{}{}{}", &m[1], body, &m[3])
        })
        .into_owned()
        .into_bytes()
}

const ORDER_NAMES: [(&str, &str); 4] = [
    ("CostumerInfo", "CustomerInfo"),
    ("CustumerArtNo", "CustomerArtNo"),
    ("Costumer", "Customer"),
    ("CostumerSubNo", "CustomerSubNo"),
];

fn order_data(data: &[u8], version: &str) -> Vec<u8> {
    let mut text = String::from_utf8_lossy(data).into_owned();
    if version == "3.1" {
        text = text.replace("</SupplierInfo>", "<TaxNo/><RegNo/></SupplierInfo>");
    }
    for (old, new) in ORDER_NAMES {
        let (from, to) = if version == "3.1" {
            (old, new)
        } else {
            (new, old)
        };
        for start in ["<", "</"] {
            text = text.replace(&format!("{start}{from}>"), &format!("{start}{to}>"));
        }
    }
    text.into_bytes()
}

fn order_losses(raw: &[u8], result: &Conversion, version: &str, context: &str) {
    let Some(profile) = result.document.profile().filter(|p| p.family == "Order") else {
        return;
    };
    let crossed = [version, profile.version].contains(&"3.1");
    let expected = crossed && String::from_utf8_lossy(raw).contains("<InvoiceInfo>");
    let mut invoices = 0;
    for loss in &result.losses {
        if loss.path == "/GAEB/Order/InvoiceInfo" {
            assert!(loss.reason.contains("tgInvoiceInfo"), "{context}");
            invoices += 1;
        }
        let name = loss.path.rsplit('/').next().unwrap_or_default();
        assert!(
            !ORDER_NAMES.iter().any(|&(a, b)| name == a || name == b),
            "{context}"
        );
    }
    assert_eq!(invoices, usize::from(expected), "{context}");
}

fn retained(
    raw: &[u8],
    projected: &[u8],
    result: &Conversion,
    context: &str,
    version: &str,
    patterns: &Patterns,
) -> Vec<u8> {
    order_losses(raw, result, version, context);
    let mut source = Vec::with_capacity(raw.len());
    let mut expected = Vec::with_capacity(projected.len());
    let (mut original, mut target) = (0, 0);
    for loss in &result.losses {
        assert!(
            !loss.path.is_empty() && !loss.reason.is_empty(),
            "{context}"
        );
        let start = loss.offset;
        let end = start + loss.original.len();
        assert!(
            original <= start && start < end && end <= raw.len(),
            "{context}"
        );
        assert_eq!(&raw[start..end], loss.original, "{context}");
        // The namespace precedes these fields. Version and VersDate have fixed width.
        let shifted = projected.len() - (raw.len() - start);
        let after = shifted + loss.original.len();
        assert_eq!(&projected[shifted..after], loss.original, "{context}");
        source.extend_from_slice(&raw[original..start]);
        expected.extend_from_slice(&projected[target..shifted]);
        if loss.path.ends_with("/Ctlg/CtlgType") && !loss.original.starts_with(b"<") {
            source.extend_from_slice(b"miscellaneous");
            expected.extend_from_slice(b"miscellaneous");
        }
        (original, target) = (end, after);
    }
    source.extend_from_slice(&raw[original..]);
    expected.extend_from_slice(&projected[target..]);
    let structure = |data| patterns.structure(data, version, &result.document);
    assert!(
        result.document.as_bytes() == structure(expected),
        "{context}"
    );
    structure(source)
}

impl Patterns {
    fn structure(&self, data: Vec<u8>, version: &str, output: &Document) -> Vec<u8> {
        let Some(profile) = output.profile() else {
            return data;
        };
        let data = if profile.family == "Order" && [profile.version, version].contains(&"3.1") {
            order_data(&data, version)
        } else {
            data
        };
        if version == "3.1" {
            let text = String::from_utf8_lossy(&data);
            let addressed = self
                .addresses
                .replace_all(&text, |m: &regex::Captures<'_>| {
                    let mut address = m[0].to_owned();
                    if profile.phase == "84" && m.get(1).is_none() {
                        return address;
                    }
                    if !address.contains("<Street") {
                        address = address.replace("<PCode>", "<Street/><PCode>");
                    }
                    if !address.contains("<City") {
                        address = address.replace("</PCode>", "</PCode><City/>");
                    }
                    address
                });
            if profile.phase == "84" {
                return addressed.into_owned().into_bytes();
            }
            let wrapped = addressed
                .replace("<MastAgrLbl>", "<MastAgrLbl><span>")
                .replace("</MastAgrLbl>", "</span></MastAgrLbl>")
                .replace(
                    "</Description><QtyTBD>",
                    "</Description><QtySpec>Yes</QtySpec><QtyTBD>",
                );
            return self
                .labels
                .replace_all(wrapped.as_bytes(), &br#"<$1 Type="Unknown"$2"#[..])
                .into_owned();
        }
        let data = if version == "3.4" && matches!(profile.version, "3.1" | "3.2" | "3.3") {
            String::from_utf8_lossy(&data)
                .replace("</LblBank><BIC>", "</LblBank><BRNo/><AcctNo/><BIC>")
                .replace("</LblBank><IBAN>", "</LblBank><BRNo/><AcctNo/><IBAN>")
                .replace("</LblBank></Bank>", "</LblBank><BRNo/><AcctNo/></Bank>")
                .into_bytes()
        } else {
            data
        };
        if profile.version == "3.1" && profile.phase != "84" {
            return complete_text(&self.complements, &data);
        }
        data
    }
}
