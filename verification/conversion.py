"""Cross-version references from System.Xml-validated GAEB witnesses."""

import re
from collections import Counter
from itertools import groupby, permutations
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
from lxml import etree as ET

SPACE = b' xml:space="default"'
PROJECT = b"<PrjID>12345678901234567890123456789012</PrjID>"
LABEL = re.compile(rb"<(LblUPComp[1-6])([/>])")
UNKNOWN = b' Type="Unknown"'
LOT = b'<LotGrp ID="group"><LotGrNo>A</LotGrNo><Totals><Total>1.00</Total></Totals></LotGrp>'


class Header(NamedTuple):
    version: str
    release: str
    namespace: str


def header(path):
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    info = tree.find("{*}GAEBInfo")
    return Header(
        info.findtext("{*}Version"),
        info.findtext("{*}VersDate"),
        ET.QName(tree.getroot()).namespace,
    )


def rebase(data, old, new):
    # BoQ references have their own VersDate. Only GAEBInfo changes.
    for pattern, before, after in zip(
        ("<Version>{}</Version>", "<VersDate>{}</VersDate>", 'xmlns="{}"'),
        old,
        new,
        strict=True,
    ):
        token = pattern.format(before).encode()
        assert token in data
        data = data.replace(token, pattern.format(after).encode(), 1)
    return data


def catalog(rows):
    targets = {}
    for schema, path, version, phase, _, kind, valid in rows:
        if kind == "valid":
            assert valid
            key = version, phase
            witness = header(path), schema, path
            # 3.1 also lists X84 in the broader Award schema.
            targets[key] = max(
                witness,
                targets.get(key, witness),
                key=lambda row: (row[0].release, "_84 " in row[1].name),
            )
    return targets


def unsupported(targets, stage):
    # tgGAEB/@xml:space in 3.1 and tgPrjInfo/PrjID from 3.3 onwards.
    base, _, path = targets["3.1", "83"]
    raw = path.read_bytes()
    for version, loss in (("3.1", SPACE), ("3.3", PROJECT), ("3.4", PROJECT)):
        current, schema, _ = targets[version, "83"]
        data = rebase(raw, base, current)
        if loss == SPACE:
            data = data.replace(b">", loss + b">", 1)
            destinations = ["3.2", "3.3", "3.4"]
        else:
            project = (
                b"<PrjInfo><NamePrj>Test</NamePrj>" + loss + b"<Cur>EUR</Cur></PrjInfo>"
            )
            data = data.replace(b"<Award>", project + b"<Award>")
            destinations = ["3.1", "3.2"]
        source = stage(schema, data, True)
        stage(schema, data.replace(loss, b""), True)
        for version in destinations:
            target, schema, _ = targets[version, "83"]
            full = rebase(data, current, target)
            stage(schema, full.replace(loss, b""), True)
            yield (
                source,
                current,
                "83",
                target,
                stage(schema, full, False),
                loss.decode(),
            )


def lots(targets, stage):
    # X84 tgLotGrp in 3.1 requires a reference excluded by 3.2–3.4.
    target, old, _ = targets["3.1", "84"]
    totals = b"<Totals><Total>1.00</Total></Totals>"
    wage = b'<WgChange><LblRefWage>W</LblRefWage><RefLotGrNo IDRef="group"/><WgChangeRate>1</WgChangeRate></WgChange>'
    body = (
        b'<BoQBody><BoQCtgy ID="lot" RNoPart="1"><BoQBody/>'
        + totals
        + b"</BoQCtgy></BoQBody>"
    )
    for version in ("3.2", "3.3", "3.4"):
        current, schema, path = targets[version, "84"]
        bare = (
            path.read_bytes()
            .replace(b"</BoQInfo>", totals + b"</BoQInfo>")
            .replace(b"<BoQBody/>", body)
        )
        raw = bare.replace(b"</BoQ>", LOT + b"</BoQ>")
        stage(old, rebase(bare, current, target), True)
        for label, bid in (
            ("lots", raw),
            ("linked", raw.replace(b"</Award>", wage + b"</Award>")),
        ):
            full = rebase(bid, current, target)
            fixed = full.replace(b"</LotGrNo>", b'</LotGrNo><RefLotNo IDRef="lot"/>')
            stage(old, fixed, True)
            yield (
                stage(schema, bid, True),
                current,
                "84",
                target,
                stage(old, full, False),
                label,
            )


