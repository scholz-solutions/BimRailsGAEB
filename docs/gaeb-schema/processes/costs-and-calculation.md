# Costs and calculation (50.1, 50.2, 51.1, 51.2, 52)

This process covers the costs of a construction project and the prices of a bill of
quantities. The schemas provide no reference between the phases.

| Phase | Question |
|---|---|
| 50 Construction cost catalogue (Baukostenkatalog) | What do building components usually cost? |
| 51 Cost determination (Kostenermittlung) | What will this building cost, or what has it cost? |
| 52 Calculation data (Kalkulationsdaten) | How does a bidder arrive at a price? |

Phases 50 and 51 have two variants, which differ in the numbers of sections and elements:

- **.1**: each has only the part of the number for its own level; the full number results
  together with the levels above. This is common for numbers such as 1 / 1.1 / 1.1.1.
- **.2**: each has the full number. This is common for the cost groups of DIN 276, such as
  300 / 310 / 314.

## Construction cost catalogue (50)

Early in a project there are no bills yet, so the planner estimates with prices from other
buildings. A cost catalogue contains such prices of building components and elements,
independent of a project. The elements can be described by items of a BoQ. The structure is
that of a cost determination.

## Cost determination (51)

The planner tells the client what the building costs, at first as a rough estimate and in the
end as a fact. The client uses it to decide on the design and to provide the money.

A cost determination looks at the building not by work but by **costs**, e.g. according to
DIN 276, the German standard for building costs. It consists of cost
sections and cost elements, which are linked to BoQ items as needed.

```mermaid
flowchart TB
    CD["Cost determination"] --> CS1["Cost section<br/>e.g. cost group 300"]
    CS1 --> CS2["Cost section<br/>e.g. cost group 330"]
    CS2 --> E1["Cost element<br/>e.g. exterior wall"]
    E1 --> E2["Sub-element<br/>(not in 50.1)"]
    E1 -.reference.-> BOQ["BoQ item / BoQ category"]
    CS2 --> D["Dimension element"]
    CS2 --> CAT["Category element"]
```

| Term | Content |
|---|---|
| Cost determination | Kind, method (by area, by comparison with other buildings, by elements, other), price level, information status with the underlying documents |
| Cost section | Breakdown level, e.g. cost group; with share and total |
| Cost element | Element with quantity, unit, unit price, markup and total; for catalogue data a price range from/mean/to |
| Dimension element | Element with quantity, unit and markup, without price |
| Category element | Element with markup, without quantity and price |
| Property | Named value with a formula and its result, possibly with a reference to a CAD object |

GAEB does not explain what dimension and category elements are for.

A cost determination can contain several BoQs. A cost element can refer to their items and
categories, to other elements and to members of a consortium. All but the last can have a
share in percent and a kind (base, alternative, optional). A reference to an item can also
replace values of the item. Only in 51, an element can refer to an item of the project's BoQ
in another file, by the BoQ name and the ordinal number.

### The stages of a cost determination

The planning status decides which stage a cost determination has. GAEB names four. DIN 276 of
2018 has
[two more](https://www.bauprofessor.de/din-276-kosten-im-bauwesen/): the Kostenrahmen before
them, and the Kostenvoranschlag between Kostenberechnung and Kostenanschlag. All of them use
phase 51. Each stage is compared with the one before, so that the client notices early if the
building gets too expensive.

| Stage | Service phase (HOAI) | Purpose |
|---|---|---|
| Kostenschätzung (rough estimate) | 2 | for decisions in preliminary planning; compared with the money there is |
| Kostenberechnung (cost calculation) | 3 | detailed determination of the expected costs |
| Kostenvoranschlag (priced bills) | 6 | the most exact estimate before there are bids; the quantities come from the drawings of phase 5 |
| Kostenanschlag (cost estimate) | 7 | costs from bids and orders, for decisions on the award and the construction |
| Kostenfeststellung (final cost statement) | 8 | determination of the costs actually incurred on the basis of the checked final invoice |

For buildings, [HOAI 2021](https://www.hoai.de/wp-content/uploads/2021/01/HOAI-2021_clean.pdf)
does not use the names Kostenvoranschlag and Kostenanschlag. It describes the work: in phase 6,
the planner prices the bills of quantities and compares them with the Kostenberechnung. In phase 7,
the bids are compared with these priced bills. Phase 5 has the drawings, but no
costs. Some sources still assign the Kostenvoranschlag to it, because it is based on them.

The cost determination has no field for the stage. Its optional kind seems to be meant for
it, but GAEB does not say which of the English values (cost estimate, cost estimation, cost
determination, cost planning, other) stands for which stage.

The name Kostenanschlag has two meanings: the stage above, and in GAEB also
[phase 82](bill-of-quantities.md#cost-estimate-82), a BoQ with the prices that the planner expects.
DIN 276 of 2018 calls such a priced bill a
[Kostenvoranschlag](https://byak.de/data/pdfs/AuT/Normung/DAB_Artikel_ab_17-09/NN_19-01_DIN-276.pdf).

## Calculation (52)

A bidder calculates each unit price from the costs of wages, materials, plant and
subcontractors, and adds a markup. This phase carries that calculation.
[GAEB](https://www.gaeb.de/wp-content/uploads/2026/12/Fachdokumentation_GAEB-DA-XML_3.4_2026-09.pdf)
(section 10.3) names two uses: the members of a consortium (Bietergemeinschaft) prepare a bid
together, and databases provide standard costs.

In a consortium, each member calculates its part in its own program and sends it to the member that
leads the bid. That one checks whether both use the same cost types and markups, and that
common costs such as the site setup
[are not counted twice](https://baugpt.com/wissen/lexikon/gaeb-x52). Then it sends one bid (84)
for all. The [example project](../../../examples/family_house/README.md#two-companies-one-bid-52)
shows this with numbers.

GAEB does not name main contractors and their subcontractors. A subcontractor does not have to
show its costs: it can send a normal bid (84), and the main contractor adds
[a markup to that price](https://www.bauprofessor.de/austausch-zwischen-eigen-und-fremdleistung/).
If both calculate together, the exchange works as in a consortium.

The calculation matters again after the award. If the work changes, the new price is derived
from how the price of the contract was calculated (VOB/B § 2). The contractor can also refer
to a calculation that was deposited with the client (Urkalkulation, BGB § 650c). The bid
itself (84) has only the components of the unit prices, if the client asks for them.

The calculation is a bill of quantities with these additions:

- **Cost types** are defined once for the BoQ, e.g. wages, material, plant, subcontractors.
  Each has a key, a label, a unit and a markup in percent.
- Each item can have any number of **cost approaches**. Each refers to a cost type and can
  contain quantity, unit, output (e.g. m²/h) and calculation value:
  calculation value = quantity × cost per unit / output.
- Markup items have no cost approaches.

A receiver can only import calculation data into a BoQ that it already has.

Cost types and cost approaches also exist in the universal BoQ data (80) and in the BoQs of a
cost determination (50, 51). The BoQs of 50 to 52 can also contain the item kinds of the
[time contract](time-contract.md).
