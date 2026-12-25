# 2. Processes and phases

The phase determines what a file may contain and what it means. GAEB groups the phases
into processes:

| Chapter | Phases | Purpose |
|---|---|---|
| [2.1 Quantity determination](processes/quantity-determination.md) | 31 | Measurement of the work that was carried out |
| [2.2 Costs and calculation](processes/costs-and-calculation.md) | 50.1, 50.2, 51.1, 51.2, 52 | Construction cost catalogue (50), costs of a project (51), calculation of the prices of a BoQ (52) |
| [2.3 Room book](processes/room-book.md) | 61 *(beta)* | Breakdown of a building into rooms |
| [2.4 Bill of quantities](processes/bill-of-quantities.md) | 80–87, 84P *(beta)* | Tender and award of construction work |
| [2.5 Time contract](processes/time-contract.md) | 83Z, 84Z, 86ZR, 86ZE | Master agreement for recurring work, and the individual orders under it |
| [2.6 Invoice](processes/invoice.md) | 89, 89B | Billing of the work |
| [2.7 Trade](processes/trade.md) | 93–97, 98 and 99 *(beta)* | Orders of a trade business from a wholesaler |

This is how the processes refer to each other:

```mermaid
flowchart LR
    QD["2.1 Quantity determination"] -- "ordinal numbers,<br/>BoQ name/ID" --> BOQ["2.4 Bill of quantities"]
    QD -- "measurement" --> INV["2.6 Invoice"]
    INV -- "BoQ with ordinal numbers" --> BOQ
    CC["2.2 Costs and calculation"] -- "contained BoQs,<br/>reference groups, calculation (52)" --> BOQ
    TC["2.5 Time contract"] -. "same BoQ structure" .- BOQ
    CC -. "time contract item kinds,<br/>master agreement (52)" .- TC
    TR["2.7 Trade"] -- "ordinal numbers<br/>of customer and supplier" --> BOQ
    RBK["2.3 Room book"]
```

---

← [1. Structure of a GAEB document](01-document-structure.md) · [Contents](README.md) · [2.1 Quantity determination](processes/quantity-determination.md) →
