"""Reproducible mutations of independently generated GAEB instances."""

import random

UNPARSABLE = frozenset({"utf8", "truncated", "entity"})


def mutations(data, phase):
    # First line is wholly ASCII. The invalid byte is placed at a different
    # character column in each document, after a multi-byte Unicode scalar.
    rng = random.Random(data)
    spaces = rng.randrange(2, 24)
    prefix = b"<!--\xc3\xa4" + b" " * spaces
    yield "utf8", data.replace(b"\n", b"\n" + prefix + b"\xff-->\n", 1)
    yield "truncated", data[: rng.randrange(1, data.index(b"</GAEB>"))]
    declaration = (
        b'<!DOCTYPE GAEB [<!ENTITY ext SYSTEM "https://example.invalid/blocked">]>'
    )
    yield "entity", declaration + data.replace(b"<Date>", b"<Date>&ext;", 1)
    xsi = b'xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"'
    namespace = data.split(b'xmlns="', 1)[1].split(b'"', 1)[0]
    hint = (
        b'xsi:schemaLocation="' + namespace + b' https://example.invalid/blocked.xsd"'
    )
    yield "hint", data.replace(b"<GAEB ", b"<GAEB " + xsi + b" " + hint + b" ", 1)
    if phase == "84":
        # XML Schema Part 2 §3.3.8, ID is an NCName. Put a second
        # attribute before ID to distinguish attribute location from tag.
        tag = data.rindex(b"<", 0, data.index(b' ID="id1"'))
        comment = b"<!--" + "ä€𐍈".encode() * rng.randrange(120, 240) + b"-->"
        data = data[:tag] + comment + data[tag:]
        yield (
            "invalid-id",
            data.replace(b' ID="id1"', b' xmlns:a="urn:id" ID="bad id"', 1),
        )
