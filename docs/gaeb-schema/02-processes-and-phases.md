# 2. Processes and phases

GAEB distinguishes several business transactions. Each transaction consists of one or
more phases; whether and how they follow each other is described in the respective
process chapter. The phase determines what a file may contain and what it means.

## The processes

GAEB groups the processes by phase number. Each process has its own chapter with its
phases, the transitions between them and its interfaces to other processes.

| Chapter | Phases | Purpose |
|---|---|---|
| [2.1 Quantity determination](processes/quantity-determination.md) | 31 | Measurement of the executed work |
| [2.2 Costs and calculation](processes/costs-and-calculation.md) | 50.1, 50.2, 51.1, 51.2, 52 | Construction cost catalogue (50), cost determination in the stages from cost estimate to final cost statement (51), calculation data of a BoQ (52) |
| [2.3 Room book](processes/room-book.md) | 61 *(beta)* | Spatial breakdown of a building |
| [2.4 Bill of quantities](processes/bill-of-quantities.md) | 80–87, 84P *(beta)* | Tender and award of construction work |
| [2.5 Time contract](processes/time-contract.md) | 83Z, 84Z, 86ZR, 86ZE | Framework contract for time contract work by bid procedure (via the BoQ phases 81–84, 86 and 86ZE) or by percentage mark-up/mark-down procedure |
| [2.6 Invoice](processes/invoice.md) | 89, 89B | Billing of the executed work |
| [2.7 Trade](processes/trade.md) | 93–99 (98, 99 *beta*) | Exchange of articles between trade business and wholesaler |

The library does not support phases marked *beta*, see
[beta phases](README.md#beta-phases).

## Interfaces between the processes

```mermaid
flowchart LR
    QD["2.1 Quantity determination"] -- "ordinal numbers,<br/>BoQ name/ID" --> BOQ["2.4 Bill of quantities"]
    QD -- "measurement" --> INV["2.6 Invoice"]
    INV -- "BoQ with ordinal numbers" --> BOQ
    CC["2.2 Costs and calculation"] -- "contained BoQs,<br/>reference groups, calculation (52)" --> BOQ
    TC["2.5 Time contract"] -. "same BoQ structure" .- BOQ
    CC -. "time contract item kinds,<br/>framework contract (52)" .- TC
    TR["2.7 Trade"] -- "ordinal numbers<br/>of customer and supplier" --> BOQ
    RBK["2.3 Room book"]
```

The chapter of each process describes its interfaces.

---

← [1. Structure of a GAEB document](01-document-structure.md) · [Contents](README.md) · [2.1 Quantity determination](processes/quantity-determination.md) →
