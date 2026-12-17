"""Hostile references and a run of every document operation on one input."""

import socket
import threading
from collections.abc import Callable, Generator
from contextlib import contextmanager
from pathlib import Path
from typing import NamedTuple

import bimrails_gaeb as gaeb
from check import located
from generate import Draw
from hypothesis import strategies as st
from lxml import etree as ET

XI = "http://www.w3.org/2001/XInclude"
XSI = "http://www.w3.org/2001/XMLSchema-instance"
# Replaced by an entity reference after serialization.
SLOT = "ENTITYSLOT"


class Listener:
    """A local TCP endpoint that records every connection attempt."""

    def __init__(self) -> None:
        self.server = socket.create_server(("127.0.0.1", 0))
        self.server.settimeout(0.05)
        self.port = self.server.getsockname()[1]
        self.connections = 0
        self.stopped = threading.Event()
        self.thread = threading.Thread(target=self._accept, daemon=True)
        self.thread.start()

    def _accept(self) -> None:
        while not self.stopped.is_set():
            try:
                client, _ = self.server.accept()
            except TimeoutError:
                continue
            self.connections += 1
            client.close()

    def url(self, name: str) -> str:
        return f"http://127.0.0.1:{self.port}/{name}"

    def close(self) -> None:
        self.stopped.set()
        self.thread.join()
        self.server.close()


@contextmanager
def listener() -> Generator[Listener]:
    endpoint = Listener()
    try:
        yield endpoint
    finally:
        endpoint.close()


class Hostile(NamedTuple):
    """Input with a reference the library must leave unresolved."""

    name: str
    raw: bytes
    # XML 1.0 §2.8: a document type declaration; the library refuses DTDs.
    dtd: bool


def laughs(levels: int = 4) -> str:
    parts = ['<!ENTITY l0 "lol">']
    parts += [f'<!ENTITY l{i} "{f"&l{i - 1};" * 10}">' for i in range(1, levels)]
    return "".join(parts)


def hostile(root: ET._Element, endpoint: Listener, secret: Path) -> list[Hostile]:
    """Insert each kind of external or expanding reference into a copy of `root`."""
    tree = ET.fromstring(ET.tostring(root))
    leaf = next(n for n in tree.iter("*") if not len(n) and n.text and n.text.strip())
    leaf.text = SLOT
    plain = ET.tostring(tree)
    name = ET.QName(tree).localname
    file = secret.as_uri()

    def doctype(subset: str, reference: str) -> bytes:
        body = plain.replace(SLOT.encode(), reference.encode())
        return f"<!DOCTYPE {name} {subset}>".encode() + body

    cases = [
        Hostile("internal entity", doctype('[<!ENTITY e "x">]', "&e;"), dtd=True),
        Hostile(
            "external entity",
            doctype(f'[<!ENTITY e SYSTEM "{endpoint.url("e")}">]', "&e;"),
            dtd=True,
        ),
        Hostile(
            "local file entity",
            doctype(f'[<!ENTITY e SYSTEM "{file}">]', "&e;"),
            dtd=True,
        ),
        Hostile(
            "external DTD", doctype(f'SYSTEM "{endpoint.url("d.dtd")}"', ""), dtd=True
        ),
        Hostile(
            "parameter entity",
            doctype(f'[<!ENTITY % p SYSTEM "{endpoint.url("p")}"> %p;]', ""),
            dtd=True,
        ),
        Hostile("billion laughs", doctype(f"[{laughs()}]", "&l3;"), dtd=True),
    ]
    return cases + linked(tree, endpoint, file)


def linked(tree: ET._Element, endpoint: Listener, file: str) -> list[Hostile]:
    """References without a DTD: XInclude and schema location hints."""
    cases = []
    namespace = str(ET.QName(tree).namespace)
    for label, href in (("remote", endpoint.url("x")), ("local file", file)):
        copy = ET.fromstring(ET.tostring(tree))
        ET.SubElement(copy, f"{{{XI}}}include", href=href, parse="text")
        cases.append(Hostile(f"{label} xi:include", restore(copy), dtd=False))
    for attribute, value in (
        ("schemaLocation", f"{namespace} {endpoint.url('s.xsd')}"),
        ("noNamespaceSchemaLocation", endpoint.url("n.xsd")),
    ):
        copy = ET.fromstring(ET.tostring(tree))
        copy.set(f"{{{XSI}}}{attribute}", value)
        cases.append(Hostile(f"xsi:{attribute}", restore(copy), dtd=False))
    return cases


def restore(tree: ET._Element) -> bytes:
    return ET.tostring(tree).replace(SLOT.encode(), b"x")


Outputs = list[str | bytes]


def attempt(outputs: Outputs, operation: Callable[[], object]) -> object:
    """Run one operation: any result or a GaebError, never a panic or crash."""
    try:
        result = operation()
    except gaeb.GaebError as error:
        located([error])
        outputs.append(error.message)
        return None
    outputs.append(repr(result))
    return result


def operations(doc: gaeb.Document, schema: gaeb.Schema, draw: Draw) -> Outputs:
    """Read, validate, model, check, convert, derive and edit one document."""
    outputs: Outputs = [doc.as_bytes(), repr(doc.diagnostics), repr(doc.decimals)]
    attempt(outputs, doc.to_bytes)
    outputs.extend(e.message for e in schema.validate(doc))
    for operation in (doc.check_rules, lambda: doc.differences(doc)):
        attempt(outputs, operation)
    versions = sorted({p.version for p in gaeb.profiles()})
    phases = sorted({p.phase for p in gaeb.profiles()})
    version = draw(st.sampled_from(versions))
    phase = draw(st.sampled_from(phases))
    for result in (
        attempt(outputs, lambda: doc.convert(version)),
        attempt(outputs, lambda: doc.derive(phase, "2026-01-01", "verification")),
    ):
        if isinstance(result, gaeb.Conversion | gaeb.Derivation):
            outputs.append(result.document.to_bytes())
    model = attempt(outputs, doc.model)
    if isinstance(model, gaeb.Award):
        edit(outputs, model, schema, draw)
    return outputs


def edit(outputs: Outputs, model: gaeb.Award, schema: gaeb.Schema, draw: Draw) -> None:
    editor = attempt(outputs, lambda: model.editor(schema))
    if not isinstance(editor, gaeb.Editor):
        return
    ids = [line.id for line in model.lines if line.id]
    if ids:
        target = draw(st.sampled_from(ids))
        element = attempt(outputs, lambda: editor.element(target))
        if isinstance(element, gaeb.Element):
            outputs.append(element.to_bytes())
        attempt(outputs, lambda: editor.remove(target))
    document = attempt(outputs, editor.document)
    if isinstance(document, gaeb.Document):
        outputs.append(document.to_bytes())
