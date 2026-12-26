# The house of Max Mustermann

The renovation of a family house from the first cost estimate to the yearly service, told by the
files that the parties send each other. It uses every kind of document that the library supports.

```bash
just example
```

The program prints the story and writes all files to `output/`, so that you can open them in
any other GAEB program. It is also an integration test: it stops if a file is incomplete, if
an amount is wrong, or if a kind of document was not used.

The people, the house and the prices are made up. The steps are real: they follow the service
phases (Leistungsphasen, LPH) of the HOAI and the cost groups of DIN 276. The
[domain documentation](../../docs/gaeb-schema/01-processes-and-phases.md) explains them.

## The project

Max Mustermann owns a family house from 1974. It loses heat everywhere, so he wants a new
insulated roof, new windows, an insulated facade, and ventilation with heat recovery. He has
125,000 € including VAT.

All four belong together:

- New windows and a new roof make the house airtight. Moist air no longer gets out by itself, so a
  ventilation concept (DIN 1946-6) is needed. Fans with heat recovery then keep the heat inside.
- The insulated wall is thicker. The roof has to reach further out, the windows sit flush with
  the insulation, and the holes for the ventilation come before the insulation.
- Roof, windows and facade share one scaffold.

The design meets the U-values that the BEG asks for a grant: 0.14 W/(m²K) for the roof, 0.20 for the
wall and 0.95 for the windows.

| Who | Role | Program writes |
| --- | --- | --- |
| Max Mustermann | client (Bauherr), decides and pays | reads only |
| Linden Architects | plans, prepares the tenders, checks the work and the invoices | 3.4 |
| Holzer Carpentry | bids for the roof, and wins | 3.3 |
| Spengler Sheet Metal | Holzer's partner for the gutters | 3.3 |
| Kessler Roofing | also bids for the roof | 3.2 |
| Klar Windows | bids for the windows, and wins | 3.3 |
| Span Joinery | also bids for the windows, with an old program | 3.1 |
| Brise Ventilation | installs the ventilation, and later looks after it | 3.3 |
| Putz Facades | insulates the facade, with an idea of its own | 3.3 |
| Nord Building Supplies | sells the roof tiles to Holzer | 3.1 |

The usual costs and the standard items come from an institute.

## The way of the documents

```mermaid
flowchart TB
    subgraph P1["1 Planning: LPH 2 and 3"]
        X50["50 Cost catalogue"] --> X51a["51 Rough estimate"] --> X51b["51 Cost calculation"]
    end
    subgraph P2["2 Preparing the tenders: LPH 5 and 6"]
        D["Drawings<br/>(no GAEB file)"] --> X81
        X80["80 Item library"] --> X81["81 Specification"] --> X82["82 Priced bill"]
    end
    subgraph P3["3 Bids and award: LPH 7"]
        X83["83 Tenders"] --> X84["84 Bids"] --> X86["86 Orders"] --> X87["87 Confirmation"]
        X93["93 Price inquiry"] --> X94["94 Quotation"] --> X52["52 Calculation"] --> X84
        X83 --> X93
        X83 --> X85["85 Alternative bid"] --> X86
    end
    subgraph P4["4 Construction: LPH 8"]
        X96["96 Purchase order"] --> X97["97 Its confirmation"]
        CO["83, 84, 86 Change order"] --> X89
        X31["31 Measurements"] --> X89["89 Invoices"] --> X51c["51 Final costs"]
        X31 --> X89B["89B Invoice supplement"]
    end
    subgraph P5["5 Operation: LPH 9"]
        X50b["50 Cost catalogue<br/>for the next project"]
        X83Z["83Z Tender"] --> X84Z["84Z Bid"] --> X86ZR["86ZR Time contract"]
        X86ZR --> X86ZE["86ZE Call order"] --> X31b["31 Measurement"] --> X89b["89 Invoice"]
    end
    X51b -. "budget" .-> X82
    X82 --> X83
    X94 --> X96
    X86 --> X96
    X86 --> CO
    X86 --> X31
    X51c --> X50b
```