def labels(targets, stage):
    # 3.1 tgBoQInfo has plain labels. From 3.2 tgLblUpComp requires
    # tgUpCompType, with "Unknown" for unclassified components.
    base, schema, path = targets["3.1", "83"]

    def sample(attribute):
        parts = b"<NoUPComps>6</NoUPComps>" + b"".join(
            b"<LblUPComp%d%s>Part &amp; %d</LblUPComp%d>" % (i, attribute, i, i)
            for i in range(1, 7)
        )
        return path.read_bytes().replace(b"</BoQInfo>", parts + b"</BoQInfo>", 1)

    raw = sample(b"")
    source = stage(schema, raw, True)
    for version in ("3.2", "3.3", "3.4"):
        target, schema, _ = targets[version, "83"]
        reference = stage(schema, rebase(raw, base, target), False)
        stage(schema, rebase(sample(UNKNOWN), base, target), True)
        yield source, base, "83", target, reference, "labels"


CUSTOM_TYPES = (b"BIM", b"A &amp; B", b"cost group DIN 276 2018-12")


def catalogues(targets, stage):
    # tgCtlgType accepts any string from 3.3. In 3.1/3.2, miscellaneous
    # is the catch-all. Never replace an existing legacy classification.
    base, _, path = targets["3.1", "83"]

    def sample(types):
        catalogues = b"".join(
            b"<Ctlg><CtlgID>%d</CtlgID><CtlgType>%s</CtlgType><CtlgName>C%d</CtlgName></Ctlg>"
            % (i, name, i)
            for i, name in enumerate((*types, b"work category"), 1)
        )
        return path.read_bytes().replace(b"</BoQInfo>", catalogues + b"</BoQInfo>", 1)

    raw = sample(CUSTOM_TYPES)
    for version in ("3.3", "3.4"):
        current, schema, _ = targets[version, "83"]
        source = stage(schema, rebase(raw, base, current), True)
        for legacy in ("3.1", "3.2"):
            target, schema, _ = targets[legacy, "83"]
            invalid = stage(schema, rebase(raw, base, target), False)
            fixed = sample([b"miscellaneous"] * len(CUSTOM_TYPES))
            stage(schema, rebase(fixed, base, target), True)
            yield source, current, "83", target, invalid, "catalogue"


COMPLEMENT = re.compile(
    rb"(<TextComplement\b[^>]*>\s*)(.*?)(\s*</TextComplement>)", re.DOTALL
)


DESCRIPTION = b"<Description><CompleteText><DetailTxt/></CompleteText></Description>"


def complete_text(data):
    def fill(match):
        start, text, end = match.groups()
        if b"<ComplCaption" not in text:
            text = b"<ComplCaption/>" + text
        if b"<ComplTail" not in text:
            text += b"<ComplTail/>"
        return start + text + end

    if b"<OutlCompl>AllTxt</OutlCompl>" in data:
        data = data.replace(b"<Description/>", DESCRIPTION)
    data = data.replace(b"<MastAgrLbl><span>", b"<MastAgrLbl>").replace(
        b"</span></MastAgrLbl>", b"</MastAgrLbl>"
    )
    return COMPLEMENT.sub(fill, data)


def enrich(data):
    data = data.replace(b"<MastAgrLbl>", b"<MastAgrLbl><span>").replace(
        b"</MastAgrLbl>", b"</span></MastAgrLbl>"
    )
    return LABEL.sub(rb'<\1 Type="Unknown"\2', data)


def complements(targets, stage):
    # GAEB 3.1 tgTextComplement, tgMLText. Exercise each omission separately.
    base, schema, path = targets["3.1", "83"]
    caption = b"<ComplCaption><span>A</span></ComplCaption>"
    tail = b"<ComplTail><span>Z</span></ComplTail>"
    texts = b"".join(
        b'<TextComplement MarkLbl="%d" Kind="Bidder">%s<ComplBody><span>1</span></ComplBody>%s</TextComplement>'
        % (i, before, after)
        for i, (before, after) in enumerate(
            ((b"", b""), (caption, b""), (b"", tail), (caption, tail)), 1
        )
    )
    data = path.read_bytes().replace(
        b"<BoQBody/>",
        b'<BoQBody><Remark ID="remark"><Description><CompleteText><DetailTxt>'
        + texts
        + b"</DetailTxt></CompleteText></Description></Remark></BoQBody>",
    )
    invalid = stage(schema, data, False)
    stage(schema, complete_text(data), True)
    for version in ("3.2", "3.3", "3.4"):
        current, schema, _ = targets[version, "83"]
        source = stage(schema, rebase(data, base, current), True)
        yield source, current, "83", base, invalid, "complements"


EMPTY_MODIFIER = b"<PriceModification><Multiplicator/></PriceModification>"
LABEL_TEXT = b"<![CDATA[ab]]><!--contract-->&amp;c"


