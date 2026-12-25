"""Calculates the quantities of a GAEB file independently of the library.

It works directly on the XML, uses numbers with 50 digits and follows the rules REB
23.003, edition 2009. The numbers in parentheses are the sections of these rules.
"""

import ast
import re
from collections.abc import Callable, Iterator
from itertools import pairwise
from typing import Any, NamedTuple, TypeAlias

from lxml import etree
from mpmath import mp, mpc, mpf

mp.dps = 50

Node = etree._Element
Number: TypeAlias = Any  # mpmath has no types
Address: TypeAlias = tuple[int, str]

# The columns of the values and of the signs behind them (2.2.2.2).
VALUES = [(31, 40), (41, 47), (48, 54), (55, 61), (62, 68)]
SIGNS = [40, 47, 54, 61, 68]
# These formulas end with the sign `=` and can have several rows (2.5.1).
WITH_END = {"00", "21", "22", "23", "25", "30", "31", "32", "91"}


class UnknownError(Exception):
    """A calculation does not follow the rules, so it has no result."""


def _address(text: str) -> Address | None:
    found = re.fullmatch(r"(\d{0,4})([A-Z]\d)", text.strip().upper(), re.ASCII)
    return (int(found[1] or 0), found[2]) if found else None


class Row(NamedTuple):
    """A row of a takeoff (2.2.2.2)."""

    text: str

    @property
    def mark(self) -> str:
        return self.text[12]

    @property
    def number(self) -> str:
        return self.text[29:31].strip().rjust(2, "0")

    @property
    def body(self) -> str:
        return self.text[31:69]

    @property
    def signs(self) -> str:
        return "".join(self.text[i] for i in SIGNS)

    @property
    def values(self) -> list[str]:
        return [self.text[start:end].strip() for start, end in VALUES]

    @property
    def address(self) -> Address | None:
        return _address(self.text[69:75])


def _number(text: str) -> Number:
    """Digits with an optional comma or point."""
    # mpmath would also read texts such as `.` and `1e5`.
    if not re.fullmatch(r"(?=.*\d)\d*[.,]?\d*", text, re.ASCII):
        raise UnknownError
    return mpf(text.replace(",", "."))


def _fixed(text: str) -> Number:
    """A number whose last three digits are the decimals, or with a decimal point."""
    sign = -1 if text.startswith("-") else 1
    text = text.removeprefix("-") if sign < 0 else text.removeprefix("+")
    return sign * _number(text) / (1000 if text.isdigit() else 1)


def _is_complete(rows: list[Row]) -> bool:
    row = rows[-1]
    if row.number not in WITH_END:
        return True
    if row.number == "91":
        return "=" in row.body
    is_single = len(rows) == 1 and not "".join([*row.values[1:], row.signs]).strip()
    return "=" in row.signs or (row.number == "00" and is_single)


def _split(texts: list[str]) -> list[list[Row]]:
    """The rows of each calculation of an item, in the order of their addresses."""
    rows = [Row(text.ljust(80)) for text in texts]
    rows = [r for r in rows if r.mark != "*" and (r.body.strip() or r.mark in "ZP")]
    if all(row.address for row in rows):
        rows.sort(key=lambda row: row.address or (0, ""))
    calculations: list[list[Row]] = []
    for row in rows:
        last = calculations[-1] if calculations else []
        if last and row.body.strip() and last[0].body.strip():
            is_same = last[0].number == row.number and not _is_complete(last)
            if is_same:
                last.append(row)
                continue
        calculations.append([row])
    return calculations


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


# The formulas with a fixed number of values (2.5.1).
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
    "14": lambda *values: _frustum(*values) / 2,
    "15": _frustum,
    "24": _ramp,
}


def _points(rows: list[Row], values: list[list[Number]]) -> Iterator[list[Any]]:
    """The lines between coordinates, which the sign `-` separates."""
    points: list[list[Any]] = [[]]
    for row, (_, *own) in zip(rows, values, strict=True):
        for point, sign in [(own[:2], row.signs[2]), (own[2:], row.signs[4])]:
            if point == [None, None]:
                continue
            points[-1].append(point)
            if sign == "=":
                break
            if sign == "-":
                points.append([])
    yield from points


def _length(points: list[Any]) -> Number:
    return sum(mp.hypot(b[0] - a[0], b[1] - a[1]) for a, b in pairwise(points))


def _area(points: list[Any]) -> Number:
    return sum((a[0] + b[0]) * (a[1] - b[1]) / 2 for a, b in pairwise(points))


def _from_coordinates(rows: list[Row], values: list[list[Number]]) -> Number:
    part = _length if rows[0].number == "21" else _area
    thickness = values[-1][0]
    total = sum(part(points) for points in _points(rows, values))
    return total * (1 if thickness is None else thickness)


