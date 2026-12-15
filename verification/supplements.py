"""GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3 and tgCOInfo/tgCONo."""

from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET
from profiles import entries
from renumber import oz
from tender import DATE, KEY, PRICES, PROGRAM, name, xml

CHANGES = {
    "1.30.10.10": ("1", "Approved"),
    "1.30.10.20": ("1", "ObjToRecj"),
    "1.30.10.30": ("1", "Rejected"),
    "1.30.10.40": ("1", "FormAckn"),
    "1.30.20.10": ("998", "Withdrawn"),
    "1.30.20.20": ("2", "Approved"),
    "1.30.20.60": ("0", "Approved"),
    "1.30.20.70": ("999", "Approved"),
    "1.30.30.20": ("3", "Approved"),
    "1.30.30.30": ("3", "Approved"),
}
SELECT = ("1.30.10.10", "1.30.10.30", "1.30.10.40", "1.30.20.10")


def lines(doc):
    return {oz(n): n for n in doc.iter("{*}Item", "{*}MarkupItem")}


# GAEB X83 tgLotGrp requires at least one RefLotNo per retained group.
def lot_groups(source):
    bill = source.find(".//{*}BoQ")
    level = bill.find("{*}BoQInfo/{*}BoQBkdn")
    level.find("{*}Type").text = "Lot"
    if (label := level.find("{*}LblBoQBkdn")) is not None:
        level.remove(label)
    ns = ET.QName(source).namespace
    lots = bill.findall("{*}BoQBody/{*}BoQCtgy")[:2]
    for letter, lot in zip("AB", lots, strict=True):
        group = ET.SubElement(bill, f"{{{ns}}}LotGrp", ID="group" + letter)
        ET.SubElement(group, f"{{{ns}}}LotGrNo").text = letter
        ET.SubElement(group, f"{{{ns}}}RefLotNo", IDRef=lot.get("ID"))
    return lots[1]


def contract(path, header):
    source = xml(path.read_bytes())
    profile = xml(header.read_bytes())
    for name_ in ("Version", "VersDate"):
        field = "{*}GAEBInfo/{*}" + name_
        source.find(field).text = profile.findtext(field)
    ns = ET.QName(source).namespace
    info = source.find(".//{*}AwardInfo")
    for number in ("1", "2", "998"):
        change = ET.SubElement(info, f"{{{ns}}}COInfo")
        for tag, value in (
            ("CONo", number),
            ("COPhase", "SupplAgree"),
            ("COStatus", "Approved"),
            ("COInit", "Owner"),
            ("RefBoQCOInfo", "LV & " + number),
            ("CODate", "2010-03-19"),
        ):
            ET.SubElement(change, f"{{{ns}}}{tag}").text = value
    other = lot_groups(source)
    for body in list(source.iter("{*}BoQBody")):
        if other in body.iterancestors():
            continue
        body[:] = [
            c
            for c in body
            if c is other
            or name(c) == "Itemlist"
            or (
                name(c) == "BoQCtgy"
                and oz(c) in {"1", "1.30", "1.30.10", "1.30.20", "1.30.30"}
            )
        ]
    positions = lines(source)
    remote = positions["1.30.30.40"]
    remote.getparent().remove(remote)
    for key, (number, status) in CHANGES.items():
        node = positions[key]
        start = int(node.find("{*}MarkupIt") is not None)
        for tag, value in (("COStatus", status), ("CONo", number)):
            n = ET.Element(f"{{{ns}}}{tag}")
            n.text = value
            node.insert(start, n)
    return ET.tostring(source, encoding="utf-8").replace(
        ns.encode(), ET.QName(profile).namespace.encode(), 1
    )


def issue(doc, version, ids):
    key = None if version == "3.1" else KEY
    return doc.request_supplement(DATE, PROGRAM, items=ids, boq_id=key)


