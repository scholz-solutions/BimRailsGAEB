"""Type stubs for the native extension module."""

from typing import final

@final
class Document:
    """A GAEB document read into the central model."""

def read_str(text: str) -> Document:
    """Read a GAEB XML document of any version.

    Raises:
        ValueError: The text is not well-formed XML, or its version or phase
            is missing or unknown.
    """

def version() -> str:
    """Return the version of the underlying Rust crate."""

def write_string(document: Document) -> str:
    """Write a document as GAEB XML in its version and phase.

    Raises:
        ValueError: The XML schema of the version and phase does not allow
            the content.
    """
