# Invoice (89, 89B)

The contractor bills the executed work to the client.

| Phase | Purpose |
|---|---|
| 89 Invoice (Rechnung) | A complete invoice, used without another electronic invoice format |
| 89B Invoice information (rechnungsbegründende Unterlage) | Supplements an electronic invoice of another format, e.g. XRechnung or ZUGFeRD, with the BoQ. It contains what the client needs to check the invoice, but is not an invoice in the legal sense. |

The page on the document structure shows [the parts of an
invoice](../01-document-structure.md#invoice-89-89b). An invoice contains no award or
contract data (dates, order, warranty), only the parties.

## Bill of quantities

The BoQ of the invoice has the ordinal numbers of the contract BoQ (86). Each item has a
**billed quantity**, which is required, instead of the tendered one and can have **audit
notes** (only in 89 and 89B).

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