## The story

### 1. Planning (LPH 2 and 3)

The architect knows from a cost catalogue what a roof or an insulated wall usually costs. With
the size of the house, this gives a rough estimate, and Max compares it with his budget. With
the final design, the architect calculates the costs again, now by the third level of DIN 276
and with the area of the roof as a formula.

### 2. Preparing the tenders (LPH 5 and 6)

First, the architect draws every detail (Ausführungsplanung, LPH 5). With the quantities from
these drawings and with standard texts, the architect writes a bill of quantities for the whole
house. Some things are still open: the gutters can be of zinc or copper (alternative), and nobody
knows how much of the old plaster is loose or what needs work by the hour (provisional items).

The architect then enters the usual price of every item. This is the most exact estimate
before there are bids, and it is compared with the cost calculation. Each trade gets its
part of the bill as a tender, without these prices.

### 3. Bids and award (LPH 7)

- **Roof:** Holzer asks the supplier for the price of the tiles, calculates together with Spengler
  and sends a bid. Kessler can only read version 3.2, so the tender is converted for them. The
  architect compares the prices item by item. Holzer gets the order, with gutters of copper.
- **Windows:** Klar and Span send bids. The old program of Span multiplies wrong, which shows
  when the file is read. Klar is cheaper.
- **Ventilation:** Brise installs six units that work in pairs, and two exhaust fans for the
  kitchen and the bathroom.
- **Facade:** Putz offers other boards that insulate as well and cost less. That is an alternative
  bid, and Max accepts it.

### 4. Construction (LPH 8)

- Holzer orders the tiles.
- Below the old tiles, the ends of six rafters are rotten. Nobody could see that before. This
  becomes a change order: Max asks for the repair, Holzer offers a price, and Max agrees.
- After four weeks, Holzer and the architect measure what is done, and Holzer sends the first
  invoice. Max keeps 5 % as security, as agreed in the contract.
- The windows, the ventilation and the facade follow. Each company measures its work and sends
  an invoice.
- Spengler installs the gutters and bills them to Holzer. An e-invoice between companies has no place
  for the bill of quantities, so an invoice supplement goes with it. Max is a private person, so
  he does not need an e-invoice.
- The final invoice of Holzer contains all measurements and the change order, less the first
  payment. The architect checks it and cuts two hours without a signed time sheet.
- The architect adds up what the renovation has really cost.

### 5. Operation (LPH 9)

- The architect turns the final costs into a cost catalogue for the next project.
- The ventilation needs new filters and a cleaning every year. Max gives Brise a contract for four
  years. The prices are fixed, and Brise offers a percentage above or below them. Such
  time contracts are common for towns and housing companies. A private owner would rarely write
  one, but the documents are the same.
- In October, Max orders the first service with a call order. Brise measures and sends an invoice
  with the prices of the time contract.

## The costs at each stage

The program compares the costs after every step. DIN 276 has a name for each stage:

| Stage | DIN 276 | LPH | Comes from |
| --- | --- | --- | --- |
| Rough estimate | Kostenschätzung | 2 | the size of the house and usual costs |
| Cost calculation | Kostenberechnung | 3 | the final design |
| Priced bill | Kostenvoranschlag | 6 | the drawings of LPH 5 and usual prices |
| Contracts | Kostenanschlag | 7 | the bids that Max has accepted |
| Final costs | Kostenfeststellung | 8 | the checked invoices |

## The files

| File | What it is for |
| --- | --- |
| `__main__.py` | tells the story in five chapters |
| `planning.py`, `tendering.py`, `award.py`, `construction.py`, `operation.py` | one chapter each |
| `bills.py` | the standard items, and which of them the house needs |
| `prices.py` | what the bidders ask for |
| `measuring.py` | rows by REB 23.003, and invoices for the measured work |
| `costs.py` | the costs by DIN 276 at each stage |
| `project.py` | the parties, and how they send each other files |
| `display.py` | everything that is printed |
