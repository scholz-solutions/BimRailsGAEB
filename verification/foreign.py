"""Expected profiles from the publisher's archives and file names."""

import subprocess
from pathlib import Path

from profiles import entries

# Even GAEB's 2009-12 example archive (34) contains the 2007-06 edition.
EARLY = {"34", "42", "86", "87", "88", "91", "92"}


def entry(catalog, source, version, phase):
    candidates = [row for row in catalog if row[1:3] == (version, phase)]
    if version == "3.1":
        old = source in EARLY
        archive = ("40" if old else "33") if phase == "84" else ("39" if old else "32")
        candidates = [row for row in candidates if row[0].parent.name == archive]
    elif phase == "31" and version == "3.3":
        archive = "15" if source == "sortsys" else "20"
        candidates = [row for row in candidates if row[0].parent.name == archive]
    ((schema, _, _, _, family),) = candidates
    return schema, family


def foreign(files):
    catalog = list(entries(files))
    versions = {
        **dict.fromkeys(["34", "42", "86", "87", "88", "91", "92"], "3.1"),
        **dict.fromkeys(
            ["28", "66", "67", "68", "71", "72", "76", "77", "82", "83"], "3.2"
        ),
        "bvbs-explanation": "3.2",
        **dict.fromkeys(["47", "48", "49", "52", "53", "57", "58", "62", "63"], "3.3"),
        # Both carport/MultiModel.xml manifests specify formatVersion="3.1".
        "billie-carport": "3.1",
        "dangl-avacloud": "3.2",
        "dangl-opencde": "3.2",
        "sortsys": "3.3",
    }
    for doc in sorted(files.glob("*/*")):
        if doc.name.startswith("._") or not doc.match("*.[Xx][0-9][0-9]*"):
            continue
        source = doc.parent.name
        version = versions[source]
        phase = doc.suffix[2:]
        schema, family = entry(catalog, source, version, phase)
        # OpenCDE's .x86 declares DP 86 in a DA80 namespace.
        kind = "namespace" if source == "dangl-opencde" else "foreign"
        yield schema, doc, version, phase, family, kind


def other_edition(samples, files):
    catalog = list(entries(files))
    for _, doc, version, phase, family, _ in samples:
        if doc.parent.name in EARLY:
            schema, _ = entry(catalog, None, version, phase)
            yield schema, doc, version, phase, family, "wrong-edition"


def reference_exports(root):
    subprocess.run(
        [
            "cargo",
            "run",
            "--locked",
            "--manifest-path",
            Path(__file__).with_name("ava") / "Cargo.toml",
            "--",
            root,
        ],
        check=True,
    )
    catalog = list(entries(root / "files"))
    schema, family = entry(catalog, "sortsys", "3.3", "86")
    yield schema, root / "ava/reconcile.X86", "3.3", "86", family, "reconcile"
    for number, version in (("71", "3.2"), ("52", "3.3")):
        schema, family = entry(catalog, None, version, "84")
        for column in range(3):
            yield (
                schema,
                root / "ava" / f"{number}-{column}.X84",
                version,
                "84",
                family,
                "foreign",
            )
    for number, version in (("58", "3.3"), ("77", "3.2"), ("dangl-avacloud", "3.2")):
        schema, family = entry(catalog, None, version, "83")
        yield schema, root / "ava" / f"{number}.X83", version, "83", family, "foreign"