WHOLE = b"<QtySplit><Qty>1.2</Qty></QtySplit>"


def splits(targets, stage, phase, billing=b""):
    # 3.3+ tgQtySplit allows an unassigned quantity. Test a duplicate,
    # an assigned quantity and shares that cannot safely be removed.
    base, _, path = targets["3.1", phase]
    raw = path.read_bytes().replace(
        b"<BoQBody/>",
        b'<BoQBody><Itemlist><Item ID="p" RNoPart="1"><Qty>001.200</Qty>'
        b"<QU>m</QU></Item></Itemlist></BoQBody>",
    )
    link = b"<CtlgAssign><CtlgID>C</CtlgID><CtlgCode>007</CtlgCode></CtlgAssign>"
    half = b"<QtySplit><Qty>0.600</Qty></QtySplit>"
    for version, target in (("3.3", "3.1"), ("3.4", "3.2")):
        current, schema, _ = targets[version, phase]
        new, xsd, _ = targets[target, phase]
        stage(xsd, rebase(raw, base, new), True)
        for part, mode in (
            (WHOLE, "split"),
            (WHOLE.replace(b"</Qty>", b"</Qty>" + link), "preserve"),
            (half, "splitopen"),
            (half + half, "splitopen"),
            (WHOLE.replace(b"<Qty>", b"<!--allocation--><Qty>"), "splitopen"),
        ):
            data = raw.replace(b"<QU>", part + billing + b"<QU>")
            source = stage(schema, rebase(data, base, current), True)
            reference = stage(xsd, rebase(data, base, new), mode == "preserve")
            yield source, current, phase, new, reference, mode


ORDER_NUMBER = b"<OrderPosNo>007</OrderPosNo>"


def order_requirements(targets, stage):
    # 3.1 Order tgPrjInfo, tgOrderInfo and tgOrderItem. Keep a genuine
    # loss separate from required data for which 3.2+ supplies no default.
    old, schema, path = targets["3.1", "93"]
    project = "<PrjInfo><NamePrj>Mühl&amp;hof</NamePrj></PrjInfo>".encode()
    short = path.read_bytes().replace(b"<Order>", project + b"<Order>")
    long = short.replace(b"hof", b"hof2")
    empty = short.replace(
        b"</Order>",
        b'<OrderInfo/><OrderItem ID="p"><ArtNo>B</ArtNo></OrderItem></Order>',
    )
    fields = (b"<Inquiry>project-inquires</Inquiry>", b"<Qty>1.00</Qty>", b"<QU>m</QU>")
    complete = empty.replace(
        b"<OrderInfo/>", b"<OrderInfo>" + fields[0] + b"</OrderInfo>"
    ).replace(b"</OrderItem>", b"".join(fields[1:]) + b"</OrderItem>")
    stage(schema, complete, True)
    stage(
        schema, complete.replace(b"</OrderItem>", ORDER_NUMBER + b"</OrderItem>"), False
    )
    for field in fields:
        stage(schema, complete.replace(field, b""), False)
    stage(schema, empty, False)
    numbered = empty.replace(b"</OrderItem>", ORDER_NUMBER + b"</OrderItem>")
    for raw, mode in ((short, "preserve"), (long, "longname"), (numbered, "orderopen")):
        ref = stage(schema, raw, mode == "preserve")
        for version in ("3.2", "3.3", "3.4"):
            new, xsd, _ = targets[version, "93"]
            source = stage(xsd, rebase(raw, old, new), True)
            yield source, new, "93", old, ref, mode


def currencies(targets, stage):
    # 3.1 tgISOCur only permits @ISO. Project Cur, by contrast, is tgCur.
    old, schema, path = targets["3.1", "93"]
    for attr in (b' ISO="EUR"', b' ISO="CHF"', b""):
        body = (
            b"<PrjInfo><NamePrj>Test</NamePrj><Cur>EUR</Cur></PrjInfo><Order>"
            b"<DP>93</DP><OrderInfo><Inquiry>project-inquires</Inquiry>"
            b"<Cur" + attr + b"><!--order--><![CDATA[EUR]]></Cur></OrderInfo>"
        )
        raw = re.sub(rb"<Order>\s*<DP>93</DP>", body, path.read_bytes())
        reference = stage(schema, raw, False)
        mode = "currencyopen"
        if attr == b' ISO="EUR"':
            stage(schema, raw.replace(b"<![CDATA[EUR]]>", b""), True)
            mode = "currency"
        for version in ("3.2", "3.3", "3.4"):
            new, xsd, _ = targets[version, "93"]
            source = stage(xsd, rebase(raw, old, new), True)
            yield source, new, "93", old, reference, mode


