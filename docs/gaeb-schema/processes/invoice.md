# Invoice (89, 89B)

The contractor bills the executed work to the client. The client, or the planner on their
behalf, has to be able to check the invoice against the contract. It therefore has to keep
the order and the names of the contract, come with the measurements and show changes to the
contract separately (VOB/B § 14). This also applies to interim payments (VOB/B § 16). During
the check, the client adds audit notes and pays the amount that remains.

Tax law has rules of its own. An electronic invoice between businesses follows the European
standard EN 16931, e.g. as XRechnung, unless both sides agree on another suitable format
(UStG § 14). Such a format has no place for the structure of a bill of quantities. That is
why there are two phases:

| Phase | Purpose |
|---|---|
| 89 Invoice (Rechnung) | A complete invoice, used without another electronic invoice format |
| 89B Invoice information (rechnungsbegründende Unterlage) | Supplements an electronic invoice of another format, e.g. XRechnung or ZUGFeRD, with the BoQ. It contains what the client needs to check the invoice, but is not an invoice in the legal sense. |

The page on the document structure shows [the parts of an
invoice](../02-document-structure.md#invoice-89-89b). An invoice contains no award or
contract data (dates, order, warranty), only the parties.

## Bill of quantities

The BoQ of the invoice has the ordinal numbers of the contract BoQ (86). Each item has a
**billed quantity**, which is required, instead of the tendered one and can have **audit
notes** (only in 89 and 89B). The unit price of the contract applies. If the quantity differs
from the contract by more than 10 %, a new price can be demanded (VOB/B § 2).

It follows the page [bill of quantities](bill-of-quantities.md) with these deviations:

- The BoQ is optional.
- An item has no predicted quantity, no partial quantities, no unit price above 110 %, no
  bidder comment and no sustainability data.
- Omitted items must not be transferred.
- Discounts that are amounts have to become percentages, or all amounts they are based on
  have to be transferred. A partial invoice then contains only a part of the discount.
- An item of a [change order](../03-cross-cutting-patterns.md#change-orders) may only be
  billed if it is approved.
- Sub-descriptions are not billed.

The BoQs of the phases 80–82 and 52 and of cost determinations (50, 51) also have a field for
the billed quantity. According to its annotation it is only for phase 88, which does not
exist in 3.4.
