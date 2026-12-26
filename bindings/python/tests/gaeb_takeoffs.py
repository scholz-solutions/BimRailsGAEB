"""Quantity takeoffs by the rules REB 23.003, edition 2009, together with their results.

Each part of a calculation is drawn with a function for its value. So nothing here has
to read a row, and an error in how the library reads one cannot be repeated. The numbers
in parentheses are the sections of the rules.
"""

import textwrap
from collections.abc import Callable
from inspect import signature
from itertools import chain, pairwise
from operator import add, mul, sub, truediv
from typing import Any, NamedTuple, TypeAlias

from hypothesis import reject
from hypothesis import strategies as st
from mpmath import mp, mpc, mpf

mp.dps = 50

Number: TypeAlias = Any  # mpmath has no types
# Returns what an address stands for, because rows can use the results of others.
Results: TypeAlias = Callable[[str], Number]
Value: TypeAlias = Callable[[Results], Number]


class UnknownError(Exception):
    """A calculation does not follow the rules, so it has no result."""


def mostly(usual: st.SearchStrategy, *rare: st.SearchStrategy) -> st.SearchStrategy:
    """One of the strategies. `one_of` would count a repeated one only once."""
    return st.sampled_from([usual] * 9 + [*rare]).flatmap(lambda strategy: strategy)


def unknown(_: Any) -> Number:
    raise UnknownError


class Term(NamedTuple):
    """A number, an address or an expression."""

    text: str
    value: Value


class Calculation(NamedTuple):
    """The number of a formula, and the columns 32 to 69 of its rows."""

    number: str
    bodies: list[str]
    value: Value


def _number(text: str) -> Term:
    value = mpf(text.replace(",", "."))
    return Term(text, lambda _: value)


def _in_row(text: str) -> Term:
    """Without a decimal point, the last three digits are the decimals (2.2.2.2)."""
    value = mpf(text.replace(",", ".")) / (1 if "," in text or "." in text else 1000)
    return Term(text, lambda _: value)


# The addresses of the rows, in ascending order.
LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
ADDRESSES = [f"{i}{letter}{k}" for i in (1, 27) for letter in LETTERS for k in range(9)]
# Not every file has rows with these addresses.
REFERENCES = st.sampled_from([*ADDRESSES[:9], *ADDRESSES[:9], "9999Z9"]).map(
    lambda address: Term(address, lambda results: results(address))
)
# Small numbers often give half a thousandth.
NUMBERS = st.one_of(
    st.sampled_from(["0", "5", "500", "1000", "2500", "0100", "2,5", "999999"]),
    st.integers(0, 99999).map(str),
).map(_in_row)
VALUES = mostly(NUMBERS, REFERENCES)
SIGNED = st.integers(-9999, 9999).map(str).map(_in_row)
COORDINATES = mostly(SIGNED, REFERENCES)
# A triangle needs matching sides, and the slope of a ramp has a limit.
SIDES = st.sampled_from(["3000", "3500", "4000", "5000"]).map(_in_row)
# The tangents are parallel at 200 gon, and their area is infinite.
ANGLES = st.integers(0, 150_000).map(str).map(_in_row)


# Angles are in gon, and a right angle has 100. These functions are exact there.
def _sin(angle: Number) -> Number:
    return mp.sinpi(angle / 200)


def _cos(angle: Number) -> Number:
    return mp.cospi(angle / 200)


def _tan(angle: Number) -> Number:
    return _sin(angle) / _cos(angle)


def _heron(a: Number, b: Number, c: Number, height: Number = 1) -> Number:
    s = (a + b + c) / 2
    return mp.sqrt(s * (s - a) * (s - b) * (s - c)) * height


def _frustum(a: Number, b: Number, h: Number, c: Number, d: Number) -> Number:
    return (2 * a * b + 2 * c * d + a * d + c * b) * h / 6


def _ramp(b: Number, h: Number, m: Number, n: Number) -> Number:
    square = m**2 - n**2
    return b * h / 2 * (b / n * mp.sqrt(square) + h / m * square)


