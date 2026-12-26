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
| Spengler Sheet Metal | installs the gutters for Holzer | 3.3 |
| Kessler Roofing | also bids for the roof | 3.2 |
| Klar Windows | bids for the windows, and wins | 3.3 |
| Span Joinery | also bids for the windows, with an old program | 3.1 |
| Brise Ventilation | installs the ventilation, and later looks after it | 3.3 |
| Kern Core Drilling | drills the holes for the ventilation, in a consortium with Brise | 3.2 |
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
        D["Drawings<br/>(no GAEB file)"] --> X31p["31 Planned quantities"] --> X81
        X80["80 Item library"] --> X81["81 Specification"] --> X82["82 Priced bill"]
    end
    subgraph P3["3 Bids and award: LPH 7"]
        X83["83 Tenders"] --> X84["84 Bids"] --> X86["86 Orders"] --> X87["87 Confirmation"]
        X83 --> X93["93 Price inquiry"] --> X94["94 Quotation"] --> X84
        X83 --> X52["52 Calculation<br/>of a partner"] --> X84
        X83 --> X85["85 Alternative bid"] --> X86
    end
    subgraph P4["4 Construction: LPH 8"]
        X96["96 Purchase order"] --> X97["97 Its confirmation"]
        CO["83, 84, 86 Change order"] --> X89
        X31["31 Measured quantities"] --> X89["89 Invoices"] --> X51c["51 Final costs"]
        X31 --> X89B["89B Invoice supplement"]
    end
    subgraph P5["5 Operation: LPH 9"]
        X50b["50 Cost catalogue<br/>for the next project"]
        X83Z["83Z Tender"] --> X84Z["84Z Bid"] --> X86ZR["86ZR Time contract"]
        X86ZR --> X86ZE["86ZE Call order"] --> X31b["31 Measured quantities"] --> X89b["89 Invoice"]
    end
    X51b -. "budget" .-> X82
    X82 --> X83
    X94 --> X96
    X86 --> X96
    X86 --> CO
    X86 --> X31
    X51c --> X50b
