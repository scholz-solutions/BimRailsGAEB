"""GAEB 3.1 §5.1, 3.2 §§4.6.17–18, 3.3/3.4 §§4.6.18–19."""

from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from award_pairs import locations
from awards import rows
from lxml import etree as ET
from tender import xml


def record(out, label, request, bid, code, field):
    left = out / (label + ".X83")
    right = out / (label + ".X84")
    left.write_bytes(ET.tostring(request, encoding="utf-8"))
    data = ET.tostring(bid, encoding="utf-8")
    right.write_bytes(data)
    site = locations(data, bid)[field] if field is not None else "-"
    return left, right, f"{code}@{site}" if code else "-"


def project_id(tree, value):
    project = tree.find("{*}PrjInfo")
    field = ET.Element(f"{{{ET.QName(project).namespace}}}PrjID")
    field.text = value
    project.find("{*}NamePrj").addnext(field)
    return field


def cases(out, key, version):
    base = out.parent / "markup" / key
    request = xml(base.with_suffix(".X83").read_bytes())
    original = base.with_suffix(".X84").read_bytes()
    # Project currency is informative. Only AwardInfo/Cur binds all prices.
    request.find("{*}PrjInfo/{*}Cur").text = "USD"
    yield record(out, key + "-project", request, xml(original), "", None)
    for change in ("missing", "changed"):
        bid = xml(original)
        info = bid.find("{*}Award/{*}AwardInfo")
        field = info.find("{*}Cur")
        field.text = "USD"
        if change == "missing":
            info.remove(field)
            field = info
        yield record(out, key + change, request, bid, "bid.currency", field)
    if version in ("3.3", "3.4"):
        project_id(request, "a" * 32)
        for label, value in (
            ("equal", "a" * 32),
            ("other", "b" * 32),
            ("absent", None),
        ):
            bid = xml(original)
            field = project_id(bid, value) if value else bid.find("{*}PrjInfo")
            issue = "" if label == "equal" else "bid.project-id"
            yield record(out, key + label, request, bid, issue, field)


def commented(path, flag):
    tree = xml(Path(path).read_bytes())
    ns = ET.QName(tree).namespace
    project = ET.Element(f"{{{ns}}}PrjInfo")
    tree.find("{*}GAEBInfo").addnext(project)
    ET.SubElement(project, f"{{{ns}}}NamePrj").text = "Project"
    if flag:
        ET.SubElement(project, f"{{{ns}}}BidCommPerm").text = flag
    return tree


def permissions(out, source, reply):
    # GAEB 3.1 §2.8.2.10, 3.2 §4.6.12, 3.3/3.4 §4.6.13.
    # Only the client can enable bidder comments, in the invitation.
    for original, returned in (
        ("Yes", "Yes"),
        ("No", "No"),
        ("No", "Yes"),
        (None, "Yes"),
    ):
        name = f"{Path(source).stem}-{original}-{returned}"
        left = out / (name + ".X83")
        right = out / (name + ".X85")
        a = commented(source, original)
        b = commented(reply, returned)
        left.write_bytes(ET.tostring(a, encoding="utf-8"))
        raw = ET.tostring(b, encoding="utf-8")
        right.write_bytes(raw)
        field = b.find("{*}PrjInfo/{*}BidCommPerm")
        expected = "-"
        if original != "Yes" and returned == "Yes":
            expected = "bid.comment-permission@" + locations(raw, b)[field]
        yield left, right, expected


def pairs(root, out):
    invitations = {}
    for key, v, x, y, _ in rows(root / "markup/cases.tsv"):
        if key.endswith("-listed"):
            invitations[key.split("-")[0]] = x
            for left, right, expected in cases(out, key, v):
                yield x, left, y, right, v, "84", expected
    for schema, reply, v, source, _, mode, _ in rows(root / "alternatives/cases.tsv"):
        if mode != "full" or "sortsys" in reply:
            continue
        for left, right, expected in permissions(out, source, reply):
            yield invitations[Path(source).stem], left, schema, right, v, "85", expected
        tree = xml(Path(reply).read_bytes())
        field = tree.find("{*}Award/{*}AwardInfo/{*}Cur")
        field.text = "USD"
        data = ET.tostring(tree, encoding="utf-8")
        path = out / Path(reply).name
        path.write_bytes(data)
        yield (
            "-",
            source,
            schema,
            path,
            v,
            "85",
            "bid.currency@" + locations(data, tree)[field],
        )


def run(root, verdicts):
    out = root / "bid_headers"
    out.mkdir(exist_ok=True)
    tests = list(pairs(root, out))
    assert len(tests) == 46
    manifest = out / "probe.tsv"
    with (
        (out / "cases.tsv").open("w", encoding="utf-8") as stream,
        manifest.open("w", encoding="utf-8") as probes,
    ):
        for x, left, y, right, v, phase, expected in tests:
            print(left, right, phase, expected, sep="\t", file=stream)
            if x != "-":
                print(x, left, v, "83", "Award", "header", sep="\t", file=probes)
            print(y, right, v, phase, "Award", "header", sep="\t", file=probes)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 87, [a for a in answers if a != "valid"][:3]


def check(root):
    out = root / "bid_headers"
    schemas = cache(gaeb.Schema)
    for schema, path, *_ in rows(out / "probe.tsv"):
        assert not schemas(Path(schema)).validate(
            gaeb.Document(Path(path).read_bytes())
        )
    tests = list(rows(out / "cases.tsv"))
    assert len(tests) == 46
    for left, right, phase, expected in tests:
        request, reply = (gaeb.Document(Path(p).read_bytes()) for p in (left, right))
        issues = (
            request.check_bid(reply)
            if phase == "84"
            else request.check_alternative(reply)
        )
        assert [f"{i.code}@{i.line}:{i.column}" for i in issues] == (
            [] if expected == "-" else [expected]
        ), (right, issues)
        if phase == "84" and issues:
            rejected(request, reply, issues[0].code, right)


def rejected(request, reply, code, right):
    for operation, arg in (
        (request.bid_totals, reply),
        (request.compare_bids, [reply]),
    ):
        try:
            operation(arg)
        except ValueError as exc:
            assert code in str(exc)
        else:
            raise AssertionError(right)