# The formulas with a fixed number of values (2.5.1). A height of 1 can be left out.
FIGURES: dict[str, Callable[..., Number]] = {
    "01": lambda a, h, height=1: a * h * height / 2,
    "02": lambda a, b, alpha, height=1: a * b * _sin(alpha) * height / 2,
    "03": _heron,
    "04": lambda a, b, height=1: a * b * height,
    "05": lambda a, b, h, height=1: (a + b) * h * height / 2,
    "06": lambda r, alpha, height=1: r * alpha * mp.pi * height / 200,
    "07": lambda r, alpha, height=1: r**2 * alpha * mp.pi * height / 400,
    "08": lambda o, r, alpha, height=1: (o**2 - r**2) * alpha * mp.pi * height / 400,
    "09": lambda s, h, height=1: s * h * height * 2 / 3,
    "10": lambda r, alpha, height=1: (
        r**2 * (_tan(alpha / 2) - alpha * mp.pi / 400) * height
    ),
    "11": lambda o, r, alpha, height: (
        (o + r) * mp.sqrt((o - r) ** 2 + height**2) * alpha * mp.pi / 400
    ),
    "12": lambda o, r, alpha, height: (
        (o**2 + o * r + r**2) * alpha * height * mp.pi / 1200
    ),
    "13": lambda a, h, h1, h2, h3: a * h * (h1 + h2 + h3) / 6,
    "14": lambda a, b, h, c, d: _frustum(a, b, h, c, d) / 2,
    "15": _frustum,
    "24": _ramp,
}


def _bodies(cells: list[tuple[str, str]]) -> list[str]:
    """Rows with up to five values and the signs behind them (2.2.2.2)."""
    texts = [
        text.rjust(6 if i % 5 else 9) + sign for i, (text, sign) in enumerate(cells)
    ]
    rows = [texts[i : i + 5] for i in range(0, len(texts), 5)]
    return ["".join(row).ljust(38) for row in rows]


@st.composite
def _figures(draw: st.DrawFn) -> Calculation:
    number, figure = draw(st.sampled_from(sorted(FIGURES.items())))
    names = [*signature(figure).parameters.values()]
    if names[-1].default == 1 and draw(st.booleans()):
        names.pop()
    values = {"03": SIDES, "24": SIDES, "10": ANGLES}.get(number, VALUES)
    terms = [draw(values) for _ in names]
    if number == "24":
        terms.sort(key=lambda it: it.text, reverse=True)
    return Calculation(
        number,
        _bodies([(it.text, " ") for it in terms]),
        lambda results: figure(*[it.value(results) for it in terms]),
    )


# The library calculates roots and angles with 15 digits. If the difference of larger
# numbers is small, it has no correct decimals.
PRECISE = 10**10
SIGNS = {"+": add, "-": sub, "*": mul, "/": truediv}


def _root(a: Term, sign: str, b: Term) -> Calculation:
    """The hypotenuse or another side of a triangle (FN 20)."""

    def value(results: Results) -> Number:
        return mp.sqrt(SIGNS[sign](a.value(results) ** 2, b.value(results) ** 2))

    return Calculation("20", _bodies([(a.text, sign), (b.text, " ")]), value)


def _joined(first: Term, others: list[tuple[str, Term]]) -> Term:
    """Terms with signs of the same rank between them, from left to right."""

    def value(results: Results) -> Number:
        total = first.value(results)
        for sign, term in others:
            number = term.value(results)
            if sign in "+-" and max(abs(total), abs(number)) > PRECISE:
                reject()
            total = SIGNS[sign](total, number)
        return total

    texts = [f" {sign} {term.text}" for sign, term in others]
    return Term("".join([first.text, *texts]), value)


def _sums(terms: st.SearchStrategy[Term]) -> st.SearchStrategy[Term]:
    """Sums of products, because products come before sums (2.1.3)."""
    for signs in ["*/", "+-"]:
        others = st.lists(st.tuples(st.sampled_from(signs), terms), max_size=2)
        terms = st.builds(_joined, terms, others)
    return terms