def _from_stations(rows: list[Row], values: list[list[Number]]) -> Number:
    def area(parts: list[Number]) -> Number:
        if rows[0].number == "25":
            h, a, b, _ = parts
            return (a + b) / 2 * h
        if parts == [None] * 4:
            raise UnknownError
        return sum(part for part in parts if part is not None)

    stations = [(station, area(parts)) for station, *parts in values]
    return sum((b[0] - a[0]) * (a[1] + b[1]) / 2 for a, b in pairwise(stations))


def _power(base: Number, exponent: Number) -> Number:
    # The rules forbid the exponent 1, because `125 ** 1/3` is a mistake (2.1.4).
    if exponent == 1:
        raise UnknownError
    return base**exponent


class _Powers(ast.NodeTransformer):
    """Calculates powers with `_power`."""

    def visit_BinOp(self, node: ast.BinOp) -> ast.expr:
        self.generic_visit(node)
        if not isinstance(node.op, ast.Pow):
            return node
        return ast.Call(ast.Name("power", ast.Load()), [node.left, node.right], [])


FUNCTIONS: dict[str, Callable[[Number], Number]] = {
    "sin": _sin,
    "cos": _cos,
    "tan": _tan,
    "asin": lambda x: mp.asin(x) * 200 / mp.pi,
    "acos": lambda x: mp.acos(x) * 200 / mp.pi,
    "atan": lambda x: mp.atan(x) * 200 / mp.pi,
}


class Takeoff:
    """All takeoffs of a file, because their rows can refer to each other."""

    def __init__(self, items: list[list[str]]) -> None:
        self.items = [_split(texts) for texts in items]
        self.places: dict[Address, tuple[int, int]] = {}
        self.known: dict[tuple[int, int], Number | None] = {}
        twice = set()
        for i, calculations in enumerate(self.items):
            for k, rows in enumerate(calculations):
                address = rows[-1].address
                if address in self.places:
                    twice.add(address)
                if address is not None:
                    self.places[address] = (i, k)
        for address in twice:
            del self.places[address]

    def quantity(self, i: int) -> Number | None:
        """The sum of all results of an item (2.2.4)."""
        return self._sum(i, range(len(self.items[i])))

    def _sum(self, i: int, numbers: range) -> Number:
        counted = [k for k in numbers if self.items[i][k][-1].mark != "H"]
        return sum((self._result(i, k) for k in counted), mpf(0))

    def _result(self, i: int, k: int) -> Number:
        """The result of a calculation."""
        if (i, k) not in self.known:
            # A calculation that needs its own result finds this.
            self.known[i, k] = None
            try:
                self.known[i, k] = self._calculate(self.items[i][k])
            except (UnknownError, SyntaxError, TypeError, ValueError, ArithmeticError):
                return self._result(i, k)
        result = self.known[i, k]
        if result is None or isinstance(result, mpc) or not mp.isfinite(result):
            raise UnknownError
        return result

    def _meant(self, address: Address) -> Number:
        """What an address stands for: a result or a sum (2.2.4, 2.2.6)."""
        if address not in self.places:
            raise UnknownError
        i, k = self.places[address]
        rows = [calculation[-1] for calculation in self.items[i]]
        mark = rows[k].mark
        if mark not in "ZP":
            return self._result(i, k)
        start = k
        while start > 0:
            above = rows[start - 1]
            if above.mark == "P" or (
                mark == "Z"
                and (above.mark == "Z" or above.text[11] != rows[k].text[11])
            ):
                break
            start -= 1
        return self._sum(i, range(start, k + 1))

    def _value(self, text: str) -> Number | None:
        if not text:
            return None
        address = _address(text)
        return _fixed(text) if address is None else self._meant(address)

    def _calculate(self, rows: list[Row]) -> Number:
        first = rows[0]
        if not first.body.strip():
            return mpf(0)
        if not _is_complete(rows) or first.text[22] not in " -+":
            raise UnknownError
        factor = _fixed(first.text[23:29].strip() or "1000")
        factor = -factor if first.text[22] == "-" else factor
        return factor * self._formula(rows)

    def _formula(self, rows: list[Row]) -> Number:
        number = rows[0].number
        if number == "91":
            return self._free(" ".join(row.body for row in rows))
        if number in {"00", "30"}:
            result = self._free(self._chain(rows))
            return result if number == "00" else mp.sqrt(result)
        values = [[self._value(text) for text in row.values] for row in rows]
        if number in {"21", "22"}:
            return _from_coordinates(rows, values)
        if number in {"23", "25"}:
            return _from_stations(rows, values)
        if number in {"31", "32"}:
            return self._mean(rows, values)
        return self._figure(rows[0], values[0])

    @staticmethod
    def _mean(rows: list[Row], values: list[list[Number]]) -> Number:
        signs = "".join(row.signs for row in rows)
        flat = [value for own in values for value in own][: signs.index("=") + 1]
        flat = [value for value in flat if value is not None]
        if rows[0].number == "31":
            return sum(flat) / len(flat)
        return mp.sqrt(sum(value**2 for value in flat) / len(flat))

    @staticmethod
    def _figure(row: Row, values: list[Number]) -> Number:
        while values and values[-1] is None:
            values.pop()
        if row.number == "20":
            a, b = values
            if row.signs[0] not in "+-":
                raise UnknownError
            return mp.sqrt(a**2 + b**2 if row.signs[0] == "+" else a**2 - b**2)
        if row.number not in FIGURES or None in values:
            raise UnknownError
        return FIGURES[row.number](*values)

    @staticmethod
    def _chain(rows: list[Row]) -> str:
        """The values and signs of the rows as a free expression (2.1.3)."""
        text = ""
        for row in rows:
            for value, sign in zip(row.values, row.signs, strict=True):
                if value and _address(value) is None:
                    value = f"({_fixed(value)})"
                text += f" {value} {sign} "
        return text if "=" in text else f"{text}="

    def _free(self, text: str) -> Number:
        """The value of an expression, calculated by Python (2.1.4).

        In Python, powers, products and sums have the same order as in the rules.
        """
        text = text.split("=")[0]
        pattern = r"\s*(?:([\w.,]+)|(\*\*|[-+*/()]))"
        if not re.fullmatch(f"(?:{pattern})*\\s*", text, re.ASCII):
            raise UnknownError
        # Two signs in a row are not allowed, only `3 * (-4)`.
        if re.search(r"[-+*/]\s+[-+*/]|[-+/][-+*/]|\*[-+/]|\*{3}", text):
            raise UnknownError
        names: dict[str, Any] = {"power": _power}
        code = ""
        for word, sign in re.findall(pattern, text, re.ASCII):
            if sign:
                code += sign
                continue
            name = f"v{len(names)}"
            address = _address(word)
            if word.lower() in FUNCTIONS:
                names[name] = FUNCTIONS[word.lower()]
            elif address is not None:
                names[name] = self._meant(address)
            else:
                names[name] = _number(word)
            code += f" {name} "
        tree = _Powers().visit(ast.parse(code.strip(), mode="eval"))
        code = compile(ast.fix_missing_locations(tree), "", "eval")
        return eval(code, {"__builtins__": {}}, names)


