# The old schoolhouse

A construction project from the first cost estimate to maintenance, told by the files that the
parties send each other. It uses every kind of document that the library supports.

```bash
just example
```

The program prints the story and writes all files to `output/`, so that you can open them in
any other GAEB program. It is also an integration test: it stops if a file is incomplete, if
an amount is wrong, or if a kind of document was not used.

The project, the people and the prices are made up. The steps are real: they follow the service
phases (Leistungsphasen, LPH) of the HOAI, the cost groups of DIN 276 and the VOB. The
[domain documentation](../../docs/gaeb-schema/01-processes-and-phases.md) explains them.

## The project

The old schoolhouse of Musterstadt, built in 1912, becomes a community centre. It needs a new
roof and new windows. The town council has approved 250,000 € including VAT.

| Who | Role | Program writes |
| --- | --- | --- |
| Town of Musterstadt | client (Bauherrin) | 3.4 |
| Linden Architects | plans, prepares the tenders, checks the work and the invoices | 3.4 |
| Holzer Carpentry | bids for the roof together with Spengler, and wins | 3.3 |
| Spengler Sheet Metal | Holzer's partner for the gutters | 3.3 |
| Kessler Roofing | also bids for the roof, and later maintains it | 3.2 |
| Klar Windows | bids for the windows with an idea of its own, and wins | 3.3 |
| Span Joinery | also bids for the windows, with an old program | 3.1 |
| Nord Building Supplies | sells the roof tiles to Holzer | 3.1 |

## The way of the documents

```mermaid
flowchart TB
    subgraph P1["1 Planning: LPH 2 and 3"]
        X50["50 Cost catalogue"] --> X51a["51 Rough estimate"] --> X51b["51 Cost calculation"]
    end
    subgraph P2["2 Preparing the tender: LPH 6"]
        X80["80 Item library"] --> X81["81 Specification"] --> X82["82 Priced bill"] --> X83["83 Tender"]
    end
    subgraph P3["3 Bids and award: LPH 7"]
        X93["93 Price inquiry"] --> X94["94 Quotation"] --> X52["52 Calculation"] --> X84["84 Bids"]
        X84 --> X86["86 Order"] --> X87["87 Confirmation"]
        X85["85 Alternative bid"] --> X86
    end
    subgraph P4["4 Construction: LPH 8"]
        X96["96 Purchase order"] --> X97["97 Its confirmation"]
        X31["31 Measurements"] --> X89["89 Invoices, 89B supplement"]
        CO["83, 84, 86 Change order"] --> X89
        X89 --> X51c["51 Final costs"]
    end
    subgraph P5["5 Operation: LPH 9"]
        X50b["50 Cost catalogue<br/>for the next project"]
        X83Z["83Z Tender"] --> X84Z["84Z Bids"] --> X86ZR["86ZR Time contract"]
        X86ZR --> X86ZE["86ZE Call order"] --> X31b["31 Measurement"] --> X89b["89 Invoice"]
    end
    X51b -. "budget" .-> X82
    X83 --> X93
    X83 --> X85
    X94 --> X96
    X86 --> X96
    X86 --> X31
    X86 --> CO
    X51c --> X50b
```

## The story

### 1. Planning (LPH 2 and 3)

The architect knows from a cost catalogue what a roof and a window usually cost. With the
areas of the first sketch, this gives a rough estimate. The town compares it with its budget.
With the final design, the architect calculates the costs again, now by the third level of
DIN 276 and with the area of the roof as a formula.

### 2. Preparing the tender (LPH 6)

The architect takes the standard items of the town and writes one bill for the roof
and one for the windows. The town reads the specification. Two things are still open, so the
bill of the roof has an alternative (gutters of copper instead of zinc) and a provisional item
(new boards, if the old ones are damaged). The architect then prices both bills and compares
them with the cost calculation. The tenders go out without these prices.

### 3. Bids and award (LPH 7)

- **Roof:** Holzer asks the supplier for the price of the tiles, calculates together with Spengler
  and sends a bid. Kessler can only read version 3.2, so the tender is converted for them. The
  architect compares the prices item by item. Holzer gets the order, with the gutters of
  copper.
- **Windows:** Klar does not want to replace the six historic windows of the staircase but to
  repair them. That is an alternative bid. The old program of Span writes version 3.1 and adds
  up wrong, which shows when the file is read. The town accepts the idea of Klar.

### 4. Construction (LPH 8)

- Holzer orders the tiles.
- After four weeks, Holzer and the architect measure together what is done, and Holzer sends
  the first invoice. The town keeps 5 % as security.
- Below the old tiles, the ends of 14 rafters are rotten. Nobody could see that before. This
  becomes a change order: the town asks for a price, Holzer offers one, and the town approves
  it. Holzer also wants money for a longer way to the landfill. The town rejects this.
- The final invoice contains all measurements and the approved change order, less the first
  payment. The architect checks it and cuts two hours without a signed time sheet.
- Klar has to send an XRechnung to the town. It has no place for the bill, so an invoice
  supplement goes with it.
- The architect adds up what the building has really cost.

### 5. Operation (LPH 9)

- The architect turns the final costs into a cost catalogue for the next project.
- The town needs somebody for small repairs of all its roofs, for four years. It sets the
  prices, and the bidders offer a percentage above or below them. Kessler wins this time
  contract.
- A storm damages the roof of the fire station. The town calls Kessler with a call order.
  Kessler repairs the roof, measures and sends an invoice with the prices of the time contract.

## The files

| File | What it is for |
| --- | --- |
| `__main__.py` | tells the story in five chapters |
| `planning.py`, `tendering.py`, `award.py`, `construction.py`, `operation.py` | one chapter each |
| `bills.py` | the standard items of the town, and bills with a selection of them |
| `prices.py` | what the bidders ask for |
| `measuring.py` | rows by REB 23.003, and invoices for the measured work |
| `costs.py` | the costs by DIN 276 at each stage |
| `project.py` | the parties, and how they send each other files |
| `display.py` | everything that is printed |