def _chain(number: str, term: Term, end: str) -> Calculation:
    """Values with signs between them (FN 00), and the root of the result (FN 30)."""
    values, signs = term.text.split()[::2], term.text.split()[1::2]
    if signs or number == "30":
        # Only a single value needs no sign behind it.
        end = "="
    return Calculation(
        number,
        _bodies([*zip(values, [*signs, end], strict=True)]),
        lambda results: (
            term.value(results) if number == "00" else mp.sqrt(term.value(results))
        ),
    )


def _mean(number: str, terms: list[Term]) -> Calculation:
    """The mean, or the root of the mean of the squares (FN 31 and 32)."""

    def value(results: Results) -> Number:
        values = [it.value(results) for it in terms]
        if number == "31":
            return sum(values) / len(values)
        return mp.sqrt(sum(it**2 for it in values) / len(values))

    *others, last = [it.text for it in terms]
    cells = [*[(text, " ") for text in others], (last, "=")]
    return Calculation(number, _bodies(cells), value)


Point: TypeAlias = tuple[Term, Term, str]


def _path(number: str, rows: list[list[Point]], factor: Term | None) -> Calculation:
    """Lines or areas between points, which the sign `-` separates (FN 21 and 22)."""

    def value(results: Results) -> Number:
        points = [(a.value(results), b.value(results), c) for a, b, c in chain(*rows)]
        total = mpf(0)
        for (y, z, sign), (next_y, next_z, _) in pairwise(points):
            if sign == "-":
                continue
            if number == "21":
                total += mp.hypot(next_y - y, next_z - z)
            else:
                total += (y + next_y) * (z - next_z) / 2
        return total * (factor.value(results) if factor else 1)

    cells = [
        [("", " "), *chain(*[[(y.text, " "), (z.text, sign)] for y, z, sign in row])]
        for row in rows
    ]
    cells[-1][0] = (factor.text if factor else "", " ")
    cells[-1][-1] = (cells[-1][-1][0], "=")
    return Calculation(number, [*chain(*map(_bodies, cells))], value)


def _stations(number: str, rows: list[list[Term]]) -> Calculation:
    """The volume between areas or trapezoids at several stations (FN 23 and 25)."""

    def station(row: list[Term], results: Results) -> tuple[Number, Number]:
        at, *values = [term.value(results) for term in row]
        if number == "23":
            return at, sum(values)
        height, a, b = values
        return at, (a + b) / 2 * height

    def value(results: Results) -> Number:
        areas = [station(row, results) for row in rows]
        return sum((b[0] - a[0]) * (a[1] + b[1]) / 2 for a, b in pairwise(areas))

    cells = [[(term.text, " ") for term in row] for row in rows]
    cells[-1][-1] = (cells[-1][-1][0], "=")
    return Calculation(number, [*chain(*map(_bodies, cells))], value)


FUNCTIONS: dict[str, Callable[[Number], Number]] = {
    "sin": _sin,
    "COS": _cos,
    "tan": _tan,
    "asin": lambda x: mp.asin(x) * 200 / mp.pi,
    "ACOS": lambda x: mp.acos(x) * 200 / mp.pi,
    "atan": lambda x: mp.atan(x) * 200 / mp.pi,
}


def _applied(name: str, term: Term) -> Term:
    return Term(
        f"{name} ( {term.text} )", lambda results: FUNCTIONS[name](term.value(results))
    )


def _power(base: Term, exponent: Term) -> Term:
    return Term(
        f"( {base.text} ) ** {exponent.text}",
        lambda results: base.value(results) ** exponent.value(results),
    )


def _negative(term: Term) -> Term:
    return Term(f"( - {term.text} )", lambda results: -term.value(results))


def _larger(terms: st.SearchStrategy[Term]) -> st.SearchStrategy[Term]:
    return st.one_of(
        _sums(terms).map(lambda it: Term(f"( {it.text} )", it.value)),
        st.builds(_power, terms, st.sampled_from(["2", "3", "0,5"]).map(_number)),
        terms.map(_negative),
    )


