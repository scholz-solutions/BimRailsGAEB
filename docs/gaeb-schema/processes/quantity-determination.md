# Quantity determination (31)

Quantity determination documents how the quantities of the items of a bill of quantities
were determined. There are two occasions:

- **Planning:** the planner takes the quantities from the drawings, for the cost estimate (82) and
  the tender (83). HOAI puts this into service phase 6, with the drawings of phase 5.
- **Construction:** what was actually executed is measured (Aufmaß), as proof for the invoice
  (89). This is the usual reason to exchange the file.

[GAEB](https://www.gaeb.de/wp-content/uploads/2026/12/Fachdokumentation_GAEB-DA-XML_3.4_2026-09.pdf)
(section 7.1) names both. The file is the same: nothing in it says whether the
quantities are planned or measured.

In a contract with unit prices, the work that was done is paid, not the quantity that was
tendered (VOB/B § 2). So somebody has to measure it. The contractor and the client should do
that together while the work proceeds (VOB/B § 14), because much of it is covered later. The
planner checks the measurements together with the invoice. The file has no texts and no
prices, only the ordinal numbers: the contract already has the rest.

A file contains:

- a header: method, label of the order and the construction measure, service period, creator
  and checker
- an optional reference to the BoQ by its name and ID. The contract (86) has no field for the
  ID.
- the items with their ordinal numbers
- per item the measurement rows and the quantity calculated from them
- since version 3.3 edition 2023-01, attached images and PDF files that the rows refer to

A **measurement row** (Aufmaßzeile) is a line of 80 characters with a formula number and its
values. The method REB 23.003, a German rule for calculating quantities, defines 26 formulas,
e.g. for the area of a triangle. If the quantity in the file differs from the one calculated
from the rows, the calculated one counts. A row has room for an explanation of nine
characters. Many programs add the full text in an element `BVBS:Explanation`. It is not part
of GAEB, and the library drops it. A row can be assigned to catalogues, e.g. to a
construction phase or room.

The header and the measurement of the items also exist in the phases 80–87 of the
[bill of quantities](bill-of-quantities.md) and in the [invoice](invoice.md) (89, 89B).
