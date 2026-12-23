"""Python bindings for the bimrails-gaeb Rust library."""

from bimrails_gaeb._core import Document, read_str, version, write_string

__all__ = ["Document", "read_str", "version", "write_string"]
