from decimal import Decimal, localcontext

import pytest
from bimrails_gaeb import line_amounts


def test_published_example():
    # GAEB 3.4 §4.6.17, p. 45. The Python context must not affect core arithmetic.
    with localcontext() as context:
        context.prec = 3
        result = line_amounts(Decimal("73.789"), Decimal("9.77"), Decimal("1.5"))
        assert result.before_discount == Decimal("720.92")
        assert result.after_discount == Decimal("710.11")
        assert result.discount == Decimal("10.81")


def test_negative_half_cent_and_surcharge():
    result = line_amounts(Decimal(-1), Decimal("0.005"), Decimal(-50))
    assert result.before_discount == Decimal("-0.01")
    assert result.after_discount == Decimal("-0.02")


def test_non_finite_price():
    with pytest.raises(ValueError, match="finite"):
        line_amounts(Decimal(1), Decimal("Infinity"))
