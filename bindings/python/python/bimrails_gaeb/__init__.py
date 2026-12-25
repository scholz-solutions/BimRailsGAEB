"""Reads, edits and writes GAEB DA XML.

`from_xml` turns the bytes of a file into a `Document`, `to_xml` turns it back into XML.
All objects are immutable: a change returns a new document.
"""

from collections.abc import Callable
from typing import TypeVar

from bimrails_gaeb import _core
from bimrails_gaeb._core import *

__all__: list[str] = ["Error", "edit", "find_all"]
__all__ += _core.__all__

T = TypeVar("T")


class Error(ValueError):
    """A document cannot be read, written or changed. The text names the place."""


def edit(document: Document, kind: type[T], change: Callable[[T], T]) -> Document:
    """Changes every value of one class in the document, at any depth.

    Inner values are changed before the values that contain them. Calculated fields
    are not changed. For example, to raise the unit prices by 3 %::

        def increase(price: Price) -> Price:
            if price.unit is None:
                return price
            unit = Decimal(price.unit) * Decimal("1.03")
            return price.__replace__(unit=f"{unit:.2f}")

        document = edit(document, Price, increase)

    Args:
        document: The document. It is not changed.
        kind: A class of the model, e.g. `Item`.
        change: Takes a value and returns the new one.

    Raises:
        TypeError: `kind` is not a class of the model, or `change` returns a
            value of another class.
    """
    return _core._edit(document, kind, change)


def find_all(document: Document, kind: type[T]) -> tuple[T, ...]:
    """Returns all values of one class in the document, at any depth.

    Calculated fields are not searched. For the VAT of each rate, use
    `Totals.vat_parts`. For example, the items that still need a price::

        [item for item in find_all(document, Item) if item.price is None]

    Args:
        document: The document.
        kind: A class of the model, e.g. `Item`.

    Raises:
        TypeError: `kind` is not a class of the model.
    """
    return _core._find_all(document, kind)
