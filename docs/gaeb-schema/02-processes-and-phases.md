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

## Who writes which document, and why

Each document is a message from one party to another. It answers the previous one and
gives the recipient what they need for the next step. The technical documentation shows
between whom each phase is exchanged (chapter 3).

**Planning:** the client wants to build, and the planner works out what and at what cost.

| Phase | From → to | Why it is written | What is new in it | What the recipient does next |
|---|---|---|---|---|
| 50 Cost catalogue | anyone | to share prices of building components | typical prices, without a project | estimates the costs of a project |
| 51 Cost determination | planner ↔ client | to know what the building will cost, or has cost | costs by building component | decides on the design and the budget |
| 81 Description of works | planner ↔ client | to describe the work so clearly that every bidder understands the same | texts, quantities, kinds of items; usually no prices | checks it and prepares the tender |
| 82 Cost estimate | planner ↔ client | to know a fair price before the bids arrive | estimated prices | compares the bids with it and controls the costs |

**Tender and award:** the client looks for a contractor.

| Phase | From → to | Why it is written | What is new in it | What the recipient does next |
|---|---|---|---|---|
| 83 Request for bids | client → bidders | "What does this cost with you?" | deadline and conditions; no prices | calculates the prices |
| 93 Price inquiry | bidder → supplier | the bidder needs the prices of the materials | articles and quantities | sends a quotation |
| 94 Quotation | supplier → bidder | to answer the inquiry | prices of the materials | uses them in the bid |
| 52 Calculation data | bidder ↔ bidder | a consortium calculates one bid together | how the prices come about | adds its own part |
| 84 Bid | bidder → client | "I will do it at this price." | prices, and what the tender left to the bidder: product names, free quantities | checks and compares the bids |
| 85 Alternative bid | bidder → client | to propose another way to do the work | changed and new items with prices | decides whether to accept it |
| 86 Contract award | client → contractor | to accept the best bid; this concludes the contract | the decision what is ordered | does the work |
| 87 Order confirmation | contractor → client | to confirm the contract | the confirmation | relies on it |

**Construction and billing:** the contractor does the work and wants to be paid.

| Phase | From → to | Why it is written | What is new in it | What the recipient does next |
|---|---|---|---|---|
| 96 Purchase order | contractor → supplier | the materials are needed on site | what is delivered when and where | confirms and delivers |
| 97 Order confirmation | supplier → contractor | to accept the order | confirmed quantities, prices and dates | plans with the delivery |
| 31 Quantity determination | contractor ↔ client ↔ planner | to prove how much work was done | measurements; no prices, because the contract has them | checks them |
| 89 Invoice, 89B | contractor → client | to be paid for the work done | billed quantities, payments so far | checks it, adds audit notes and pays |

If more work is needed during construction, the same steps are repeated for a change order.
The client asks for a price (83) and gets it (84), or the contractor offers the work without
being asked (85). The client then orders it (86).

**Recurring work:** a [time contract](processes/time-contract.md) separates the prices from
the orders. The client sets most of the prices (83Z), the bidder answers with a mark-up or mark-down
in percent (84Z), and the award (86ZR) combines both. Later, each individual order (86ZE)
only says what is needed and how much of it.

The universal BoQ data (80) can go from anyone to anyone and stands for no step.

### What follows from this

This is our reading of the sources:

- **A document leaves out what the recipient already has.** The bid does not repeat the
  texts and quantities of the client, and the measurement does not repeat the prices. Such a
  document only makes sense together with the one it answers. The invoice information (89B)
  is the opposite: it has to be enough to check the invoice without any other file.
- **From step to step, less is open.** The tender may leave a choice: the client names a base
  and alternatives, and nobody knows the prices yet. A bid can only have one price. So the
  base counts, and an alternative is only offered with its unit price, just like a
  provisional item without a total. The client usually makes the choice before the award,
  and the invoice only contains what was done.
- **Everybody only decides their own part.** The client decides on the work and the
  quantities, the bidder on the prices. The bidder must not change the tender; anyone who
  wants to offer something different writes an alternative bid. The ordinal numbers stay
  the same from the tender to the bid and from the contract to the invoice.
