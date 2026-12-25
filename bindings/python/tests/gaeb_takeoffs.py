"""Hypothesis strategy for quantity takeoffs by the rules REB 23.003.

The schema only says that a row has 80 characters. These rows can be calculated.
"""

import textwrap
from itertools import chain

from gaeb_quantities import FUNCTIONS, SIGNS, VALUES
from hypothesis import strategies as st

# The number of values of each formula. Many take a height as the last value.
COUNTS = {
    "01": (2, 3),
    "02": (3, 4),
    "03": (3, 4),
    "04": (2, 3),
    "05": (3, 4),
    "06": (2, 3),
    "07": (2, 3),
    "08": (3, 4),
    "09": (2, 3),
    "10": (2, 3),
    "11": (4, 4),
    "12": (4, 4),
    "13": (5, 5),
    "14": (5, 5),
    "15": (5, 5),
    "24": (4, 4),
}
# Small numbers often give half a thousandth.
NUMBERS = st.one_of(
    st.sampled_from(["0", "1", "5", "500", "1000", "2500", "0100", "12345", "999999"]),
    st.integers(0, 99999).map(str),
)
SIGNED = NUMBERS.map(lambda text: text[:5]) | st.integers(-9999, -1).map(str)
# Without a tangent of 100 gon, which is infinite.
ANGLES = st.sampled_from(["0", "30,5", "50", "66.667", "100", "(-25)"])
DECIMALS = st.sampled_from(["0,25", "1.5", "2", "22,72", "0.0005", "3", "100"])

Cell = tuple[str, str]


def _batched(values: list, size: int) -> list[list]:
    return [values[i : i + size] for i in range(0, len(values), size)]


def _cells(cells: list[Cell]) -> str:
    """The body of a row: up to five values with the signs behind them."""
    body = [" "] * 38
    for (start, end), at, (value, sign) in zip(VALUES, SIGNS, cells, strict=False):
        body[start - 31 : end - 31] = value.rjust(end - start)
        body[at - 31] = sign
    return "".join(body)


@st.composite
def _chains(draw: st.DrawFn, values: st.SearchStrategy[str]) -> list[str]:
    """Values with signs between them (FN 00 and 30)."""
    count = draw(st.integers(1, 7))
    signs = [draw(st.sampled_from("+-*/")) for _ in range(count - 1)]
    cells = [(draw(values), sign) for sign in [*signs, "="]]
    if count == 1 and draw(st.booleans()):
        cells = [(cells[0][0], " ")]
    return [_cells(row) for row in _batched(cells, 5)]


@st.composite
def _means(draw: st.DrawFn, values: st.SearchStrategy[str]) -> list[str]:
    drawn = draw(st.lists(values, min_size=1, max_size=7))
    cells = [*[(value, " ") for value in drawn[:-1]], (drawn[-1], "=")]
    return [_cells(row) for row in _batched(cells, 5)]


@st.composite
def _coordinates(draw: st.DrawFn, values: st.SearchStrategy[str]) -> list[str]:
    """Lines or areas from points (FN 21 and 22), with an optional thickness."""
    count = draw(st.integers(2, 6))
    signs = [draw(st.sampled_from("   -")) for _ in range(count - 1)]
    signed = st.one_of(SIGNED, SIGNED, SIGNED, values)
    points = [[(draw(signed), " "), (draw(signed), sign)] for sign in [*signs, "="]]
    rows = [
        [("", " "), *chain(*row)] for row in _batched(points, draw(st.integers(1, 2)))
    ]
    rows[-1][0] = (draw(st.just("") | values), " ")
    return [_cells(row) for row in rows]


@st.composite
def _stations(
    draw: st.DrawFn, number: str, values: st.SearchStrategy[str]
) -> list[str]:
    """Areas or trapezoids at several stations (FN 23 and 25)."""
    station = st.one_of(SIGNED, st.sampled_from(["0,5", "12.250", "-3,125"]))
    rows = []
    for _ in range(draw(st.integers(2, 4))):
        count = 3 if number == "25" else draw(st.integers(1, 4))
        areas = [(draw(values), " ") for _ in range(count)]
        rows.append([(draw(station), " "), *areas])
    rows[-1][-1] = (rows[-1][-1][0], "=")
    return [_cells(row) for row in rows]


def _combined(inner: st.SearchStrategy[str]) -> st.SearchStrategy[str]:
    """Larger expressions from smaller ones."""
    sign = st.sampled_from(["+", "-", "*", "/"])
    return st.one_of(
        st.builds("{} {} {}".format, inner, sign, inner),
        st.builds("( {} {} {} )".format, inner, sign, inner),
        st.builds("( {} ) ** {}".format, inner, st.sampled_from(["2", "3", "0,5"])),
        st.builds("( - {} )".format, inner),
    )