def verify(before, after, ids):
    version = before.findtext("{*}GAEBInfo/{*}Version")
    assert {name(n): n.text for n in after.find("{*}GAEBInfo")} == {
        "Version": version,
        "VersDate": before.findtext("{*}GAEBInfo/{*}VersDate"),
        "Date": DATE,
        "ProgSystem": PROGRAM,
    }
    assert after.findtext(".//{*}AwardInfo/{*}BoQID") == (
        None if version == "3.1" else KEY
    )
    assert after.findtext(".//{*}NamePrj") == before.findtext(".//{*}NamePrj")
    chosen = {oz_: item for oz_, item in lines(before).items() if item.get("ID") in ids}
    actual = lines(after)
    assert list(actual) == list(chosen)
    assert not any(
        name(n) in PRICES | {"CTR", "BidComm", "CODate"} for n in after.iter("*")
    )
    for key, item in actual.items():
        original = chosen[key]
        assert item.attrib == original.attrib
        assert item.findtext("{*}CONo") == CHANGES[key][0]
        assert item.findtext("{*}COStatus") == "Filed"
        for field in ("Qty", "QU", "MarkupType", "MarkupIt"):
            assert item.findtext("{*}" + field) == original.findtext("{*}" + field)
        assert list(item.find("{*}Description").itertext()) == list(
            original.find("{*}Description").itertext()
        )
    if "1.30.30.30" in chosen:
        ref = actual["1.30.30.30"].find(".//{*}RefItem")
        assert ref.get("IDRef") == actual["1.30.30.20"].get("ID")
    first = before.find(".//{*}BoQBody/{*}BoQCtgy").get("ID")
    assert [
        (g.get("ID"), [ref.get("IDRef") for ref in g.findall("{*}RefLotNo")])
        for g in after.iter("{*}LotGrp")
    ] == ([("groupA", [first])] if ids else [])
    groups = {".".join(k.split(".")[:d]) for k in chosen for d in (1, 2, 3)}
    assert {oz(n) for n in after.iter("{*}BoQCtgy")} == groups
    expected = {CHANGES[k][0] for k in chosen} & {"1", "2", "998"}
    headers = after.findall(".//{*}AwardInfo/{*}COInfo")
    assert sorted(h.findtext("{*}CONo") for h in headers) == sorted(expected)
    for h in headers:
        assert h.findtext("{*}COPhase") == "CallChangOrder"
        assert h.findtext("{*}COStatus") == "Filed"
        assert h.findtext("{*}COInit") == "Owner"
        assert h.findtext("{*}RefBoQCOInfo") == "LV & " + h.findtext("{*}CONo")


def variants(path, version, out):
    raw = path.read_bytes()
    source = xml(raw)
    doc = gaeb.Document(raw)
    numbers = {k: n.get("ID") for k, n in lines(source).items()}
    banned = ",".join(
        numbers[k] for k in ("1.30.20.30", "1.30.20.60", "1.30.20.70", "1.30.30.30")
    )
    for mode, keys in (
        ("both", SELECT),
        ("one", SELECT[-1:]),
        ("linked", ("1.30.30.20", "1.30.30.30")),
        ("empty", ()),
    ):
        ids = [numbers[k] for k in keys]
        target = out / f"{path.stem}-{mode}.X83"
        data = issue(doc, version, ids).document.to_bytes()
        verify(source, xml(data), ids)
        target.write_bytes(data)
        yield target, ",".join(ids) or "-", banned


def sources(root, rows):
    published = {
        p.parent.name: p
        for _, p, _, h, _, k, _ in rows
        if h == "86"
        and k == "foreign"
        and (
            p.parent.name == "42" and "-001" in p.name or p.parent.name in {"49", "68"}
        )
    }
    targets = {x.parent.name: x for x, _, p, *_ in entries(root / "files") if p == "83"}
    for x, p, v, h, _, kind, good in rows:
        if h == "86" and kind == "valid" and good:
            yield (
                x,
                targets[x.parent.name],
                v,
                published[{"3.1": "42", "3.2": "68"}.get(v, "49")],
                p,
            )


def run(root, rows, verdicts):
    out = root / "supplements"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for x, y, v, p, header in sources(root, rows):
            path = out / f"{x.parent.name}.X86"
            path.write_bytes(contract(p, header))
            print(x, path, v, "86", "Award", "supplement", sep="\t", file=probe)
            for target, ids, banned in variants(path, v, out):
                print(y, target, v, "83", "Award", "supplement", sep="\t", file=probe)
                print(x, y, path, target, v, ids, banned, sep="\t", file=cases)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 25, answers


def reject(doc, version, ids, banned):
    errors = ["phase.id", *["phase.supplement"] * 3, "phase.reference"]
    for key, code in zip(["unknown", *banned.split(",")], errors, strict=True):
        try:
            issue(doc, version, [*ids, key])
        except ValueError as exc:
            assert code in str(exc)
        else:
            raise AssertionError(key)


def check(root):
    cases = (root / "supplements/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 20
    schema = cache(gaeb.Schema)
    for row in cases:
        x, y, path, target, v, keys, banned = row.split("\t")
        raw = Path(path).read_bytes()
        doc = gaeb.Document(raw)
        ids = keys.split(",") if keys != "-" else []
        if len(ids) == 4:
            reject(doc, v, ids, banned)
        result = issue(doc, v, ids[::-1])
        answer = result.document
        assert [d.code for d in result.open] == ([] if ids else ["phase.items"])
        assert (answer.version, answer.phase) == (v, "83")
        assert answer.to_bytes() == Path(target).read_bytes()
        assert not schema(Path(x)).validate(doc) and not schema(Path(y)).validate(
            answer
        )
        assert not answer.check_rules() and doc.to_bytes() == raw
    print(len(cases), "supplement invitations checked")