def legacy(targets, stage):
    # 3.1 tgMastAgrInfo, tgDescription and Order tgPriceModification.
    base, schema, path = targets["3.1", "83"]
    award = (
        b"<AwardInfo><MastAgrInfo><MastAgrLbl>"
        + LABEL_TEXT
        + b"</MastAgrLbl><MastAgrBeg>2021-01-01</MastAgrBeg>"
        b"<MastAgrDur>1</MastAgrDur></MastAgrInfo></AwardInfo>"
    )
    raw = path.read_bytes().replace(b"</DP>", b"</DP>" + award)
    source = stage(schema, raw, True)
    for version in ("3.2", "3.3", "3.4"):
        new, schema, _ = targets[version, "83"]
        sample = rebase(raw, base, new)
        fixed = sample.replace(LABEL_TEXT, b"<span>" + LABEL_TEXT + b"</span>")
        stage(schema, fixed, True)
        yield source, base, "83", new, stage(schema, sample, False), "agreement"

    old, schema, path = targets["3.1", "81"]
    raw = path.read_bytes().replace(
        b"<BoQBody/>", b'<BoQBody><Remark ID="remark"><Description/></Remark></BoQBody>'
    )
    invalid = stage(schema, raw, False)
    stage(schema, raw.replace(b"<Description/>", DESCRIPTION), True)
    for version in ("3.2", "3.3", "3.4"):
        new, schema, _ = targets[version, "81"]
        source = stage(schema, rebase(raw, old, new), True)
        yield source, new, "81", old, invalid, "description"

    old, schema, path = targets["3.1", "93"]
    annotated = (
        b"<PriceModification><Name>Freight</Name>"
        b'<Multiplicator xmlns:x="urn:test" x:id="a"><!--price--></Multiplicator>'
        b"</PriceModification>"
    )
    for variant, mode in ((EMPTY_MODIFIER, "modifier"), (annotated, "annotated")):
        data = path.read_bytes().replace(
            b"</DP>",
            b"</DP><OrderInfo><Inquiry>project-inquires</Inquiry>"
            + variant
            + b"</OrderInfo>",
        )
        source = stage(targets["3.1", "93"][1], data, True)
        for version in ("3.2", "3.3", "3.4"):
            new, schema, _ = targets[version, "93"]
            sample = rebase(data, old, new)
            stage(schema, sample.replace(variant, b""), True)
            yield source, old, "93", new, stage(schema, sample, False), mode


IBAN = b"<IBAN>DE89370400440532013000</IBAN>"


def fields(targets, stage):
    # 3.1 §2.8.2.8, X83 tgItem and tgSubDescr. Only the item-level
    # quantity is forbidden. The partial description keeps its quantity.
    base, schema, path = targets["3.1", "83"]
    contact = (
        b"<OWN><Address><Name1>Office</Name1><PCode>12345</PCode>"
        b"<City>Berlin</City></Address></OWN>"
    )
    fixed = b"<Qty>001.200</Qty>"
    items = (
        b'<BoQBody><Itemlist><Item ID="i1" RNoPart="1">'
        b"<QtyTBD>Yes</QtyTBD>" + fixed + b"<QU>m</QU>"
        b"<SumDescr>Yes</SumDescr><SubDescr><SubDNo>1</SubDNo>"
        b"<Description><CompleteText><DetailTxt/></CompleteText></Description>"
        b"<QtyTBD>Yes</QtyTBD><Qty>2.750</Qty></SubDescr></Item></Itemlist></BoQBody>"
    )
    raw = (
        path.read_bytes()
        .replace(b"</DP>", b"</DP>" + contact)
        .replace(b"<BoQBody/>", items)
    )
    source = stage(schema, raw, True)
    for version in ("3.2", "3.3", "3.4"):
        new, schema, _ = targets[version, "83"]
        data = rebase(raw, base, new)
        complete = data.replace(b"<PCode>", b"<Street/><PCode>").replace(
            b"</Description>", b"</Description><QtySpec>Yes</QtySpec>"
        )
        stage(schema, complete, False)
        stage(schema, complete.replace(fixed, b""), True)
        yield source, base, "83", new, stage(schema, data, False), "quantity"

    # 3.4 tgBank allows the label alone. Only 3.2+ can carry the IBAN.
    old, _, path = targets["3.1", "83"]
    base, schema, _ = targets["3.4", "83"]
    bank = (
        b"<Bank><LblBank>B</LblBank>" + IBAN + b"</Bank>"
        b"<Bank><LblBank>Label only</LblBank></Bank>"
    )
    contact = contact.replace(b"<PCode>", b"<Street>A</Street><PCode>").replace(
        b"</Address>", bank + b"</Address>"
    )
    raw = rebase(path.read_bytes(), old, base).replace(b"</DP>", b"</DP>" + contact)
    source = stage(schema, raw, True)
    for version in ("3.1", "3.2", "3.3"):
        new, schema, _ = targets[version, "83"]
        data = rebase(raw, base, new)
        complete = data.replace(b"</LblBank>", b"</LblBank><BRNo/><AcctNo/>")
        legacy = version == "3.1"
        stage(schema, complete.replace(IBAN, b"") if legacy else complete, True)
        yield (
            source,
            base,
            "83",
            new,
            stage(schema, data, False),
            "iban" if legacy else "bank",
        )