@st.composite
def _expressions(draw: st.DrawFn, addresses: st.SearchStrategy[str]) -> list[str]:
    """Free expressions (FN 91), broken into rows between the tokens."""
    functions = st.sampled_from(sorted(FUNCTIONS))
    ratio = st.sampled_from(["0", "0,5", "1", "0.123"])

    angle = st.builds(
        "{} ( {} )".format,
        functions.filter(lambda name: name[0] != "a"),
        ANGLES,
    ).filter(lambda text: text != "tan ( 100 )")
    inverse = st.builds(
        "{} ( {} )".format, functions.filter(lambda name: name[0] == "a"), ratio
    )
    upper = st.one_of(angle, inverse).map(str.upper)
    leaves = st.one_of(DECIMALS, DECIMALS, addresses, angle, inverse, upper)
    text = draw(st.recursive(leaves, _combined, max_leaves=8)) + " ="
    lines = textwrap.wrap(text, 38, break_long_words=False, break_on_hyphens=False)
    if draw(st.booleans()):
        # Spaces are allowed but not necessary.
        lines = [line.replace(" ", "") for line in lines]
    return [line.ljust(38) for line in lines]


def formulas() -> st.SearchStrategy[str]:
    """Expressions without rows, as in the properties of cost elements.

    Some are random signs and digits, which often break the rules.
    """
    valid = st.builds(
        lambda lines, end: " ".join(lines).split("=")[0] + end,
        _expressions(DECIMALS),
        st.sampled_from(["", "="]),
    )
    parts = st.sampled_from([*"0125.,+-*/()= ", "**", "1.5", "sin", "A1", "e"])
    return valid | st.lists(parts, max_size=6).map("".join)


@st.composite
def _calculations(
    draw: st.DrawFn, addresses: st.SearchStrategy[str]
) -> tuple[str, list[str]]:
    """The number of a formula and the bodies of its rows."""
    values = st.one_of(NUMBERS, NUMBERS, NUMBERS, NUMBERS, addresses)
    kind = draw(st.sampled_from(["figure", "figure", "rows", "free", "free", "root"]))
    if kind == "free":
        return "91", draw(_expressions(addresses))
    if kind == "root":
        cells = [(draw(values), draw(st.sampled_from("+-"))), (draw(values), " ")]
        return "20", [_cells(cells)]
    if kind == "figure":
        number = draw(st.sampled_from(sorted(COUNTS)))
        count = draw(st.integers(*COUNTS[number]))
        if number in {"03", "24"}:
            # A triangle needs matching sides, and the slope of a ramp has a limit.
            values = st.sampled_from(["3000", "3500", "4000", "5000"])
        if number == "10":
            # The tangents are parallel at 200 gon, and their area is infinite.
            values = st.integers(0, 150_000).map(str)
        drawn = sorted([draw(values) for _ in range(count)], reverse=number == "24")
        return number, [_cells([(value, " ") for value in drawn])]
    number = draw(
        st.sampled_from(["00", "00", "30", "31", "32", "21", "22", "23", "25"])
    )
    rows = {
        "00": _chains,
        "30": _chains,
        "31": _means,
        "32": _means,
        "21": _coordinates,
        "22": _coordinates,
    }
    strategy = rows[number](values) if number in rows else _stations(number, values)
    return number, draw(strategy)


@st.composite
def _rows(draw: st.DrawFn, addresses: st.SearchStrategy[str]) -> list[str]:
    """The rows of a calculation, a sum or a text, without their own addresses."""
    index = draw(st.sampled_from("  12"))
    mark = draw(st.sampled_from("     HHZPS*+"))
    if mark == "+":
        # A row that contains only a sum.
        mark, number, bodies = draw(st.sampled_from("ZP")), "  ", [" " * 38]
    elif mark == "*":
        number, bodies = "  ", ["#Bild plan.pdf".ljust(38)]
    else:
        number, bodies = draw(_calculations(addresses))
    # The first row has the factor, and the last one the mark.
    factor = draw(st.sampled_from(["", "", "", "2000", "0500", "333"]))
    more = len(bodies) - 1
    factors = [draw(st.sampled_from("  -")) + factor.rjust(6), *[" " * 7] * more]
    marks = [*" " * more, mark]
    return [
        f"{'':11}{index}{own}{'Wand 1':9}{times}{number}{body}"
        for own, times, body in zip(marks, factors, bodies, strict=True)
    ]


@st.composite
def takeoffs(draw: st.DrawFn) -> list[list[str]]:
    """The rows of several items, which refer to each other's results."""
    sheets = [(1, "AXZ"), (27, "AXZ"), (3, "ABCDEFGHIJKLMNOPQRSTUVWXYZ")]
    names = [
        f"{sheet}{row}{i}" for sheet, rows in sheets for row in rows for i in range(9)
    ]
    addresses = st.sampled_from([*names[:7], *names[:7], "0001A1", "9999Z9"])
    free = iter(names)
    items = []
    for calculations in draw(
        st.lists(
            st.lists(_rows(addresses), min_size=1, max_size=5), min_size=1, max_size=3
        )
    ):
        rows = [
            f"{row}{next(free):>6}".ljust(80) for rows in calculations for row in rows
        ]
        # The addresses define the order, not the file.
        items.append(draw(st.permutations(rows)) if draw(st.booleans()) else rows)
    return items
