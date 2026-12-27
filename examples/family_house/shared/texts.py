"""Texts, with a gap for an answer if the bidder has to name something."""

import bimrails_gaeb as gaeb


def text(content: str) -> gaeb.Text:
    """A text without formatting."""
    return gaeb.Text.from_str(content)


def describe(outline: str, detail: str, question: str = "") -> gaeb.Description:
    """The short and the long text of an item, with a gap for an answer of the bidder."""
    short = gaeb.Text(content=(gaeb.TextNode.Text(text(outline)),))
    long: tuple[gaeb.TextNode, ...] = (gaeb.TextNode.Text(text(detail)),)
    if question:
        gap = gaeb.TextComplement(
            mark="1",
            completed_by="Bidder",
            empty="Yes",
            caption=text(question),
            body=text(""),
        )
        long += (gaeb.TextNode.Complement(gap),)
    return gaeb.Description(outline=short, detail=gaeb.Text(content=long))
