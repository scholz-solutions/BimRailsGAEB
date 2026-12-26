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

### The rules behind it

The GAEB documents did not invent these steps. They carry what fee regulations, procurement
rules and contract law ask for anyway:

| Step | Service phase of the planner (HOAI) | Documents | Why the step exists |
|---|---|---|---|
| Preliminary design | 2 | 51 Kostenschätzung | the client compares the costs with the money there is |
| Final design | 3 | 51 Kostenberechnung | it is compared with the Kostenschätzung |
| Preparing the tender | 6 | 81, 82 | the planner writes the bills by trade, determines the quantities, enters own prices and compares them with the Kostenberechnung |
| Tender | 7 | 83, 84, 85 | the bids are obtained, checked and compared item by item, also with the prices of the planner |
| Award | 7 | 51 Kostenanschlag, 86, 87 | the planner puts the contract documents together and helps with the award |
| Construction | 8, bids for change orders 7 | 31, 89, 83 to 86 for change orders | the planner measures together with the contractor, checks the invoices and compares them with the contract |
| Final costs | 8 | 51 Kostenfeststellung | it shows what the building has really cost |

The [stages of a cost determination](processes/costs-and-calculation.md#the-stages-of-a-cost-determination)
are described on their own page.

- **The tender has to be complete.** Every bidder must understand it in the same way and be
  able to calculate safely (VOB/A § 7). For a contract with unit prices, the client states
  the quantities (VOB/A § 4). Standard texts such as STLB-Bau help with the wording.
- **The bid is the offer to conclude a contract**, and it binds the bidder (BGB § 145).
  Texts and quantities therefore belong to the bid just like the prices. The bidder must not
  change the tender documents, but may hand in a short version of the bill. For that, the
  bidder accepts the wording of the client as the only binding one, and the short version
  has all ordinal numbers in the same order and with the same numbers (VOB/A § 13).
- **The award accepts the bid.** An acceptance with changes counts as a new offer
  (BGB § 150), so the bidder then has to declare whether they accept it (VOB/A § 18).
- **What was really done is paid**, at the unit prices of the contract (VOB/B § 2). The
  quantity of the contract still matters: if the work differs from it by more than 10 %, a
  new price can be demanded. GAEB has a separate unit price for quantities above 110 %.
- **The invoice must be verifiable.** It keeps the order and the names of the contract, comes
  with the measurements, and shows changes to the contract separately (VOB/B § 14). Interim
  payments need such a proof as well (VOB/B § 16).
- **Changes need a new price**, which is derived from how the price of the contract was
  calculated (VOB/B § 2, BGB § 650c). That is one reason why clients ask for the components
  of the unit prices.
- **Tax law has its own rules for the invoice.** An electronic invoice follows the European
  standard EN 16931, e.g. as XRechnung, unless both sides agree on another suitable format
  (UStG § 14). The invoice information (89B) explains such an invoice.
- **Recurring maintenance** is the only case in which the client may set the prices and the
  bidders go above or below them, and even there it is the exception (VOB/A § 4). This is the
  [time contract](processes/time-contract.md).

VOB/A and the procurement manual of the federation (VHB) bind public clients; others can
agree on something else. The VHB also says what a file is worth: it is only a working aid, and
the written version prevails, unless the files are exchanged through a tender platform.
Beyond the bill, a file can be linked to the building model, so that each item points to its
building components (DIN SPEC 91350).

Sources: HOAI 2021 annex 10 (buildings), VOB/A 2019, VOB/B 2016, BGB, UStG and the VHB of 2017 with its updates up to 2020.

### What follows from this

This is our reading of the sources:

- **The bid is complete, the file (84) is its short version.** The schema has no place for
  the texts of the items in this phase, only for the text complements of the bidder. The
  texts of the client still apply. The ordinal numbers connect both, which is why they must
  not change. The contract (86) states everything again.
- **From step to step, less is open.** The tender may leave a choice: the client names a base
  and alternatives, and nobody knows the prices yet. A bid can only have one price. So the
  base counts, and an alternative is only offered with its unit price, just like a
  provisional item without a total. The client usually makes the choice before the award,
  and the invoice only contains what was done. Public clients should avoid such items: VOB/A
  allows provisional items only as an exception, and the VHB forbids both kinds.
- **Everybody only decides their own part.** The client decides on the work and the
  quantities, the bidder on the prices. Anyone who wants to offer something different writes
  an alternative bid.