OUTLINE = (
    b"<Description><OutlineText><OutlTxt><TextOutlTxt><span>Hinweis &amp; Anlage</span>"
    b"</TextOutlTxt></OutlTxt></OutlineText></Description>"
)
BILL_LABEL = b"<LblBoQ>Kanal</LblBoQ>"
SHORT = b"<OutlCompl>OutTxt</OutlCompl>"


def outlines(targets, stage):
    # 3.1 §5.1. The general Award schema accepts an outline in DP 84.
    # X84 tgRemark/Description is optional, but tgDescription requires CompleteText.
    old, narrow, seed = targets["3.1", "84"]
    _, general, _ = targets["3.1", "83"]
    bidder = (
        b"<CTR><Address><Name1>Fa. A</Name1><Street>Markt 2</Street>"
        b"<PCode>10115</PCode><City>Berlin</City></Address></CTR>"
    )
    for party, mode in ((bidder, "outline"), (b"", "outlineopen")):
        empty = (
            seed.read_bytes()
            .replace(b"</DP>", b"</DP>" + party)
            .replace(b"<BoQBody/>", b'<BoQBody><Remark ID="r"></Remark></BoQBody>')
        )
        stage(narrow, empty, True)
        raw = empty.replace(b"<BoQBkdn>", BILL_LABEL + SHORT + b"<BoQBkdn>").replace(
            b"</Remark>", OUTLINE + b"</Remark>"
        )
        source = stage(general, raw, True)
        for version in ("3.2", "3.3", "3.4"):
            new, schema, _ = targets[version, "84"]
            reference = stage(schema, rebase(raw, old, new), False)
            fixed = rebase(empty, old, new)
            stage(schema, fixed, bool(party))
            stage(
                schema, fixed.replace(b"</Remark>", b"<Description/></Remark>"), False
            )
            yield source, old, "84", new, reference, mode


def check_outline(result, mode, context):
    expected = ["missing /GAEB/Award/CTR"] if mode == "outlineopen" else []
    assert [issue.message for issue in result.open] == expected, context
    assert [(loss.path, loss.original) for loss in result.losses] == [
        ("/GAEB/Award/BoQ/BoQInfo/LblBoQ", BILL_LABEL),
        ("/GAEB/Award/BoQ/BoQInfo/OutlCompl", SHORT),
        ("/GAEB/Award/BoQ/BoQBody/Remark/Description", OUTLINE),
    ], context


def candidates(rows, targets, stage):
    versions = {v for v, _ in targets}
    for _, path, version, phase, _, kind, valid in rows:
        if kind not in {"valid", "branch", "foreign"}:
            continue
        current = header(path)
        assert current.version == version
        mode = "valid" if valid else "foreign"
        raw = path.read_bytes()
        for other in sorted(versions - {version}):
            if (other, phase) not in targets:
                yield path, current, phase, Header(other, "-", "-"), "-", "missing"
                continue
            target, schema, _ = targets[other, phase]
            data = rebase(raw, current, target)
            required = kind == "valid" and phase == "83" and other == "3.1"
            yield (
                path,
                current,
                phase,
                target,
                stage(schema, data),
                "required" if required else mode,
            )
    yield from unsupported(targets, stage)
    yield from lots(targets, stage)
    yield from labels(targets, stage)
    yield from catalogues(targets, stage)
    yield from complements(targets, stage)
    yield from legacy(targets, stage)
    yield from splits(targets, stage, "83")
    # Item 6 (3.3 §11.2.3, 3.4 §12.2.3) refers to Qty, even when BillQty matches a share.
    yield from splits(targets, stage, "82", b"<BillQty>0.600</BillQty>")
    yield from currencies(targets, stage)
    yield from order_requirements(targets, stage)
    yield from fields(targets, stage)
    yield from outlines(targets, stage)


def classify(result, valid_source):
    if result == "valid":
        return "preserve"
    if valid_source and result == "invalid\tforbidden":
        return "forbidden"
    return "project"


