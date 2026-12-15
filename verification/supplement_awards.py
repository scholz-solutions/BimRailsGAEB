"""GAEB 3.3/3.4 §4.6.3, X83 tgItem/tgMarkupItem and X86 tgCOStatus."""

from pathlib import Path

import awards
import bimrails_gaeb as gaeb
from award_pairs import change
from mapping_keys import reject_keys
from tender import DATE, PROGRAM, xml

CASES = (
    ("bvbs52-0", (("ID0F903EC0", "Approved"),)),
    ("bvbs52-0", (("ID0F903EC0", "Withdrawn"), ("ID14EF2450", "Rejected"))),
    ("2", (("position_1_0", "ObjToRecj"), ("position_1_1", "FormAckn"))),
    ("2", (("boq", "Approved"), ("section_1", "FormAckn"))),
)


def insert(raw, key, number, status):
    if key in {"boq", "section_1"}:
        closing = b"</LblBoQ>" if key == "boq" else b"</LblTx>"
        at = raw.index(closing) + len(closing)
    else:
        at = raw.index(b">", raw.index(f' ID="{key}"'.encode())) + 1
    fields = f"<CONo>{number}</CONo>"
    if status:
        fields += f"<COStatus>{status}</COStatus>"
    return raw[:at] + fields.encode() + raw[at:]


def samples(root, key, states, source):
    bvbs = key == "bvbs52-0"
    if bvbs:
        source = root / "markup_changes/12-1-Filed.X83"
    request = source.read_bytes()
    # The award tests already check these prices and totals against AVA data.
    full = draft = (root / f"awards/{key}-1.X86").read_bytes()
    if states[0][0] == "boq":
        info = b"<COInfo><CONo>1</CONo><COPhase>CallChangOrder</COPhase><COStatus>Filed</COStatus><COInit>Owner</COInit></COInfo>"
        issued = b"<COInfo><CONo>1</CONo><COPhase>SupplAgree</COPhase><COInit>Owner</COInit></COInfo>"
        request = request.replace(b"</AwardInfo>", info + b"</AwardInfo>")
        full = draft = full.replace(b"</AwardInfo>", issued + b"</AwardInfo>")
    for number, (name, status) in enumerate(states, 1):
        if not (bvbs and number == 1):
            request = insert(request, name, number, "Filed")
        full = insert(full, name, number, status)
        draft = insert(draft, name, number, None if number == len(states) else status)
    return request, full, draft


def run(root, verdicts):
    out = root / "supplement_awards"
    out.mkdir(exist_ok=True)
    records = {key: row for key, *row in awards.rows(root / "awards/cases.tsv")}
    schemas = {
        Path(x).parent.name: (x, y, version)
        for x, y, _, version, *_ in awards.rows(root / "preparation/cases.tsv")
    }
    probe = out / "probe.tsv"
    expected = []
    with (
        probe.open("w", encoding="utf-8") as stream,
        (out / "cases.tsv").open("w", encoding="utf-8") as log,
    ):
        for index, (key, states) in enumerate(CASES):
            source, bid, xsd, owner, _ = records[key]
            x83, x84, v = schemas[Path(xsd).parent.name]
            request, full, draft = samples(root, key, states, Path(source))
            path = "BoQCtgy/" if states[0][0] == "boq" else ""
            wrong, ns = change(full, "supplement", path + "CONo", "7")
            filed, ss = change(full, "supplement", path + "COStatus", "Filed")
            values = " ".join(f"{k}={s}" for k, s in states)
            print(index, key, bid, xsd, owner, values, ns, ss, sep="\t", file=log)
            print(x84, bid, v, "84", "Award", "bid", sep="\t", file=stream)
            expected.append(True)
            for name, data in (
                ("request", request),
                ("full", full),
                ("draft", draft),
                ("number", wrong),
                ("status", filed),
            ):
                schema, phase = (x83, "83") if name == "request" else (xsd, "86")
                path = out / f"{index}-{name}.X{phase}"
                path.write_bytes(data)
                print(schema, path, v, phase, "Award", name, sep="\t", file=stream)
                expected.append(name != "draft")
    for valid, answer in zip(expected, verdicts(root, probe), strict=True):
        assert (answer == "valid") == valid, answer


def rejections(request, offer, options, states, name):
    def award(values):
        return request.award_bid(offer, DATE, PROGRAM, supplements=values, **options)

    reject_keys(award, name, "Approved", "Rejected")
    for changes in ({"missing": "Approved"}, {name: "Filed"}):
        try:
            award(states | changes)
        except ValueError as exc:
            assert "phase.supplement" in str(exc)
        else:
            raise AssertionError(changes)


def check(root):
    out = root / "supplement_awards"
    cases = list(awards.rows(out / "cases.tsv"))
    assert len(cases) == 4
    for i, key, bid, xsd, _, values, ns, ss in cases:
        raw = (out / f"{i}-request.X83").read_bytes()
        quoted = Path(bid).read_bytes()
        request, offer = gaeb.Document(raw), gaeb.Document(quoted)
        schema = gaeb.Schema(Path(xsd))
        options = awards.decisions(xml(raw), key)
        states = dict(field.split("=") for field in values.split())
        assert not request.check_rules() and not request.check_bid(offer)
        partial = states.copy()
        name, _ = partial.popitem()
        for choice, expected in ((partial, "draft"), (states, "full")):
            result = request.award_bid(
                offer, DATE, PROGRAM, supplements=choice, **options
            )
            codes = [d.code for d in result.open if d.code != "phase.required"]
            assert codes == (["phase.supplement"] if expected == "draft" else [])
            doc = result.document
            assert doc.to_bytes() == (out / f"{i}-{expected}.X86").read_bytes()
            assert bool(schema.validate(doc)) == (expected == "draft")
        assert (
            not result.open
            and not doc.check_rules()
            and not request.check_award(offer, doc)
        )
        awards.verify(
            xml(raw),
            xml(quoted),
            xml(doc.to_bytes()),
            options,
            awards.reference(root, key, xml(raw)),
        )
        for field, site in (("number", ns), ("status", ss)):
            wrong = gaeb.Document((out / f"{i}-{field}.X86").read_bytes())
            assert not schema.validate(wrong)
            issues = request.check_award(offer, wrong)
            assert [(e.code, f"{e.line}:{e.column}") for e in issues] == [
                ("award.supplement", site)
            ]
        rejections(request, offer, options, states, name)
        assert request.to_bytes() == raw and offer.to_bytes() == quoted
