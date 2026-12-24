"""Reading, writing and transforming GAEB DA XML through a central model."""

from collections.abc import Callable
from typing import TypeVar

from bimrails_gaeb import _core
from bimrails_gaeb._core import *

T = TypeVar("T")


def edit(document: Document, kind: type[T], change: Callable[[T], T]) -> Document:
    """Changes every value of one class, wherever it is in the document.

    Values within others come first. Example, a price increase of 3 %::

        def increase(price: Price) -> Price:
            if price.unit is None:
                return price
            unit = Decimal(price.unit) * Decimal("1.03")
            return price.__replace__(unit=f"{unit:.2f}")

        document = edit(document, Price, increase)

    Args:
        document: The document; it stays as it is.
        kind: A class of the model, e.g. `Item`.
        change: Returns the new value for an old one.

    Raises:
        TypeError: `kind` is no class of the model, or `change` returns
            something else.
    """
    return _core.edit(document, kind, change)


def find(document: Document, kind: type[T]) -> tuple[T, ...]:
    """Returns all values of one class, wherever they are in the document.

    Example, the items that still need a price::

        [item for item in find(document, Item) if item.price is None]

    Args:
        document: The document.
        kind: A class of the model, e.g. `Item`.

    Raises:
        TypeError: `kind` is no class of the model.
    """
    return _core.find(document, kind)