def run(root, rows, verdicts):
    folder = root / "conversion"
    folder.mkdir(exist_ok=True)
    witnesses = {}
    checks = []

    def stage(schema, data, expected=None):
        key = schema, data
        if key not in witnesses:
            path = folder / f"{len(witnesses)}.xml"
            path.write_bytes(data)
            witnesses[key] = path
        if expected is not None:
            checks.append((witnesses[key], expected))
        return witnesses[key]

    cases = list(candidates(rows, catalog(rows), stage))
    inputs = sorted((xsd, file) for (xsd, _), file in witnesses.items())
    witnesses.clear()
    manifest = folder / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as out:
        for schema, path in inputs:
            print(schema, path, "-", "-", "-", "conversion", sep="\t", file=out)
    judgments = {}
    with (folder / "controls.tsv").open("w", encoding="utf-8") as out:
        for (schema, path), result in zip(
            inputs, verdicts(root, manifest), strict=True
        ):
            judgments[path] = result
            print(schema, path, result == "valid", sep="\t", file=out)
    for path, expected in checks:
        assert (judgments[path] == "valid") == expected, (path, judgments[path])
    directions = set()
    with (root / "conversions.tsv").open("w", encoding="utf-8") as out:
        for source, old, phase, new, reference, mode in cases:
            if mode in {"valid", "foreign"}:
                mode = classify(judgments[reference], mode == "valid")
            if mode == "preserve":
                directions.add((old.version, new.version))
            if mode == "required":
                assert judgments[reference] != "valid"
            print(
                source,
                old.version,
                phase,
                old.release,
                new.version,
                reference,
                mode,
                sep="\t",
                file=out,
            )
    assert directions == set(permutations(("3.1", "3.2", "3.3", "3.4"), 2))


def rows_of(path):
    for line in path.read_text(encoding="utf-8").splitlines():
        yield line.split("\t")


def distinct(controls):
    for _, group in groupby(sorted(controls), key=lambda row: row[0]):
        seen = {}
        for schema, file, verdict in group:
            data = Path(file).read_bytes()
            if data in seen:
                assert seen[data] == verdict, file
            else:
                seen[data] = verdict
                yield schema, file, verdict


def audit(root, verdicts):
    folder = root / "conversion"
    dest = folder / "audit"
    dest.mkdir(exist_ok=True)
    controls = list(rows_of(folder / "controls.tsv"))
    schemas = {file: xsd for xsd, file, _ in controls}
    cases = []
    for index, row in enumerate(rows_of(root / "conversions.tsv")):
        source, _, _, _, target, reference, mode = row
        if mode == "missing":
            continue
        result = gaeb.Document(Path(source).read_bytes()).convert(target)
        path = dest / f"{index}.xml"
        path.write_bytes(result.document.to_bytes())
        status = "open" if result.open else "loss" if result.losses else "no-loss"
        cases.append(
            (schemas[reference], path, source, target, status, mode, reference)
        )
    cases.sort()
    manifest = dest / "cases.tsv"
    with manifest.open("w", encoding="utf-8") as out:
        for row in cases:
            print(*row, sep="\t", file=out)
    counts = Counter()
    with (dest / "results.tsv").open("w", encoding="utf-8") as out:
        for row, result in zip(cases, verdicts(root, manifest), strict=True):
            schema, path, _, _, status, _, _ = row
            print(*row, result, sep="\t", file=out)
            counts[status, result.split("\t")[0]] += 1
            controls.append([schema, str(path), str(result == "valid")])
    with (folder / "schema.tsv").open("w", encoding="utf-8") as out:
        for row in distinct(controls):
            print(*row, sep="\t", file=out)
    print("Converted XSD verdicts", counts, flush=True)


def check_schemas(root):
    controls = rows_of(root / "conversion" / "schema.tsv")
    for xsd, group in groupby(controls, key=lambda row: row[0]):
        schema = gaeb.Schema(xsd)
        for _, path, verdict in group:
            errors = schema.validate(gaeb.Document(Path(path).read_bytes()))
            assert (not errors) == (verdict == "True"), (path, errors)
            assert all(e.line and e.column and e.code for e in errors), path


ORDER_NAMES = (
    (b"CostumerInfo", b"CustomerInfo"),
    (b"CustumerArtNo", b"CustomerArtNo"),
    (b"Costumer", b"Customer"),
    (b"CostumerSubNo", b"CustomerSubNo"),
)


def order_data(data, version):
    if version == "3.1":
        data = data.replace(b"</SupplierInfo>", b"<TaxNo/><RegNo/></SupplierInfo>")
    for old, new in ORDER_NAMES:
        before, after = (old, new) if version == "3.1" else (new, old)
        for tag in (b"<%s>", b"</%s>"):
            data = data.replace(tag % before, tag % after)
    return data