DECIMALS = st.sampled_from(
    ["0,25", "1.5", "2", "22,72", "0.0005", "3", "100", "123456789,5"]
).map(_number)
# The tangent of 100 gon is infinite.
APPLIED = st.one_of(
    st.builds(
        _applied,
        st.sampled_from(["sin", "COS"]),
        st.sampled_from(["0", "30,5", "50", "66.667", "100"]).map(_number),
    ),
    st.builds(
        _applied,
        st.sampled_from(["tan", "asin", "ACOS", "atan"]),
        st.sampled_from(["0", "0,5", "1", "0.123"]).map(_number),
    ),
)
TERMS = DECIMALS | APPLIED
# The rules forbid the exponent 1, because `125 ** 1/3` is a mistake (2.1.4).
BROKEN = st.sampled_from(
    ["1 +", "3 * -4", "( 2", "2 ( 3 )", "1,2,3", "1e5", "125 ** 1", "1 / 0"]
).map(lambda text: Term(text, unknown))


def _expressions(terms: st.SearchStrategy[Term]) -> st.SearchStrategy[Term]:
    return mostly(_sums(st.recursive(terms, _larger, max_leaves=4)), BROKEN)


def _free(term: Term, *, has_spaces: bool) -> Calculation:
    """A free expression, broken into rows between its parts (FN 91)."""
    lines = textwrap.wrap(f"{term.text} =", 38, break_on_hyphens=False)
    if not has_spaces:
        lines = [line.replace(" ", "") for line in lines]
    return Calculation("91", [line.ljust(38) for line in lines], term.value)


ROW_EXPRESSIONS = _expressions(mostly(TERMS, REFERENCES))
CALCULATIONS = mostly(
    _figures(),
    st.builds(_root, VALUES, st.sampled_from("+-"), VALUES),
    st.builds(_free, ROW_EXPRESSIONS, has_spaces=st.booleans()),
    st.builds(
        _chain, st.sampled_from(["00", "30"]), _sums(VALUES), st.sampled_from(" =")
    ),
    st.builds(
        _mean, st.sampled_from(["31", "32"]), st.lists(VALUES, min_size=1, max_size=7)
    ),
    st.builds(
        _path,
        st.sampled_from(["21", "22"]),
        st.lists(
            st.lists(
                st.tuples(COORDINATES, COORDINATES, st.sampled_from("   -")),
                min_size=1,
                max_size=2,
            ),
            min_size=1,
            max_size=4,
        ),
        st.none() | VALUES,
    ),
    st.builds(
        _stations,
        st.just("23"),
        st.lists(st.lists(COORDINATES, min_size=2, max_size=5), min_size=2, max_size=4),
    ),
    st.builds(
        _stations,
        st.just("25"),
        st.lists(st.lists(COORDINATES, min_size=4, max_size=4), min_size=2, max_size=4),
    ),
)


class Block(NamedTuple):
    """The rows of a calculation, a sum or a text, without their addresses (2.2.2.2)."""

    index: str
    # `H`: not part of a sum, `Z` and `P`: a subtotal and the sum so far, `*`: a text.
    mark: str
    rows: list[str]
    # `None` if there is only a mark.
    value: Value | None


def _block(index: str, mark: str, factor: int, calculation: Calculation) -> Block:
    # The first row has the factor, and the last one the mark.
    more = len(calculation.bodies) - 1
    marks = [*" " * more, mark]
    factors = [f"{'-' if factor < 0 else ' '}{abs(factor):>6}", *[" " * 7] * more]
    if factor == 1000:
        factors[0] = " " * 7
    rows = [
        f"{'':11}{index}{own}{'Wand 1':9}{times}{calculation.number}{body}"
        for own, times, body in zip(marks, factors, calculation.bodies, strict=True)
    ]
    return Block(
        index, mark, rows, lambda results: calculation.value(results) * factor / 1000
    )


INDEXES = st.sampled_from("  12")
BLOCKS = mostly(
    st.builds(
        _block,
        INDEXES,
        st.sampled_from("     HHZPS"),
        st.sampled_from([1000, 1000, 2000, -1000, -500, 333]),
        CALCULATIONS,
    ),
    st.builds(
        lambda index, mark: Block(index, mark, [f"{'':11}{index}{mark}"], None),
        INDEXES,
        st.sampled_from("ZP"),
    ),
    st.just(Block(" ", "*", [f"{'':12}*{'':18}#Bild plan.pdf"], None)),
)


