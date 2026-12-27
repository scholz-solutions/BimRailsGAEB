"""The texts of an item."""

import bimrails_gaeb as gaeb

text = gaeb.Text.from_str


def describe(outline: str, detail: str, question: str = "") -> gaeb.Description:
    """The short and the long text. The bidder has to answer the question."""
    long = [gaeb.TextNode.Text(text(detail))]
    if question:
        gap = gaeb.TextComplement(
            mark="1",
            completed_by="Bidder",
            empty="Yes",
            caption=text(f"{question} "),
            body=text(""),
        )
        long.append(gaeb.TextNode.Complement(gap))
    return gaeb.Description(
        outline=gaeb.Text(content=(gaeb.TextNode.Text(text(outline)),)),
        detail=gaeb.Text(content=tuple(long)),
    )
