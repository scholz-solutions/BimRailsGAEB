# Model

This diagram shows the entities of the model and how they relate. An **entity** (blue) has
a key (`PK`) that other parts of the document, or the document of the next phase, use to
refer to it. The document (green) contains everything else.

A solid line means that the upper object contains the lower one, a dashed line is a
reference. Objects without a key, e.g. an address, are left out. If an entity contains or
refers to another one through such an object, the line connects the two entities.

All types and fields are described in the
[Python API](../../bindings/python/python/bimrails_gaeb/_core.pyi) and in the Rust
documentation (`cargo doc --open -p bimrails-gaeb`). The
[glossary](../gaeb-schema/README.md#glossary) has the German terms. To find the field for an
XML element, search for the name of the element in the
[source of the model](../../crates/bimrails-gaeb/src/model).

## Entities

```mermaid
erDiagram
    direction LR
    classDef root fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef entity fill:#d0ebff,stroke:#1971c2,color:#1b1b1b
    BillOfQuantities:::entity {
        String id PK "@ID"
    }
    Catalogue:::entity {
        String id PK "CtlgID"
    }
    Category:::entity {
        String id PK "@ID"
    }
    ChangeOrder:::entity {
        String number PK "CONo"
    }
    ConsortiumMember:::entity {
        String id PK "@ID"
    }
    CostDetermination:::entity {
        String id PK "@ID"
    }
    CostElement:::entity {
        String id PK "@ID"
    }
    CostSection:::entity {
        String id PK "@ID"
    }
    CostType:::entity {
        String key PK "@Key"
    }
    Description:::entity {
        String id PK "@ID"
    }
    Document:::root {
    }
    Item:::entity {
        String id PK "@ID"
    }
    LotGroup:::entity {
        String id PK "@ID"
    }
    MarkupItem:::entity {
        String id PK "@ID"
    }
    MaterialItem:::entity {
        String id PK "@ID"
    }
    OrderItem:::entity {
        String id PK "@ID"
    }
    PerformanceDescription:::entity {
        String id PK "@ID"
    }
    Project:::entity {
        String id PK "PrjID"
    }
    RawMaterialPrice:::entity {
        String id PK "Kind/@ID"
    }
    Remark:::entity {
        String id PK "@ID"
    }
    SubDescription:::entity {
        String number PK "SubDNo"
    }
    SustainabilityIndicatorInfo:::entity {
        String key PK "@Key"
    }
    TextComplement:::entity {
        String id PK "@ID"
        String mark PK "@MarkLbl"
    }
    BillOfQuantities ||--o{ Catalogue : has
    BillOfQuantities ||--o{ Category : has
    BillOfQuantities ||--o{ CostType : has
    BillOfQuantities ||--o{ Item : has
    BillOfQuantities ||--o{ LotGroup : has
    BillOfQuantities ||--o{ MarkupItem : has
    BillOfQuantities ||--o{ MaterialItem : has
    BillOfQuantities ||--o{ PerformanceDescription : has
    BillOfQuantities ||--o{ Remark : has
    BillOfQuantities ||--o{ SustainabilityIndicatorInfo : has
    Category ||--o{ Category : has
    Category ||--o{ Item : has
    Category ||--o{ MarkupItem : has
    Category ||--o{ MaterialItem : has
    Category ||--o{ PerformanceDescription : has
    Category ||--o{ Remark : has
    CostDetermination ||--o{ BillOfQuantities : has
    CostDetermination ||--o{ Catalogue : has
    CostDetermination ||--o{ ConsortiumMember : has
    CostDetermination ||--o{ CostElement : has
    CostDetermination ||--o{ CostSection : has
    CostElement }o..o{ Category : refers
    CostElement }o..o{ ConsortiumMember : refers
    CostElement ||--o{ CostElement : has
    CostElement }o..o{ CostElement : refers
    CostElement ||--o| Description : has
    CostElement ||--o{ Item : has
    CostElement }o..o{ Item : refers
    CostSection ||--o{ CostElement : has
    CostSection ||--o{ CostSection : has
    Description ||--o{ TextComplement : has
    Document ||--o| BillOfQuantities : has
    Document }o..o{ BillOfQuantities : refers
    Document }o..o{ Category : refers
    Document ||--o{ Catalogue : has
    Document ||--o{ ChangeOrder : has
    Document ||--o| CostDetermination : has
    Document }o..o{ Item : refers
    Document }o..o{ LotGroup : refers
    Document ||--o{ OrderItem : has
    Document ||--o| Project : has
    Document ||--o{ RawMaterialPrice : has
    Document }o..o{ RawMaterialPrice : refers
    Item }o..o{ CostType : refers
    Item ||--o| Description : has
    Item }o..o{ Item : refers
    Item }o..o| MarkupItem : refers
    Item }o..o| PerformanceDescription : refers
    Item ||--o{ SubDescription : has
    Item }o..o{ SustainabilityIndicatorInfo : refers
    LotGroup }o..o{ Category : refers
    MarkupItem ||--o| Description : has
    MarkupItem }o..o{ Item : refers
    MarkupItem }o..o| MarkupItem : refers
    MarkupItem }o..o| PerformanceDescription : refers
    MaterialItem ||--o| Description : has
    OrderItem ||--o| Description : has
    OrderItem }o..o| OrderItem : refers
    OrderItem }o..o{ RawMaterialPrice : refers
    PerformanceDescription ||--o{ Description : has
    Remark ||--o| Description : has
    SubDescription ||--o| Description : has
```

To keep the diagram readable, references to two types are not drawn:

- Nearly every entity can refer to a `Catalogue`.
- `BillOfQuantities`, `Category`, `Item`, `MarkupItem`, `PerformanceDescription` and
  `Remark` can refer to a `ChangeOrder`.
