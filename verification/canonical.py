"""The round-trip requirement: Canonical XML 2.0 without comments.

Written documents need not equal their input byte for byte. They must have
the same canonical form, with comments ignored, whitespace kept and prefixes
as written. The Python standard library implements this form independently
of the code under test.
"""

import io
import xml.etree.ElementTree as StdET

from lxml import etree as ET


def canonical(xml: bytes) -> str:
    """Canonical XML 2.0 of a document or fragment, without comments."""
    return StdET.canonicalize(
        from_file=io.BytesIO(xml),
        with_comments=False,
        strip_text=False,
        rewrite_prefixes=False,
    )


def same(left: bytes, right: bytes) -> bool:
    """Whether two documents are equal under the round-trip requirement."""
    return canonical(left) == canonical(right)


def subtree(node: ET._Element) -> str:
    """Canonical form of one element with the namespaces it inherits."""
    return canonical(ET.tostring(node))
