"""Uses the documents of the library as a program does: copy, change, write."""

import inspect
import operator
from collections.abc import Iterable, Iterator
from contextlib import suppress
from functools import cache
from typing import Any, NamedTuple

import bimrails_gaeb
from gaeb_schemas import XML_SPACE
from hypothesis import strategies as st

# Values next to the limits of the types of the schemas, and characters that
# XML cannot contain.
NEAR_MISSES = ["", "0", "-1", "7.5", "NaN", "x", "é", "2026-02-30", "9" * 20, "\x01"]


@cache
def _fields(cls: type) -> list[str]:
    """The fields of a class; empty for a variant of an enum."""
    if hasattr(cls, "__match_args__"):
        return []
    # Their order in the class is another one in every process.
    return sorted(n for n, m in vars(cls).items() if inspect.isgetsetdescriptor(m))


def _is_object(value: Any) -> bool:
    cls = type(value)
    return cls.__module__ == "bimrails_gaeb" and cls is not bimrails_gaeb.Version


def rebuilt(value: Any) -> Any:
    """A copy made in Python from all fields, as a program would make it."""
    if isinstance(value, tuple):
        return [rebuilt(entry) for entry in value]
    if not _is_object(value):
        return value
    # Fails if the package does not export the class.
    cls = operator.attrgetter(type(value).__qualname__)(bimrails_gaeb)
    if fields := _fields(cls):
        return cls(**{name: rebuilt(getattr(value, name)) for name in fields})
    return cls(*(rebuilt(content) for content in value))


class Place(NamedTuple):
    """A field of an object, or the content of a variant, in a document."""

    path: tuple[str | int, ...]
    owner: type
    name: str | int
    value: Any

    @property
    def is_empty(self) -> bool:
        return self.value is None or self.value == ()

    @property
    def spot(self) -> str:
        """What is the same for places with the same rules: class and last fields."""
        fields = [name for name in self.path if isinstance(name, str)]
        return f"{self.owner.__qualname__} {fields[-3:]} {self.name}"

    @property
    def shape(self) -> tuple[bool, type] | None:
        """The type of an object, or of the objects in a tuple."""
        several = isinstance(self.value, tuple)
        value = next(iter(self.value), None) if several else self.value
        # The variants of an enum are subclasses of it.
        return (several, type(value).__mro__[-2]) if _is_object(value) else None

    def takes(self, other: "Place") -> bool:
        """Whether the value of the other place has the type of this one."""
        same_field = (self.owner, self.name) == (other.owner, other.name)
        return same_field or (self.shape is not None and self.shape == other.shape)


def places_in(value: Any, path: tuple[str | int, ...] = ()) -> Iterator[Place]:
    """All places in a value, also those that are empty."""
    if isinstance(value, tuple):
        for i, entry in enumerate(value):
            yield from places_in(entry, (*path, i))
    elif _is_object(value):
        names = _fields(type(value)) or range(len(value))
        for name in names:
            content = getattr(value, name) if isinstance(name, str) else value[name]
            yield Place((*path, name), type(value), name, content)
            yield from places_in(content, (*path, name))


def replaced(value: Any, path: tuple[str | int, ...], new: Any) -> Any:
    """A copy with another value at a path."""
    if not path:
        return new
    name, *rest = path
    if isinstance(name, str):
        inner = replaced(getattr(value, name), tuple(rest), new)
        return value.__replace__(**{name: inner})
    entries = list(value)
    entries[name] = replaced(entries[name], tuple(rest), new)
    return entries if isinstance(value, tuple) else type(value)(*entries)


def _by_spot(found: Iterable[Place]) -> dict[str, list[Place]]:
    """The places by their spot, so that rare ones are as likely to be drawn."""
    spots: dict[str, list[Place]] = {}
    for place in found:
        spots.setdefault(place.spot, []).append(place)
    return spots


def _some(draw: st.DrawFn, values: Iterable[Any], most: int) -> list[Any]:
    """Up to `most` of the values."""
    values = list(values)
    # Without a drawn length, lists have five entries on average.
    count = draw(st.integers(0, min(most, len(values))))
    numbers = st.sampled_from(range(len(values))) if values else st.nothing()
    drawn = st.lists(numbers, min_size=count, max_size=count, unique=True)
    return [values[number] for number in draw(drawn)]


def _new_values(draw: st.DrawFn, place: Place, filled: list[Place]) -> list[Any]:
    """New values for a place: nothing, too much, wrong ones and those of others."""
    old = place.value
    new = [(), old * 2] if isinstance(old, tuple) else [None]
    if isinstance(old, str):
        near = [*NEAR_MISSES, f" {old}\t", f"{old}0", f"-{old}", old * 40]
        new += [draw(st.text(max_size=4)), *_some(draw, near, 5)]
    fitting = _by_spot(other for other in filled if place.takes(other))
    for same in _some(draw, fitting.values(), 4):
        new.append(draw(st.sampled_from(same)).value)
    return new


class Change(NamedTuple):
    """A document that differs from another one at one place."""

    place: Place
    new: Any
    document: Any


@st.composite
def changes(draw: st.DrawFn, document: Any, other: Any) -> list[Change]:
    """Changes of a document, each of one place and on its own.

    Args:
        draw: Set by Hypothesis.
        document: The document to change.
        other: Another document to take values from.
    """
    header = {("version",), ("phase",)}
    own = [p for p in places_in(document) if p.path not in header]
    filled = [p for p in (*own, *places_in(other)) if not p.is_empty]
    fields = {(place.owner, place.name) for place in filled}
    # There are many more texts than objects, and even more empty fields. Those
    # that have a value elsewhere are the ones that may not be allowed here.
    objects = [p for p in own if not p.is_empty and p.shape is not None]
    texts = [p for p in own if not p.is_empty and p.shape is None]
    empty = [p for p in own if p.is_empty and (p.owner, p.name) in fields]
    drawn = [
        same
        for group in (objects, texts, empty)
        for same in _some(draw, _by_spot(group).values(), 20)
    ]
    found = []
    for same in drawn:
        place = draw(st.sampled_from(same))
        for value in _new_values(draw, place, filled):
            # Some fields cannot be empty or have a fixed length; the classes
            # see to that.
            with suppress(TypeError, ValueError):
                found.append(
                    Change(place, value, replaced(document, place.path, value))
                )
    return found


def written(document: bimrails_gaeb.Document) -> str | ValueError:
    """The XML, or the error if the library refuses to write it."""
    try:
        return bimrails_gaeb.write_string(document)
    except ValueError as error:
        return error


def contents(document: Any) -> dict[tuple[str | int, ...], str]:
    """All texts of a document by their places, without white space around them."""
    texts: dict[tuple[str | int, ...], str] = {}
    for place in places_in(document):
        # A plain text in version 3.1 does not keep where a span ends.
        in_span = place.owner is bimrails_gaeb.Span and place.name == "text"
        path = place.path[:-3] if in_span else place.path
        if isinstance(place.value, str):
            texts[path] = texts.get(path, "") + place.value
    stripped = {path: text.strip(XML_SPACE) for path, text in texts.items()}
    return {path: text for path, text in stripped.items() if text}