def structural(data, version, output):
    def address(match):
        value = match.group()
        if b"<Street" not in value:
            value = value.replace(b"<PCode>", b"<Street/><PCode>")
        if b"<City" not in value:
            value = value.replace(b"</PCode>", b"</PCode><City/>")
        return value

    if output.phase in {"93", "94", "96", "97"} and "3.1" in (output.version, version):
        data = order_data(data, version)
    if version == "3.1":
        # The X84 contractor and product addresses survive the 3.2 restrictions.
        party = rb"<(?:CTR|Product)>\s*" if output.phase == "84" else b""
        data = re.sub(
            party + rb"<Address>.*?</Address>", address, data, flags=re.DOTALL
        )
        if output.phase != "84":
            data = enrich(data).replace(
                b"</Description><QtyTBD>",
                b"</Description><QtySpec>Yes</QtySpec><QtyTBD>",
            )
    if version == "3.4" and output.version in {"3.1", "3.2", "3.3"}:
        data = re.sub(
            rb"</LblBank>(?=<(?:BIC|IBAN|/Bank)>)", b"</LblBank><BRNo/><AcctNo/>", data
        )
    if output.version == "3.1" and output.phase != "84":
        data = complete_text(data)
    return bytes(data)


def retained(raw, projected, result, context, version):
    expected = bytearray(projected)
    source = bytearray(raw)
    end = len(raw)
    if result.document.phase in {"93", "94", "96", "97"}:
        # tgInvoiceInfo has no shared field across the 3.1 boundary.
        crossed = "3.1" in (version, result.document.version)
        invoices = [
            loss for loss in result.losses if loss.path == "/GAEB/Order/InvoiceInfo"
        ]
        assert len(invoices) == (raw.count(b"<InvoiceInfo>") if crossed else 0), context
        assert all("tgInvoiceInfo" in loss.reason for loss in invoices), context
        names = {name.decode() for pair in ORDER_NAMES for name in pair}
        assert not any(loss.path.split("/")[-1] in names for loss in result.losses), (
            context
        )
    for loss in reversed(result.losses):
        i = loss.offset
        j = i + len(loss.original)
        assert loss.path and loss.reason and i < j <= end, context
        assert raw[i:j] == loss.original, context
        # The namespace precedes these fields. Version and VersDate have fixed width.
        shift = len(projected) - len(raw)
        assert projected[i + shift : j + shift] == loss.original, context
        substitute = (
            b"miscellaneous"
            if loss.path.endswith("/Ctlg/CtlgType")
            and not loss.original.startswith(b"<")
            else b""
        )
        expected[i + shift : j + shift] = substitute
        source[i:j] = substitute
        end = i
    assert result.document.to_bytes() == structural(
        expected, version, result.document
    ), context
    return structural(source, version, result.document)


SINGLE_LOSSES = {
    "iban": ("/GAEB/Award/OWN/Address/Bank/IBAN", IBAN),
    "lots": ("/GAEB/Award/BoQ/LotGrp", LOT),
    "split": ("/GAEB/Award/BoQ/BoQBody/Itemlist/Item/QtySplit", WHOLE),
    "quantity": ("/GAEB/Award/BoQ/BoQBody/Itemlist/Item/Qty", b"<Qty>001.200</Qty>"),
    "modifier": ("/GAEB/Order/OrderInfo/PriceModification", EMPTY_MODIFIER),
    "currency": ("/GAEB/Order/OrderInfo/Cur", b"<![CDATA[EUR]]>"),
}


def check_open_order(result, mode, context):
    if mode == "orderopen":
        assert [(d.code, d.message) for d in result.open] == [
            ("gaeb.required", f"missing /GAEB/Order/{field}")
            for field in ("OrderInfo/Inquiry", "OrderItem/Qty", "OrderItem/QU")
        ], context
        assert [(loss.path, loss.original) for loss in result.losses] == [
            ("/GAEB/Order/OrderItem/OrderPosNo", ORDER_NUMBER)
        ], context
    else:
        code, field = (
            ("gaeb.length", "/PrjInfo/NamePrj")
            if mode == "longname"
            else ("gaeb.currency", "/OrderInfo/Cur")
        )
        assert not result.losses and len(result.open) == 1, context
        issue = result.open[0]
        assert issue.code == code and field in issue.message, context


def check_catalogue(result, context):
    assert not result.open, context
    assert tuple(loss.original for loss in result.losses) == CUSTOM_TYPES, context
    assert all(
        loss.path.endswith("/Ctlg/CtlgType") and "miscellaneous" in loss.reason
        for loss in result.losses
    ), context


