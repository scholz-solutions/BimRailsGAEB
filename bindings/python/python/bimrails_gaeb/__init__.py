"""Reads, edits and writes GAEB DA XML.

`Document.from_xml` turns the bytes of a file into a `Document`, `Document.to_xml` turns it
back into XML. A `WorkPackage` makes the next document, such as an order from tender and bid.
The documents and everything in them are immutable: a change returns a new document.
"""

from collections.abc import Callable
from typing import TypeVar

from bimrails_gaeb import _core
from bimrails_gaeb._core import *

__all__: list[str] = ["Error", "edit", "find_all"]
__all__ += _core.__all__
# `edit` and `find_all` below wrap them.
__all__.remove("_edit")
__all__.remove("_find_all")

P = TypeVar("P")
T = TypeVar("T")


class Error(ValueError):
    """A document cannot be read, written or changed. The text names the place."""


def edit(within: P, kind: type[T], change: Callable[[T], T]) -> P:
    """Changes every value of one class in a document or a part of it, at any depth.

    This includes `within` itself. Inner values are changed before the values that
    contain them. Calculated fields are not changed. For example, to raise the unit
    prices by 3 %::

        def increase(price: Price) -> Price:
            if price.unit is None:
                return price
            unit = Decimal(price.unit) * Decimal("1.03")
            return price.__replace__(unit=f"{unit:.2f}")

        document = edit(document, Price, increase)

    To change only one part of a document, use `edit` for this part too. For example, to
    fill in the first text complement of one item::

        def answer(complement: TextComplement) -> TextComplement:
            if complement.mark != "1":
                return complement
            return complement.__replace__(body=text, empty=None)

        def fill_in(item: Item) -> Item:
            return edit(item, TextComplement, answer) if item.id == item_id else item

        document = edit(document, Item, fill_in)

    A part has no amounts and no `full_number` after the change, until it is put into a
    document.

    Args:
        within: The document, or any object of the model. It is not changed.
        kind: A class of the model, e.g. `Item`.
        change: Takes a value and returns the new one.

    Raises:
        TypeError: `within` is no object of the model, `kind` is not a class of it, or
            `change` returns a value of another class.
    """
    return _core._edit(within, kind, change)


def find_all(within: object, kind: type[T]) -> tuple[T, ...]:
    """Returns all values of one class in a document or a part of it, at any depth.

    This includes `within` itself. Calculated fields are not searched. For the VAT of
    each rate, use `Totals.vat_parts`. For example, the items of a category::

        [item.full_number for item in find_all(category, Item)]

    Args:
        within: The document, or any object of the model, e.g. a `Category`.
        kind: A class of the model, e.g. `Item`.

    Raises:
        TypeError: `within` is no object of the model, or `kind` is not a class of it.
    """
    return _core._find_all(within, kind)
