from decimal import Decimal, localcontext

import pytest
from bimrails_gaeb import Document, Indicator, line_amounts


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


class IdentityKey(str):
    __hash__ = object.__hash__

    def __eq__(self, other):
        return self is other


def duplicate_keys(name: str) -> dict[str, Decimal]:
    return {IdentityKey(name): Decimal("0.78"), IdentityKey(name): Decimal("0.12")}


def test_duplicate_price_keys():
    doc = Document(b"""<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA83/3.3">
<GAEBInfo><Version>3.3</Version><VersDate>2021-05</VersDate>
<Date>2021-01-01</Date></GAEBInfo><Award><DP>83</DP><BoQ ID="b">
<BoQInfo><Name>1</Name><LblBoQ>1</LblBoQ><OutlCompl>AllTxt</OutlCompl>
<BoQBkdn><Type>Item</Type><Length>2</Length><Num>No</Num></BoQBkdn></BoQInfo>
<BoQBody><Itemlist><Item ID="p" RNoPart="1"><Qty>1</Qty><QU>m</QU>
<Description><CompleteText><DetailTxt><Text><p><span>A</span></p></Text>
</DetailTxt></CompleteText></Description></Item></Itemlist>
</BoQBody></BoQ></Award></GAEB>""")
    prices = duplicate_keys("p")
    assert len(prices) == 2
    with pytest.raises(ValueError, match="duplicate key"):
        doc.prepare_bid("2021-01-02", "Test", prices=prices)
    indicators = {(key, "GWP"): Indicator(price) for key, price in prices.items()}
    with pytest.raises(ValueError, match="duplicate key"):
        doc.prepare_bid("2021-01-02", "Test", sustainability=indicators)


def test_duplicate_stage_keys():
    with pytest.raises(ValueError, match="duplicate key"):
        Indicator(stages=duplicate_keys("A4"))