def check_report(result, mode, context):
    if mode in {
        "preserve",
        "labels",
        "complements",
        "agreement",
        "description",
        "bank",
    }:
        assert not result.losses and not result.open, context
    elif mode in SINGLE_LOSSES:
        assert not result.open, context
        assert [(loss.path, loss.original) for loss in result.losses] == [
            SINGLE_LOSSES[mode]
        ], context
    elif mode in {"orderopen", "currencyopen", "longname"}:
        check_open_order(result, mode, context)
    elif mode in {"annotated", "linked", "splitopen"}:
        assert result.open and not result.losses, context
    elif mode == "required":
        assert not result.losses and any(
            "BoQ" in d.message and d.line and d.column for d in result.open
        ), context
    elif mode == "catalogue":
        check_catalogue(result, context)
    elif mode in {"outline", "outlineopen"}:
        check_outline(result, mode, context)
    elif mode == "forbidden":
        assert result.losses, context
    elif mode != "project":
        path = "/GAEB/@xml:space" if mode.encode() == SPACE else "/GAEB/PrjInfo/PrjID"
        assert [(loss.path, loss.original) for loss in result.losses] == [
            (path, mode.encode())
        ], context
        assert not result.open, context


def check_case(verdict, source, version, phase, release, target, reference, mode):
    raw = Path(source).read_bytes()
    doc = gaeb.Document(raw)
    context = source, target
    if mode == "missing":
        try:
            doc.convert(target)
        except ValueError as exc:
            assert phase in str(exc) and target in str(exc), (context, exc)
            return
        raise AssertionError(context)
    result = doc.convert(target)
    assert doc.to_bytes() == raw, context
    output = result.document
    path, valid = verdict
    assert output.to_bytes() == path.read_bytes(), context
    assert (not result.open) == valid, context
    assert all(d.line and d.column and d.code for d in result.open), context
    assert (output.version, output.phase) == (target, phase), context
    assert all(
        d.code != "gaeb.extension"
        for d in result.open
        if (version, phase, mode) == ("3.1", "84", "forbidden")
    ), context
    check_report(result, mode, context)
    upgrade = version == "3.1" and phase != "84"
    kept = retained(raw, Path(reference).read_bytes(), result, context, version)
    back = output.convert_release(version, release)
    if upgrade:
        expected = [
            (f"/GAEB/Award/BoQ/BoQInfo/{name.decode()}/@Type", UNKNOWN)
            for name, _ in LABEL.findall(raw)
        ]
        actual = [
            (loss.path, loss.original)
            for loss in back.losses
            if "/LblUPComp" in loss.path
        ]
        assert actual == expected, context
    if mode in {
        "agreement",
        "annotated",
        "linked",
        "currencyopen",
        "splitopen",
        "longname",
        "orderopen",
    }:
        assert not back.open and not back.losses, context
        expected = raw.replace(ORDER_NUMBER, b"") if mode == "orderopen" else raw
        assert back.document.to_bytes() == expected, context
    elif mode == "quantity":
        assert not back.open, context
        assert [(loss.path, loss.original) for loss in back.losses] == [
            (
                "/GAEB/Award/BoQ/BoQBody/Itemlist/Item/SubDescr/QtySpec",
                b"<QtySpec>Yes</QtySpec>",
            )
        ], context
    elif mode == "labels":
        assert len(back.losses) == 6 and not back.open, context
        assert back.document.to_bytes() == raw, context
    elif mode not in {"project", "forbidden"}:
        assert not back.losses, context
    retained(output.to_bytes(), kept, back, context, target)


def check(root):
    counts = Counter()
    judgments = {
        int(Path(row[1]).stem): (Path(row[1]), row[7] == "valid")
        for row in rows_of(root / "conversion/audit/results.tsv")
    }
    for i, fields in enumerate(rows_of(root / "conversions.tsv")):
        check_case(judgments.get(i), *fields)
        counts[fields[-1] if fields[-1].isalpha() else "loss"] += 1
    assert all(
        counts[mode]
        for mode in (
            "preserve",
            "forbidden",
            "loss",
            "missing",
            "required",
            "outline",
            "outlineopen",
            "labels",
            "lots",
            "split",
            "splitopen",
            "linked",
            "currency",
            "currencyopen",
            "longname",
            "orderopen",
            "catalogue",
            "complements",
            "agreement",
            "description",
            "modifier",
            "annotated",
            "bank",
            "iban",
            "quantity",
        )
    )
    check_schemas(root)
    print("Version conversions", counts)
