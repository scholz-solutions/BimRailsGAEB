"""The round-trip requirement: Canonical XML 2.0 with its default settings.

Canonical XML 2.0 gives every XML content one spelling: comments are dropped,
text is trimmed of leading and trailing whitespace and prefixes stay as
written. Every output of the library has this spelling, so an input that
already has it comes back byte for byte. The Python standard library
implements the form independently of the code under test.
"""

import io
import xml.etree.ElementTree as StdET
from pathlib import Path

from lxml import etree as ET

# XML 1.0 §2.3 S: the whitespace Canonical XML 2.0 trims, not a no-break space.
XML_SPACE = " \t\r\n"


def canonical(xml: bytes) -> str:
    """Canonical XML 2.0 of a document or fragment, default settings."""
    return StdET.canonicalize(
        from_file=io.BytesIO(xml),
        with_comments=False,
        strip_text=True,
        rewrite_prefixes=False,
    )


def canonical_file(source: Path, target: Path) -> None:
    """Write Canonical XML 2.0 of the file `source` to `target`, streaming."""
    with target.open("w", encoding="utf-8") as out:
        StdET.canonicalize(
            from_file=source,
            out=out,
            with_comments=False,
            strip_text=True,
            rewrite_prefixes=False,
        )


def same(left: bytes, right: bytes) -> bool:
    """Whether two documents are equal under the round-trip requirement."""
    return canonical(left) == canonical(right)


def subtree(node: ET._Element) -> str:
    """Canonical form of one element with the namespaces it inherits."""
    return canonical(ET.tostring(node))