def _real(number: Number) -> Number:
    if isinstance(number, mpc) or not mp.isfinite(number):
        raise UnknownError
    return number


def rounded(value: Callable[[], Number], length: int) -> str | None:
    """Three decimals (2.4), or `None` for an unknown value or more than `length` digits.

    Half a thousandth is rounded away from zero.
    """
    try:
        number = _real(value())
    except (UnknownError, ArithmeticError, ValueError):
        return None
    exact = abs(number) * 1000
    count = int(exact + mpf(10) ** -30 + mpf("0.5"))
    # Programs calculate with about 15 digits, so for a number as close as this below a
    # half, both results are right.
    if int(exact + min(exact * mpf(10) ** -13, mpf("0.01")) + mpf("0.5")) != count:
        reject()
    sign = "-" if number < 0 and count else ""
    return f"{sign}{count // 1000}.{count % 1000:03}" if count < 10**length else None


class _Takeoff:
    """The blocks of all items of a file by their addresses."""

    def __init__(self, items: list[dict[str, Block]]) -> None:
        self.items = items
        self.known: dict[str, Number | None] = {}

    def quantity(self, item: dict[str, Block]) -> str | None:
        return rounded(lambda: self._sum(item), 11)

    def _sum(self, blocks: dict[str, Block]) -> Number:
        counted = [address for address, it in blocks.items() if it.mark != "H"]
        return sum((self._result(blocks, address) for address in counted), mpf(0))

    def _result(self, item: dict[str, Block], address: str) -> Number:
        if address not in self.known:
            # A calculation that needs its own result finds this.
            self.known[address] = None
            value = item[address].value
            self.known[address] = _real(value(self._meant)) if value else mpf(0)
        if self.known[address] is None:
            raise UnknownError
        return self.known[address]

    def _meant(self, address: str) -> Number:
        """What an address stands for: a result or a sum (2.2.4, 2.2.6)."""
        for item in self.items:
            if address in item:
                if item[address].mark in "ZP":
                    return self._sum(self._summands(item, address))
                return self._result(item, address)
        raise UnknownError

    @staticmethod
    def _summands(item: dict[str, Block], address: str) -> dict[str, Block]:
        """The blocks from the end of the last sum to the address."""
        is_subtotal = item[address].mark == "Z"
        summands: dict[str, Block] = {}
        last = None
        for own, block in item.items():
            is_other = last and (last.mark == "Z" or last.index != block.index)
            if last and (last.mark == "P" or (is_subtotal and is_other)):
                summands.clear()
            summands[own] = last = block
            if own == address:
                break
        return summands


# The quantity in the file, which stays only if there is nothing to calculate.
GIVEN = "42"


@st.composite
def takeoffs(draw: st.DrawFn) -> list[tuple[list[str], str | None]]:
    """The rows of several items, which refer to each other, and their quantities."""
    addresses = iter(ADDRESSES)
    texts, items = [], []
    for blocks in draw(
        st.lists(st.lists(BLOCKS, min_size=1, max_size=5), min_size=1, max_size=3)
    ):
        rows, item = [], {}
        for block in blocks:
            for row in block.rows:
                address = next(addresses)
                rows.append(f"{row:69}{address:>6}".ljust(80))
            if block.mark != "*":
                # The address of the last row stands for the result.
                item[address] = block
        # The addresses define the order, not the file.
        texts.append(
            draw(st.permutations(rows) if draw(st.booleans()) else st.just(rows))
        )
        items.append(item)
    takeoff = _Takeoff(items)
    return [
        (rows, takeoff.quantity(item) if any(b.value for b in item.values()) else GIVEN)
        for rows, item in zip(texts, items, strict=True)
    ]


def formulas() -> st.SearchStrategy[tuple[str, str | None]]:
    """Expressions without rows, as in the properties of cost elements."""
    return _expressions(TERMS).map(
        lambda term: (term.text, rounded(lambda: term.value(unknown), 13))
    )
