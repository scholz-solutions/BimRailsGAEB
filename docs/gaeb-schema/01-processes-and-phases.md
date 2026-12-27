# Processes and phases

This page goes from the construction project as a whole to its steps and to the documents
that belong to each step. The pages of the processes describe each document in detail.

## Why these documents exist

Somebody wants to build and needs others to plan and carry out the work. Three questions
come up again and again: What is to be done, what does it cost, and what has been done and
has to be paid? The parties need the same answers, and they need them in writing, because a
contract is only as clear as its text. A GAEB file carries these answers from one party to
the next.

GAEB has not invented the steps. Fee regulations, procurement rules and contract law ask for
them anyway. The HOAI, the German fee regulation for architects and engineers, divides the
work of the planner into nine service phases:

| Step | Service phase | What happens | Documents |
|---|---|---|---|
| Preliminary design | 2 | the client compares the costs with the money there is | 51 |
| Final design | 3 | the costs are calculated in more detail and compared again | 51 |
| Preparing the tender | 6 | the planner describes the work trade by trade, determines the quantities and enters prices of their own | 31, 81, 82 |
| Tender | 7 | bidders calculate their prices; the planner checks the bids and compares them item by item | 83, 84, 85 |
| Award | 7 | the client accepts a bid, and with that there is a contract | 86, 87 |
| Construction | 8 | the work is measured, billed and checked against the contract | 31, 89, 89B |
| Changes | 7, 8 | additional or changed work gets a price and is ordered | 83 to 87 |
| Final costs | 8 | it is determined what the building has really cost | 51 |

These rules shape the documents:

| Rule | Applies to |
|---|---|
| BGB, the civil code | every contract for work |
| VOB/B, general terms for construction contracts | contracts that agree on it |
| VOB/A, rules for awarding construction work | public clients |
| VHB, the procurement manual of the federation | federal construction work |
| UStG, the VAT act | invoices |

The VHB also says what a file is worth: it is only a working aid, and the written version
prevails, unless the files are exchanged through a tender platform.

### What runs through all steps

This is our reading of the sources:

- **The ordinal number holds everything together.** Tender, bid, contract, measurement and
  invoice speak of the same item by its number. It must therefore not change.
- **Everybody decides their own part.** The client decides on the work and the quantities,
  the bidder on the prices. Anyone who wants to offer different work writes an alternative
  bid.
- **Less is open from step to step.** A tender may ask for alternatives, and nobody knows the
  prices yet. The contract says which of them is carried out, and the invoice only contains
  what was done.

## The processes

GAEB groups the phases into processes:

| Process | Phases | Purpose |
|---|---|---|
| [Costs and calculation](processes/costs-and-calculation.md) | 50.1, 50.2, 51.1, 51.2, 52 | Construction cost catalogue (50), costs of a project (51), calculation of the prices of a BoQ (52) |
| [Bill of quantities](processes/bill-of-quantities.md) | 80–87 | Tender and award of construction work |
| [Time contract](processes/time-contract.md) | 83Z, 84Z, 86ZR, 86ZE | Master agreement for recurring work, and the call orders under it |
| [Trade](processes/trade.md) | 93, 94, 96, 97 | Orders of a trade business from a wholesaler |
| [Quantity determination](processes/quantity-determination.md) | 31 | How the quantities were planned, or measured after the work |
| [Invoice](processes/invoice.md) | 89, 89B | Billing of the work |

This is how they refer to each other:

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

Each document is a message from one party to another. It answers the previous one and gives
the recipient what they need for the next step. The technical documentation shows between
whom each phase is exchanged (chapter 3).

**Planning:** the client wants to build, and the planner works out what and at what cost.

| Phase | From → to | Why it is written | What is new in it | What the recipient does next |
|---|---|---|---|---|
| [50 Cost catalogue](processes/costs-and-calculation.md#construction-cost-catalogue-50) | anyone | to share prices of building components | typical prices, without a project | estimates the costs of a project |
| [51 Cost determination](processes/costs-and-calculation.md#cost-determination-51) | planner ↔ client | to know what the building will cost, or has cost | costs by building component | decides on the design and the budget |
| [81 Specification](processes/bill-of-quantities.md#specification-81) | planner ↔ client | to describe the work | texts, quantities, kinds of items | checks it and prepares the tender |
| [82 Cost estimate](processes/bill-of-quantities.md#cost-estimate-82) | planner ↔ client | to know a fair price before the bids arrive | estimated prices | compares them with the budget and the bids |

**Tender and award:** the client looks for a contractor.

| Phase | From → to | Why it is written | What is new in it | What the recipient does next |
|---|---|---|---|---|
| [83 Request for bids](processes/bill-of-quantities.md#request-for-bids-83) | client → bidders | "What does this cost with you?" | deadline and conditions; no prices | calculates the prices |
| [93 Price inquiry](processes/trade.md) | bidder → supplier | the bidder needs the prices of the materials | articles and quantities | sends a quotation |
| [94 Quotation](processes/trade.md) | supplier → bidder | to answer the inquiry | prices of the materials | uses them in the bid |
| [52 Calculation data](processes/costs-and-calculation.md#calculation-52) | bidder ↔ bidder | the members of a consortium calculate one bid together | the costs behind the prices | adds its own part and sends the bid |
| [84 Bid](processes/bill-of-quantities.md#bid-84) | bidder → client | "I will do it at this price." | prices, and what the tender left to the bidder | checks and compares the bids |
| [85 Alternative bid](processes/bill-of-quantities.md#alternative-bid-85) | bidder → client | to propose another way to do the work | changed and new items with prices | decides whether to accept it |
| [86 Contract award](processes/bill-of-quantities.md#contract-award-86) | client → contractor | to accept the best bid | the decision what is ordered | does the work |
| [87 Order confirmation](processes/bill-of-quantities.md#order-confirmation-87) | contractor → client | to confirm the contract | the confirmation | relies on it |

**Construction and billing:** the contractor does the work and wants to be paid.

| Phase | From → to | Why it is written | What is new in it | What the recipient does next |
|---|---|---|---|---|
| [96 Purchase order](processes/trade.md) | contractor → supplier | the materials are needed on site | what is delivered when and where | confirms and delivers |
| [97 Purchase order confirmation](processes/trade.md) | supplier → contractor | to accept the order | confirmed quantities, prices and dates | plans with the delivery |
| [31 Quantity determination](processes/quantity-determination.md) | contractor ↔ client ↔ planner | to prove how much work was done; before the tender also to show how the quantities follow from the drawings | the calculation of each quantity; no texts and prices | checks them |
| [89 Invoice, 89B](processes/invoice.md) | contractor → client | to be paid for the work done | billed quantities, payments so far | checks it, adds audit notes and pays |

**Changes:** if other or more work is needed during construction, the steps of the tender are
repeated for a [change order](03-cross-cutting-patterns.md#change-orders).

**Recurring work:** a [time contract](processes/time-contract.md) separates the prices from
the orders. The client sets most of the prices (83Z), the bidder answers with a markup or
markdown in percent (84Z), and the award (86ZR) combines both. Later, each call order
(86ZE) only says what is needed and how much of it.

The universal BoQ data (80) can go from anyone to anyone and stands for no step.

## Sources

Besides GAEB: HOAI 2021 annex 10 (buildings), VOB/A 2019 part 1, VOB/B 2016, BGB, UStG and
the VHB of 2017 with its updates up to 2020. The pages of the processes name the sections.