```

## The story, step by step

Every step creates a new file from the one before. The tables say what the new file takes over,
what is added, and who does it. The last column names the method of `WorkPackage`.

### 1. Planning (LPH 2 and 3)

Max wants to know if his money is enough.

| Step | What happens | Method |
| --- | --- | --- |
| 50 → 51 | The architect takes the usual costs of a roof or an insulated wall from a cost catalogue and adds the size of the house. The result is a rough estimate. Max compares it with his budget. | `create_cost_determination` |
| 51 → 51 | The final design is ready. The architect calculates the costs again, now by the third level of DIN 276 and with the area of the roof as a formula. | – |

### 2. Preparing the tenders (LPH 5 and 6)

The architect draws every detail (Ausführungsplanung, LPH 5) and then describes the work.

| Step | What happens | Method |
| --- | --- | --- |
| 80 → 81 | The architect chooses the items that the house needs from a library of standard texts. There are no quantities yet. Some things are still open: the gutters can be of zinc or copper (alternative), and nobody knows how much old plaster is loose (provisional item). | `create_specification` |
| drawings → 31 | For each item, the architect writes down how its quantity follows from the drawings, such as `2*9.8*6.3` for the two sides of the roof (Mengenermittlung). | `create_quantity_determination` |
| 31 → 81 | The results become the quantities of the items, rounded up. Now the specification is complete, and Max reads it. | – |
| 81 → 82 | The architect enters the usual price of every item. This is the most exact estimate before there are bids, and it is compared with the cost calculation. | `create_cost_estimate` |

### 3. Bids and award (LPH 7)

Each trade gets its part of the bill as a tender: roof, windows, ventilation and facade.

| Step | What happens | Method |
| --- | --- | --- |
| 82 → 83 | The architect removes the prices, because the bidders must not see them, and adds the deadline. Kessler can only read version 3.2, so this file is converted. | `create_tender` |
| 83 → 93 | Holzer needs the price of the roof tiles. The square metres of the tender become a number of tiles, and Holzer asks the supplier. | – |
| 93 → 94 | The supplier adds its prices. | `create_quotation` |
| 94 → 84 | Holzer adds a markup and its own work to the price of the tiles. That is one unit price in the bid. | `create_bid` |
| 83 → 52 | Kern calculates the core drilling for the ventilation and gives the costs to its partner Brise. See [below](#two-companies-one-bid-52). | `create_calculation` |
| 52 → 84 | Brise adds its own calculation. The bid contains only the unit prices, not the costs behind them. | `create_bid` |
| 83 → 85 | Putz offers other boards for the facade that insulate as well and cost less. The changed item gets a new text. That is an alternative bid. | `create_alternative_bid` |
| 84, 85 → 86 | The architect compares all prices item by item (Preisspiegel). Span's old program has multiplied wrong, which shows when the file is read. Then Max decides, for example for gutters of copper. The order joins the texts of the tender with the prices of the bid. | `compare_bids`, `create_order` |
| 86 → 87 | Holzer confirms the order. | `create_order_confirmation` |

#### Two companies, one bid (52)

Brise installs ventilation units but cannot drill holes through a wall. Kern can. So they bid
together as a consortium (Bietergemeinschaft), and Brise leads it. Both have their own program for
calculations, and that is what the calculation (52) is for:

1. Brise gives the tender to Kern. Both need the same bill, because costs can only be added to
   items that the other side also has.

2. Kern calculates the drilling and sends a file with only this item. An item has one cost approach
   (Kostenansatz) for each cost type:

   | Cost type | Quantity × costs per unit ÷ output | Costs | Markup | In the price |
   | --- | --- | --- | --- | --- |
   | Wages | 1 h × 48.00 € ÷ 0.8 holes | 60.00 € | 22 % | 73.20 € |
   | Material | 1 × 24.00 € | 24.00 € | 12 % | 26.88 € |
   | Plant | 1 h × 22.00 € ÷ 0.8 holes | 27.50 € | 10 % | 30.25 € |
   | **One hole** | | | | **130.33 €** |

3. Brise takes over the costs and checks two things. Do both use the same cost types and
   markups? And is nothing counted twice? Kern's material includes the sleeve in the wall, so
   Brise leaves it out.

4. Brise calculates the other items in the same way and sends one bid (84) for both.

If Kern were a subcontractor (Nachunternehmer) of Brise, it would often send only a bid (84) with
its price. Brise would then add a markup to that price. The calculation is for partners who
show each other their costs.

### 4. Construction (LPH 8)

The windows come first, then the holes for the ventilation, then the insulation around both.

| Step | What happens | Method |
| --- | --- | --- |
| 94 → 96 → 97 | Holzer orders the tiles from the quotation, some more for breakage, and the supplier confirms. | `create_purchase_order`, `create_purchase_order_confirmation` |
| 86 → 83 → 84 → 86 | Below the old tiles, the ends of six rafters are rotten. This change order (Nachtrag) repeats the steps of the award for one new item: Max asks for the repair, Holzer offers a price, Max agrees. | `create_tender`, `create_bid`, `create_order` |
| 86 → 31 | Each company measures what it has done, together with the architect (Aufmaß). It is the same kind of file as in the planning, but with the measures of the finished work. | `create_quantity_determination` |
| 86, 31 → 89 | Only measured work is paid. The invoice takes the quantities from the measurements, and the prices from the order and the change order. From the first invoice of Holzer, Max keeps 5 % as security, as agreed in the contract. The last one contains all work, less the first payment. | `create_invoice` |
| 89 → 89 | The architect checks the last invoice of Holzer and cuts two hours without a signed time sheet. | – |
| 86, 31 → 89B | Spengler installs the gutters and bills them to Holzer. An e-invoice between companies has no place for the bill of quantities, so a supplement goes with it. Max is a private person and does not need an e-invoice. | `create_invoice_supplement` |
| 89 → 51 | The architect adds up all checked invoices by the cost groups. This is what the renovation has really cost. | – |

### 5. Operation (LPH 9)

The ventilation needs new filters and a cleaning every year. Max gives Brise a contract for four
years. Such time contracts are common for towns and housing companies. A private owner would
rarely write one, but the documents are the same.

| Step | What happens | Method |
| --- | --- | --- |
| 51 → 50 | The architect divides the final costs by the size of the house, as a cost catalogue for the next project. | `create_cost_catalogue` |
| 80 → 83Z | The architect chooses the items for the service. This time the prices are already in the tender. | `create_time_contract_tender` |
| 83Z → 84Z | Brise only says how many percent more or less it wants, and names its hourly rate. | `create_bid` |
| 84Z → 86ZR | Max accepts. The prices are fixed for four years, but nothing is ordered yet. | `create_order` |
| 86ZR → 86ZE | In October, Max orders the first service. The call order only says what is needed and how much of it. | `create_call_order` |
| 86ZE → 31 → 89 | Brise measures and sends an invoice. The prices come from the time contract. | `create_quantity_determination`, `create_invoice` |

## The costs at each stage

The program compares the costs after every step. DIN 276 has a name for each stage:

| Stage | DIN 276 | LPH | Comes from |
| --- | --- | --- | --- |
| Rough estimate | Kostenschätzung | 2 | the size of the house and usual costs |
| Cost calculation | Kostenberechnung | 3 | the final design |
| Priced bill | Kostenvoranschlag | 6 | the quantities from the drawings of LPH 5, and usual prices |
| Contracts | Kostenanschlag | 7 | the bids that Max has accepted |
| Final costs | Kostenfeststellung | 8 | the checked invoices |

## The files

| File | What it is for |
| --- | --- |
| `__main__.py` | tells the story in five chapters |
| `planning.py`, `tendering.py`, `award.py`, `construction.py`, `operation.py` | one chapter each |
| `bills.py` | the standard items, which of them the house needs, and how much |
| `prices.py` | what the bidders ask for, and the costs behind it for the ventilation |
| `measuring.py` | quantities by REB 23.003, and invoices for the measured work |
| `costs.py` | the costs by DIN 276 at each stage |
| `project.py` | the parties, and how they send each other files |
| `display.py` | everything that is printed |