def as_quantity(thousandths: int, length: int = 11) -> str | None:
    """A number with three decimals and at most `length` digits, as in the schema."""
    whole, rest = divmod(abs(thousandths), 1000)
    sign = "-" if thousandths < 0 else ""
    return None if whole >= 10 ** (length - 3) else f"{sign}{whole}.{rest:03}"


def _rounded(quantity: Number, length: int = 11) -> str | None:
    """Three decimals, with half a thousandth rounded away from zero (2.4)."""
    # Programs calculate with about 15 digits, so what is as close as this to a half
    # counts as one.
    thousandths = abs(quantity) * 1000
    thousandths += min(thousandths * mpf(10) ** -13, mpf("0.01"))
    if thousandths >= 10**length:
        return None
    count = int(mp.floor(thousandths + mpf("0.5")))
    return as_quantity(-count if quantity < 0 else count, length)


def evaluate(text: str) -> str | None:
    """The value of an expression, or `None` if it cannot be calculated."""
    if not text:
        return None
    takeoff = Takeoff([])
    try:
        value = takeoff._free(text)
        is_number = not isinstance(value, mpc) and mp.isfinite(value)
    except (UnknownError, SyntaxError, TypeError, ValueError, ArithmeticError):
        return None
    return _rounded(value, 13) if is_number else None


def determine(document: Node) -> None:
    """Replaces the quantity of each takeoff that contains a calculation."""
    nodes = [
        node for node in document.iter("{*}QtyDeterm") if node.find("{*}DP") is None
    ]
    texts = [
        [row.get("Row", "") for row in node.iterfind("{*}QDetermItem/{*}QTakeoff")]
        for node in nodes
    ]
    takeoff = Takeoff(texts)
    for i, node in enumerate(nodes):
        if not any(rows[0].body.strip() for rows in takeoff.items[i]):
            continue
        for old in node.findall("{*}Qty"):
            node.remove(old)
        try:
            quantity = _rounded(takeoff.quantity(i))
        except UnknownError:
            continue
        if quantity is not None:
            new = etree.Element(etree.QName(etree.QName(node).namespace, "Qty"))
            new.text = quantity
            node.insert(0, new)
