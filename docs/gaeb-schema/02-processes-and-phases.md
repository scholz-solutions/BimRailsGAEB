# Processes and phases

The phase determines what a file may contain and what it means. GAEB groups the phases
into processes:

| Process | Phases | Purpose |
|---|---|---|
| [Quantity determination](processes/quantity-determination.md) | 31 | Measurement of the work that was carried out |
| [Costs and calculation](processes/costs-and-calculation.md) | 50.1, 50.2, 51.1, 51.2, 52 | Construction cost catalogue (50), costs of a project (51), calculation of the prices of a BoQ (52) |
| [Bill of quantities](processes/bill-of-quantities.md) | 80–87 | Tender and award of construction work |
| [Time contract](processes/time-contract.md) | 83Z, 84Z, 86ZR, 86ZE | Master agreement for recurring work, and the individual orders under it |
| [Invoice](processes/invoice.md) | 89, 89B | Billing of the work |
| [Trade](processes/trade.md) | 93, 94, 96, 97 | Orders of a trade business from a wholesaler |

This is how the processes refer to each other:

```mermaid
flowchart LR
    QD["Quantity determination"] -- "ordinal numbers,<br/>BoQ name/ID" --> BOQ["Bill of quantities"]
    QD -- "measurement" --> INV["Invoice"]
    INV -- "ordinal numbers" --> BOQ
    CC["Costs and calculation"] -- "costs of BoQ items (50, 51),<br/>calculation of a BoQ (52)" --> BOQ
    TC["Time contract"] -. "same BoQ structure" .- BOQ
    TR["Trade"] -- "ordinal numbers<br/>of customer and supplier" --> BOQ
```
