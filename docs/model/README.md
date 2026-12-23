<!-- Generated from the annotations of the model; update with `just model-docs`. -->

# Model

The types of the crate `bimrails-gaeb` and how they relate. One model serves all
versions (3.1 to 3.4) and phases (80 to 87) of GAEB DA XML.

- An **entity** (blue) has an identity of its own: a key (`PK`) by which other
  parts of the document, or the document of the next phase, refer to it. Two
  entities with equal content are still two things.
- A **value object** (grey) has none. It belongs to the object that holds it, and
  two value objects with equal content are the same.
- The **root** (green) is the document. All others are part of it and are read and
  written with it: the document is the aggregate.

Solid lines are composition: the upper object holds the lower one. Dashed lines
are references: a foreign key (`FK`) holds the key of an entity.

## Entities

How the entities contain (solid) and refer to (dashed) each other, directly or through value objects.

```mermaid
erDiagram
    direction LR
    classDef root fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef entity fill:#d0ebff,stroke:#1971c2,color:#1b1b1b
    classDef value fill:#f1f3f5,stroke:#868e96,color:#1b1b1b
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
    PerformanceDescription:::entity {
        String id PK "@ID"
    }
    Project:::entity {
        String id PK "PrjID"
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
    BillOfQuantities ||--o{ PerformanceDescription : has
    BillOfQuantities ||--o{ Remark : has
    BillOfQuantities ||--o{ SustainabilityIndicatorInfo : has
    Category ||--o{ Category : has
    Category ||--o{ Item : has
    Category ||--o{ MarkupItem : has
    Category ||--o{ PerformanceDescription : has
    Category ||--o{ Remark : has
    Description ||--o{ TextComplement : has
    Document ||--o| BillOfQuantities : has
    Document }o..o{ BillOfQuantities : refers
    Document }o..o{ Category : refers
    Document ||--o{ ChangeOrder : has
    Document }o..o{ Item : refers
    Document }o..o{ LotGroup : refers
    Document ||--o| Project : has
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
    PerformanceDescription ||--o{ Description : has
    Remark ||--o| Description : has
    SubDescription ||--o| Description : has
```

Without lines, for there would be too many:

- `Catalogue` is referred to by `BillOfQuantities`, `Category`, `Description`, `Document`, `Item`, `LotGroup`, `MarkupItem`, `PerformanceDescription`, `Project`, `Remark`, `SubDescription`, `TextComplement`.
- `ChangeOrder` is referred to by `BillOfQuantities`, `Category`, `Item`, `MarkupItem`, `PerformanceDescription`, `Remark`.

| Type | Key | Meaning |
|---|---|---|
| `BillOfQuantities` | `id` (`@ID`) | A bill of quantities (Leistungsverzeichnis). |
| `Catalogue` | `id` (`CtlgID`) | A catalogue that catalogue assignments refer to. |
| `Category` | `id` (`@ID`) | A category, e.g. a lot, section or title. |
| `ChangeOrder` | `number` (`CONo`) | A change order (Nachtrag). |
| `CostType` | `key` (`@Key`) | A cost type of the cost approaches (Kostenart), only in catalogues. |
| `Description` | `id` (`@ID`) | The short and long text of an item, markup item, remark, performance description or sub-description. |
| `Item` | `id` (`@ID`) | An item (Position). |
| `LotGroup` | `id` (`@ID`) | A lot group (Losgruppe): lots that are awarded together. |
| `MarkupItem` | `id` (`@ID`) | A markup item (Zuschlagsposition): a markup in percent on other items. |
| `PerformanceDescription` | `id` (`@ID`) | A performance description (Ausführungsbeschreibung) that items refer to. |
| `Project` | `id` (`PrjID`) | A project. |
| `Remark` | `id` (`@ID`) | A remark (Hinweistext): text without quantity and price. |
| `SubDescription` | `number` (`SubDNo`) | A sub-description (Unterbeschreibung) of a leading description. |
| `SustainabilityIndicatorInfo` | `key` (`@Key`) | A sustainability indicator that items use. |
| `TextComplement` | `id` (`@ID`), `mark` (`@MarkLbl`) | A part of a text to be completed by the client or the bidder. |

## Whole model

1 root, 15 entities and 53 value objects with all their fields. The text behind a field is its place in the XML; `condition: path` parts give different places. Choices are not shown: what they hold is attached to the object that has the choice. `AdditionalText`, `Address`, `CatalogueAssignment`, `Text` have no lines from the objects that hold them, for there would be too many: the objects have them as fields.

```mermaid
erDiagram
    direction LR
    classDef root fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef entity fill:#d0ebff,stroke:#1971c2,color:#1b1b1b
    classDef value fill:#f1f3f5,stroke:#868e96,color:#1b1b1b
    AdditionalText:::value {
        Text detail "DetailAddText"
        Text outline "OutlineAddText"
    }
    Address:::value {
        String name "Name1"
        String name2 "Name2"
        String name3 "Name3"
        String name4 "Name4"
        String street "Street"
        String postal_code "PCode"
        String city "City"
        String country "Country"
        String location_number "ILN"
        String contact "Contact"
        String phone "Phone"
        String fax "Fax"
        String email "Email"
        String vat_id "VATID"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Alternative:::value {
        String group "<BoQCtgy>: ALNBGroupNo | ALNGroupNo"
        String number "<BoQCtgy>: ALNBSerNo | ALNSerNo"
        Acceptance accepted "Accepted"
    }
    Article:::value {
        String brand "Brand"
        String number "ArtNo"
        String quantity "Qty"
        String unit "QU"
        AdditionalText[] additional_texts "AddText"
        Text outline "ArtOutline"
    }
    AwardInfo:::value {
        String bill_id "BoQID"
        Procedure procedure "Cat"
        SpecialAward special "SpecialType"
        String bid_date "BidDate"
        String opening_date "OpenDate"
        String opening_time "OpenTime"
        String award_period_end "EvalEnd"
        String submission_place "SubmLoc"
        String construction_start "CnstStart"
        String construction_end "CnstEnd"
        String contract_number "ContrNo"
        String contract_date "ContrDate"
        String acceptance_kind "AcceptType"
        String acceptance_date "AcceptDate"
        String warranty_duration "WarrDur"
        WarrantyUnit warranty_unit "WarrUnit"
        String warranty_end "WarrEnd"
        String performance_bond "PerformPcnt"
        String warranty_bond "WarrantPcnt"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Bank:::value {
        String name "LblBank"
        String bank_code "BRNo"
        String account_number "AcctNo"
        String bic "BIC"
        String iban "IBAN"
    }
    BillOfQuantities:::entity {
        String id PK "@ID"
        String name "BoQInfo/Name"
        String title "BoQInfo/LblBoQ"
        String date "BoQInfo/Date"
        TextCompleteness outline_completeness "BoQInfo/OutlCompl"
        String unit_price_components "BoQInfo/NoUPComps"
        String time_unit "BoQInfo/LblTime"
        CatalogueAssignment[] catalogue_assignments "BoQInfo/CtlgAssign"
    }
    Breakdown:::value {
        BreakdownKind kind "Type"
        String label "LblBoQBkdn"
        String length "Length"
        YesNo numeric "Num"
        Align alignment "Alignment"
    }
    CashDiscount:::value {
        String date "CashDiscDate"
        String percent "DiscountPcnt"
    }
    Catalogue:::entity {
        String id PK "CtlgID"
        CatalogueKind kind "CtlgType"
        String name "CtlgName"
        AssignmentKind assignment "CtlgAssignType"
    }
    CatalogueAssignment:::value {
        String catalogue_id FK "CtlgID"
        String code "CtlgCode"
        String quantity "Quantity"
        QuantityKind quantity_kind "Quantity/@Type"
    }
    Category:::entity {
        String id PK "@ID"
        String number "@RNoPart"
        YesNo not_applicable "NotApplBoQ"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text label "LblTx"
    }
    Cell:::value {
        String class "@class"
        String style "@style"
        Align align "@align"
        String column_span "@colspan"
        String row_span "@rowspan"
        VerticalAlign vertical_align "@valign"
    }
    ChangeOrder:::entity {
        String number PK "CONo"
        ChangeOrderPhase phase "COPhase"
        ChangeOrderStatus status "COStatus"
        Initiator initiator "COInit"
        String contract_bill "RefBoQCOInfo"
        String date "CODate"
        Text reasons "COReas"
    }
    ChangeOrderMark:::value {
        String number FK "CONo"
        ChangeOrderStatus status "COStatus"
    }
    Communication:::value {
        String question "Question"
        String response "Response"
    }
    ComponentLabel:::value {
        String name "."
        ComponentKind kind "@Type"
    }
    ComponentTotals:::value {
        String[] components "UpComp#"
    }
    ContractParty:::value {
        String data_processing_number "DPNo"
        String award_number "AwardNo"
        String account_number "<OWN>: AcctRecNo | AcctsPayNo"
        String bidder_number "BidderNo"
        CountryKind country_kind "CntryType"
        String country "CntryName"
        Sector sector "SectorType"
        Preference preference "PrefBidType"
        Subcontracting subcontracting "SCType"
        AdditionalText[] additional_texts "AddText"
        Address address "Address"
    }
    CostApproach:::value {
        String cost_type FK "@Key"
        String quantity "CostApproachQty"
        String unit "CostApproachQU"
        String performance "Performance"
        String value "Value"
    }
    CostType:::entity {
        String key PK "@Key"
        String unit "CostTypeUnit"
        String markup "Markup"
    }
    CpvCode:::value {
        String code "CPVNo"
        String text "CPVText"
    }
    Creation:::value {
        String date "Date"
        String time "Time"
        String software "ProgSystem"
        String converter "ProgName"
        String certificate "Certific"
    }
    Currency:::value {
        String code "Cur"
        String label "CurLbl"
    }
    Description:::entity {
        String id PK "@ID"
        String standard_number "StLNo"
        StandardLibrary standard_library "StLNo/@Type"
        String catalogue_number "WICNo"
        YesNo standard_text_a "CompleteText/ComplTSA"
        YesNo standard_text_b "CompleteText/ComplTSB"
        YesNo outline_standard_text_a "+CompleteText: CompleteText/OutlineText/OutlTSA | OutlineText/OutlTSA"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text submission_comment "SubmissionComment"
    }
    Document:::root {
        Version version "GAEBInfo/."
        Phase phase "Award/DP"
        String white_space "@xml:space"
        AdditionalText[] additional_texts "AddText"
        AdditionalText[] award_texts "Award/AddText"
    }
    Image:::value {
        String data "."
        Align align "@align"
        String border "@border"
        String horizontal_space "@hspace"
        String vertical_space "@vspace"
        String width "@width"
        ImageType kind "@Type"
        String name "@Name"
        String encoding "@Encoding"
    }
    IndividualOrder:::value {
        String contact "InfoPerson"
        String attestor "AttestPerson"
        Text location "CnstSiteLoc"
    }
    Insurance:::value {
        String name "InsAsName"
        String since "InsAsDate"
        String number "InsAsNo"
    }
    Item:::entity {
        String id PK "@ID"
        String number "@RNoPart"
        String index "@RNoIndex"
        YesNo quantity_to_be_determined "QtyTBD"
        String quantity "Qty"
        String predicted_quantity "PredQty"
        String billed_quantity "BillQty"
        String unit "QU"
        String total "IT"
        String vat "VAT"
        PriceInfo price_info "PriceInfo"
        String time_quantity "TimeQu"
        YesNo leading_description "SumDescr"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text[] bidder_comments "BidComm"
    }
    ItemFlags:::value {
        Provisional provisional "Provis"
        YesNo provisional_accepted "ProvisAccpt"
        YesNo lump_sum "LumpSumItem"
        YesNo not_applicable "NotAppl"
        YesNo not_offered "NotOffered"
        YesNo hourly "HourIt"
        YesNo key "KeyIt"
        YesNo price_breakdown "UPBkdn"
        YesNo markup "MarkupIt"
    }
    ItemText:::value {
        String style_sheet "Style"
        String style_sheet_type "Style/@type"
        String[] content_attachment "attachment"
        String style "@style"
        Text[] content
    }
    LifeCycleStage:::value {
        String key "@Key"
        String value "@Value"
    }
    LotGroup:::entity {
        String id PK "@ID"
        String number "LotGrNo"
        String[] lots FK "RefLotNo/@IDRef"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Maintenance:::value {
        MaintenanceKind kind "MaintType"
        MaintenanceProcess process "ProcessType"
        String handover_date "ContrTransDate"
        String handover_time "ContrTransTime"
        OrderLaw law "ContrLaw"
        Urgency urgency "Deadline"
    }
    MarkedQuantity:::value {
        String item FK "RefItem/@IDRef"
        String quantity "SubQty"
    }
    MarkupItem:::entity {
        String id PK "@ID"
        String number "@RNoPart"
        String index "@RNoIndex"
        MarkupKind kind "MarkupType"
        String marked_total "ITMarkup"
        String markup "Markup"
        String discount_percent "DiscountPcnt"
        String total "IT"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    MasterAgreement:::value {
        YesNo bidding_up_down "BidUpDown"
        String number "MastAgrNo"
        String start "MastAgrBeg"
        String duration "MastAgrDur"
        String end "MastAgrEnd"
        String date "MastAgrDate"
        String version "MastAgrVers"
        String total_value "TotContrVal"
        String minimum_value "MinContrVal"
        String minimum_markup "MinContrAwd"
        String maximum_value "MaxContrVal"
        String order_share "ContrValCode/Percent"
        String agreement_count "ContrValCode/Number"
        Address awarding_agency "AwardAgencyAdr"
        Text description "Descrip"
        Text label "MastAgrLbl"
        Text requester "CostResponsible"
    }
    NamedAddress:::value {
        String number "<Requester>: RequestIDNo | <CnstSite>: CnstSiteIDNo | NotifSiteIDNo"
        String name "<Requester>: RequestName | <CnstSite>: CnstSiteName | NotifSiteName"
        AdditionalText[] additional_texts "AddText"
        Address address "Address"
    }
    Number:::value {
        String value "@Value"
    }
    PaymentDays:::value {
        String days "@Days"
        DayKind kind "@TypeOfDays"
    }
    PerformanceDescription:::entity {
        String id PK "@ID"
        String number "PerfNo"
        String label "PerfLbl"
        String change_order_number FK "CONo"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Price:::value {
        String unit "UP"
        String above_110 "UP110"
        String[] components "UPComp#"
        String discount_percent "DiscountPcnt"
    }
    PriceRange:::value {
        String from "@wage: UPWgFrom | UPFrom"
        String average "@wage: UPWgAvg | UPAvg"
        String to "@wage: UPWgTo | UPTo"
    }
    Product:::value {
        AdditionalText[] additional_texts "AddText"
        Address manufacturer "Address"
    }
    Project:::entity {
        String name "NamePrj"
        String id PK "PrjID"
        String title "LblPrj"
        YesNo bid_comments_allowed "BidCommPerm"
        YesNo alternative_bids_allowed "AlterBidPerm"
        String unit_price_decimals "UPFracDig"
        AdditionalText[] additional_texts "AddText"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text description "Descrip"
    }
    QuantityDetermination:::value {
        String quantity "Qty"
    }
    QuantityDeterminationInfo:::value {
        String id "@ID"
        QuantityMethod method "MethodDescription"
        String order "OrdDescr"
        String project "ProjDescr"
        String start "ServiceProvisionStartDate"
        String end "ServiceProvisionEndDate"
        Address checker "Profiler"
        Address creator "Creator"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    QuantityDeterminationLine:::value {
        String takeoff "QTakeoff/@Row"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    QuantitySplit:::value {
        String percent "QtyPcnt"
        String quantity "Qty"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Remark:::entity {
        String id PK "@ID"
        String change_order_number FK "CONo"
        AlternativeBidStatus alternative_bid_status "AlterBidStatus"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    Site:::value {
    }
    Span:::value {
        String text "."
        String class "@class"
        String style "@style"
    }
    StlbBau:::value {
        String catalogue "STLBBauCtlg/CtlgName"
        String version "STLBBauCtlg/VersDate"
        String work_category "STLBBauCtlg/WCtg"
        String group "STLBBauCtlg/Group"
        String cost_group "STLBBauCtlg/CostGrp"
    }
    StlbCharacteristic:::value {
        String characteristic "ArtChrIdent"
        String index "ArtChIdx"
        String value "ChVIdent"
        YesNo in_outline "OutlTextPart"
    }
    SubDescription:::entity {
        String number PK "SubDNo"
        YesNo quantity_requested "QtySpec"
        YesNo quantity_to_be_determined "QtyTBD"
        String quantity "Qty"
        String unit "QU"
        YesNo unit_price_requested "UPSpec"
        YesNo price_breakdown "UPBkdn"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
    }
    SustainabilityIndicator:::value {
        String key FK "@Key"
        String value "@Value"
        String unit "@UoM"
        String conversion_factor "@ConversionFactor"
        String source "Source"
        String comment "Comment"
    }
    SustainabilityIndicatorInfo:::entity {
        String key PK "@Key"
        String description "IndicatorInfo/Desc"
    }
    Table:::value {
        String class "@class"
        String style "@style"
        Align align "@align"
        String border "@border"
        String cell_padding "@cellpadding"
        Frame frame "@frame"
        String height "@height"
        String width "@width"
        String organization "@org"
    }
    TableRow:::value {
        String class "@class"
        String style "@style"
        Align align "@align"
        VerticalAlign vertical_align "@valign"
    }
    Text:::value {
        String style "@style"
        String text_width "@textWidth"
    }
    TextBlock:::value {
        String class "@class"
        String style "@style"
        String start "@start"
    }
    TextComplement:::entity {
        String id PK "@ID"
        String mark PK "@MarkLbl"
        ComplementKind kind "@Kind"
        YesNo empty "@Empty"
        String characteristic "@ArtChrIdent"
        CatalogueAssignment[] catalogue_assignments "CtlgAssign"
        Text body "ComplBody"
        Text caption "ComplCaption"
        Text tail "ComplTail"
    }
    TextSource:::value {
        TextReference kind "RefDescr"
        String item FK "RefRNo/@IDRef"
        String performance_description FK "RefPerfNo/@IDRef"
    }
    Totals:::value {
        String total "Total"
        String discount_percent "DiscountPcnt"
        String discount_amount "DiscountAmt"
        String total_after_discount "TotAfterDisc"
        String total_lump_sum "TotalLSUM"
        String vat "VAT"
        String total_net "TotalNet"
        String vat_amount "VATAmount"
        String total_gross "TotalGross"
    }
    Usage:::value {
        HoldOutKind kind "HoldOutType"
        String duration "UseDur"
        TimeUnit duration_unit "UseDurLblTime"
        String[] base_items FK "RefBaseItem/@IDRef"
    }
    VatPart:::value {
        String total_net "TotalNetPart"
        String vat_amount "VATAmount"
        String vat_percent "@VATPcnt"
    }
    WageChange:::value {
        String reference_wage "LblRefWage"
        String price_reduction "RedPriceComp"
    }
    WageChangeGroup:::value {
        String[] parts_billofquantities FK "RefBoQ/@IDRef"
        String[] parts_lot FK "RefLotNo/@IDRef"
        String[] parts_lotgroup FK "RefLotGrNo/@IDRef"
        String[] parts_item FK "RefItem/@IDRef"
        String factor "WgChangeRate"
    }
    Address ||--o{ Bank : banks
    AwardInfo ||--o{ CashDiscount : cash_discounts
    AwardInfo ||--o{ ChangeOrder : change_orders
    AwardInfo ||--o| Currency : currency
    AwardInfo ||--o| Maintenance : maintenance
    AwardInfo ||--o| MasterAgreement : master_agreement
    BillOfQuantities ||--o{ Breakdown : breakdown
    BillOfQuantities ||--o{ Catalogue : catalogues
    BillOfQuantities ||--o{ Category : content
    BillOfQuantities ||--o| ChangeOrderMark : change_order
    BillOfQuantities ||--o{ ComponentLabel : component_labels
    BillOfQuantities ||--o{ CostType : cost_types
    BillOfQuantities ||--o{ CpvCode : cpv_codes
    BillOfQuantities ||--o{ Item : content
    BillOfQuantities ||--o{ LotGroup : lot_groups
    BillOfQuantities ||--o{ MarkupItem : content
    BillOfQuantities ||--o{ PerformanceDescription : content
    BillOfQuantities ||--o| QuantityDeterminationInfo : quantity_determination
    BillOfQuantities ||--o{ Remark : content
    BillOfQuantities ||--o{ SustainabilityIndicatorInfo : sustainability_indicators
    BillOfQuantities ||--o| Totals : totals
    CashDiscount ||--o| PaymentDays : days
    CatalogueAssignment }o..o| Catalogue : catalogue_id
    Category ||--o| Alternative : alternative
    Category ||--o{ Category : content
    Category ||--o| ChangeOrderMark : change_order
    Category ||--o{ CpvCode : cpv_codes
    Category ||--o{ Item : content
    Category ||--o{ MarkupItem : content
    Category ||--o{ PerformanceDescription : content
    Category ||--o{ Remark : content
    Category ||--o| Totals : totals
    Cell ||--o{ Image : content
    Cell ||--o{ Span : content
    Cell ||--o{ Table : content
    Cell ||--o{ TextBlock : content
    Cell ||--o{ TextComplement : content
    ChangeOrderMark }o..o| ChangeOrder : number
    ContractParty ||--o| Insurance : insurance
    CostApproach }o..o| CostType : cost_type
    CostType ||--o| TextBlock : description
    Description ||--o| ItemText : detail
    Description ||--o| ItemText : outline
    Description ||--o| StlbBau : stlb_bau
    Document ||--o| AwardInfo : award
    Document ||--o| BillOfQuantities : bill_of_quantities
    Document ||--o| ContractParty : contractor
    Document ||--o| ContractParty : owner
    Document ||--o| Creation : creation
    Document ||--o| IndividualOrder : individual_order
    Document ||--o{ NamedAddress : requesters
    Document ||--o| Project : project
    Document ||--o{ Site : sites
    Document ||--o| WageChange : wage_change
    Item ||--o| Alternative : alternative
    Item ||--o| ChangeOrderMark : change_order
    Item ||--o{ CostApproach : cost_approaches
    Item ||--o| Description : description
    Item ||--o| ItemFlags : flags
    Item ||--o| Price : price
    Item ||--o| PriceRange : price_range
    Item ||--o| PriceRange : wage_range
    Item ||--o| Product : product
    Item ||--o| QuantityDetermination : quantity_determination
    Item ||--o{ QuantitySplit : quantity_splits
    Item ||--o{ SubDescription : sub_descriptions
    Item ||--o{ SustainabilityIndicator : sustainability
    Item ||--o| TextSource : text_source
    Item ||--o| Usage : usage
    ItemText ||--o{ TextComplement : content
    LotGroup }o..o{ Category : lots
    LotGroup ||--o| Totals : totals
    MarkedQuantity }o..o| Item : item
    MarkupItem ||--o| Alternative : alternative
    MarkupItem ||--o| ChangeOrderMark : change_order
    MarkupItem ||--o| Description : description
    MarkupItem ||--o| ItemFlags : flags
    MarkupItem ||--o{ MarkedQuantity : marked_quantities
    MarkupItem ||--o| TextSource : text_source
    PerformanceDescription }o..o| ChangeOrder : change_order_number
    PerformanceDescription ||--o{ Description : descriptions
    Product ||--|{ Article : articles
    Project ||--o{ Communication : communication
    Project ||--o| Currency : currency
    QuantityDetermination ||--o{ QuantityDeterminationLine : lines
    Remark }o..o| ChangeOrder : change_order_number
    Remark ||--o| Description : description
    Site ||--o| NamedAddress : construction
    Site ||--o| NamedAddress : notification
    StlbBau ||--o{ StlbCharacteristic : characteristics
    SubDescription ||--o| Description : description
    SubDescription ||--o| Price : price
    SustainabilityIndicator ||--o{ LifeCycleStage : stages
    SustainabilityIndicator }o..o| SustainabilityIndicatorInfo : key
    Table ||--o{ TableRow : rows
    TableRow ||--o{ Cell : cells
    Text ||--o{ Image : content
    Text ||--o{ Span : content
    Text ||--o{ Table : content
    Text ||--o{ TextBlock : content
    Text ||--o{ TextComplement : content
    TextBlock ||--o{ Image : content
    TextBlock ||--o{ Span : content
    TextBlock ||--o{ Table : content
    TextBlock ||--o{ TextBlock : content
    TextBlock ||--o{ TextComplement : content
    TextComplement ||--o| Number : value
    TextSource }o..o| Item : item
    TextSource }o..o| MarkupItem : item
    TextSource }o..o| PerformanceDescription : performance_description
    Totals ||--o| ComponentTotals : total_net_components
    Totals ||--o{ VatPart : vat_parts
    Usage }o..o{ Item : base_items
    WageChange ||--|{ WageChangeGroup : groups
    WageChangeGroup }o..o{ BillOfQuantities : parts
    WageChangeGroup }o..o{ Category : parts
    WageChangeGroup }o..o{ Item : parts
    WageChangeGroup }o..o{ LotGroup : parts
```

## Value objects

| Type | Held by | Meaning |
|---|---|---|
| `AdditionalText` | `Article`, `ContractParty`, `Document`, `NamedAddress`, `Product`, `Project` | An additional text. |
| `Address` | `ContractParty`, `MasterAgreement`, `NamedAddress`, `Product`, `QuantityDeterminationInfo` | A postal address with contact data. |
| `Alternative` | `Category`, `Item`, `MarkupItem` | Position of a category or item in a group of a base and its alternatives. |
| `Article` | `Product` | An article of a product. |
| `AwardInfo` | `Document` | Information about the award. |
| `Bank` | `Address` | A bank account. |
| `Breakdown` | `BillOfQuantities` | One level of the reference number. |
| `CashDiscount` | `AwardInfo` | A cash discount (Skonto). |
| `CatalogueAssignment` | `Address`, `AwardInfo`, `BillOfQuantities`, `Category`, `Description`, `Item`, `LotGroup`, `MarkupItem`, `PerformanceDescription`, `Project`, `QuantityDeterminationInfo`, `QuantityDeterminationLine`, `QuantitySplit`, `Remark`, `SubDescription`, `TextComplement` | Assignment to an entry of a catalogue. |
| `Cell` | `TableRow` | Content of a table cell. |
| `ChangeOrderMark` | `BillOfQuantities`, `Category`, `Item`, `MarkupItem` | The change order (Nachtrag) a part of a bill belongs to. |
| `Communication` | `Project` | A question of one party and the answer of the other. |
| `ComponentLabel` | `BillOfQuantities` | Name and kind of a unit price component. |
| `ComponentTotals` | `Totals` | Net totals of the unit price components. |
| `ContractParty` | `Document` | A party of the contract: the client (Auftraggeber), or the bidder or contractor (Bieter, Auftragnehmer). |
| `CostApproach` | `Item` | A cost approach (Kostenansatz) of a catalogue item. |
| `CpvCode` | `BillOfQuantities`, `Category` | A code of the Common Procurement Vocabulary. |
| `Creation` | `Document` | When and with which software a document was created. |
| `Currency` | `AwardInfo`, `Project` | A currency. |
| `Image` | `Cell`, `Text`, `TextBlock` | An embedded image. |
| `IndividualOrder` | `Document` | Information about an individual order of a master agreement (Einzelauftrag). |
| `Insurance` | `ContractParty` | Membership in the employers' liability insurance association. |
| `ItemFlags` | `Item`, `MarkupItem` | What kind of item an item or markup item is. |
| `ItemText` | `Description` | The short or the long text of a description. |
| `LifeCycleStage` | `SustainabilityIndicator` | The value of an indicator in one stage of the life cycle. |
| `Maintenance` | `AwardInfo` | Information about a maintenance award. |
| `MarkedQuantity` | `MarkupItem` | The quantity of an item that a markup applies to. |
| `MasterAgreement` | `AwardInfo` | A master agreement (Rahmenvertrag). |
| `NamedAddress` | `Document`, `Site` | A named place or party with its address: a construction site (Ausführungsort), a place to notify (Benachrichtigungsort) or a party that needs the work (Bedarfsträger). |
| `Number` | `TextComplement` | A number in the attribute `Value`; empty if not completed yet. |
| `PaymentDays` | `CashDiscount` | A period of payment in days. |
| `Price` | `Item`, `SubDescription` | The unit price of an item or a sub-description. |
| `PriceRange` | `Item` | The range of the unit price or of its wage part in a catalogue. |
| `Product` | `Item` | An offered product. |
| `QuantityDetermination` | `Item` | The quantity determination of an item. |
| `QuantityDeterminationInfo` | `BillOfQuantities` | Information about the quantity determination (Mengenermittlung). |
| `QuantityDeterminationLine` | `QuantityDetermination` | A line of a quantity determination. |
| `QuantitySplit` | `Item` | A part of the quantity of an item. |
| `Site` | `Document` | A construction site and the place to notify about it. |
| `Span` | `Cell`, `Text`, `TextBlock` | A piece of text. |
| `StlbBau` | `Description` | Key of a text of the standard text library STLB-Bau. |
| `StlbCharacteristic` | `StlbBau` | A characteristic of an STLB-Bau text and its chosen value. |
| `SustainabilityIndicator` | `Item` | A sustainability indicator of an item. |
| `Table` | `Cell`, `Text`, `TextBlock` | A table. |
| `TableRow` | `Table` | A table row. |
| `Text` | `AdditionalText`, `Article`, `Category`, `ChangeOrder`, `Description`, `IndividualOrder`, `Item`, `ItemText`, `MasterAgreement`, `Project`, `TextComplement` | A multiline or formatted text. |
| `TextBlock` | `Cell`, `CostType`, `Text`, `TextBlock` | A paragraph, division, list or list item. |
| `TextSource` | `Item`, `MarkupItem` | The item or performance description that the text of an item refers to. |
| `Totals` | `BillOfQuantities`, `Category`, `LotGroup` | Totals of a bill, a category or a lot group, as given; nothing is calculated. |
| `Usage` | `Item` | Use of provided plant (Vorhalteleistung). |
| `VatPart` | `Totals` | Net total and VAT amount of one VAT rate. |
| `WageChange` | `Document` | A change of the wages (Lohnänderung) and the prices it applies to. |
| `WageChangeGroup` | `WageChange` | Parts of a bill and the factor of the wage change for them. |

## Choices

One of several elements.

| Type | Meaning | Variants |
|---|---|---|
| `ComplementValue` | The value of a text complement as a number. | `Decimal`, `Integer` |
| `Content` | The content of a bill or category: a list of categories, or of items. | `Categories`, `Items` |
| `Entry` | An entry of the content of a bill or category. | `Category`, `Item`, `MarkupItem`, `Remark`, `PerformanceDescription` |
| `TableCell` | A header or data cell of a table row. | `Header`, `Data` |
| `TextNode` | Part of a text; the rules say which part may contain which. | `Paragraph`, `Division`, `Span`, `List`, `OrderedList`, `ListItem`, `Table`, `LineBreak`, `PageBreak`, `Image`, `Complement` |
| `TextPart` | Part of a short or long text. | `Text`, `Complement`, `Attachment` |
| `WageChangePart` | A part of a bill a wage change applies to. | `BillOfQuantities`, `Lot`, `LotGroup`, `Item` |

## Value lists

One of several texts.

| Type | Meaning | Variants |
|---|---|---|
| `Acceptance` | Which of a base and its alternatives is awarded (Beauftragt). | `AlternativeAccepted`, `BaseRejected` |
| `Align` | Horizontal alignment; not every place knows all of them. | `Left`, `Center`, `Right`, `Justify` |
| `AlternativeBidStatus` | Status of a part of an alternative bid (Nebenangebot). | `Identical`, `Modified`, `New`, `NotApplicable` |
| `AssignmentKind` | How the entries of a catalogue are assigned. | `Unique`, `Multi`, `Percentaged`, `Absolute`, `PercentagedOrAbsolute` |
| `BreakdownKind` | Kind of a level of the reference number. | `Lot`, `Level`, `Item`, `Index` |
| `CatalogueKind` | Kind of a catalogue. | `CostGroupDin276_1981`, `CostGroupDin276_1993`, `CostGroupDin276_2006`, `CostGroupDin276_2008`, `CostGroupDin276_2018`, `Locality`, `WorkCategory`, `CostUnit`, `Bim`, `Miscellaneous` |
| `ChangeOrderPhase` | Exchange phase of a change order. | `Request`, `Bid`, `Agreement` |
| `ChangeOrderStatus` | Status of a change order. | `Filed`, `Offered`, `FormallyAcknowledged`, `Recognised`, `ObjectionToRejection`, `Approved`, `Rejected`, `Withdrawn` |
| `ComplementKind` | Who completes a text complement. | `Bidder`, `Owner` |
| `ComponentKind` | What a unit price component holds. | `Wages`, `Materials`, `Plant`, `Miscellaneous`, `Unknown` |
| `CountryKind` | Kind of a country. | `EuropeanEconomicArea`, `OtherState` |
| `DayKind` | Which days count. | `WorkingDays`, `WeekDays`, `CalendarDays` |
| `Frame` | Sides of a table frame. | `Box`, `HorizontalSides`, `Void`, `VerticalSides` |
| `HoldOutKind` | Kind of the provision of plant. | `Base`, `Extension`, `Rent`, `Dismantling` |
| `ImageType` | Media type of an image. | `Jpeg`, `Gif`, `Png` |
| `Initiator` | Who initiated something. | `Owner`, `Contractor` |
| `MaintenanceKind` | Kind of a maintenance. | `Maintenance`, `Repair`, `Modernisation`, `Warranty`, `Cancellation` |
| `MaintenanceProcess` | How a maintenance order is processed. | `StandardContract`, `InsuranceClaim`, `FlatInspection`, `InvoiceToTenant`, `ThirdPartyBill` |
| `MarkupKind` | Which items a markup applies to. | `AllInCategory`, `Marked`, `Listed` |
| `OrderLaw` | Who orders maintenance for whom. | `OwnerForOwner`, `OwnerForThirdParty`, `ThirdPartyForThirdParty` |
| `Phase` | Exchange phase of a bill of quantities. | `Catalogue`, `TenderSpecification`, `CostEstimate`, `RequestForBids`, `Bid`, `AlternativeBid`, `ContractAward`, `OrderConfirmation` |
| `Preference` | Why a bidder is preferred. | `WorkshopForDisabled`, `WorkshopForBlind`, `DisplacedPerson`, `Refugee`, `Persecutee`, `OtherReason` |
| `PriceInfo` | How the price of a maintenance item is meant. | `Approximately`, `LumpSum`, `Scope`, `UpTo` |
| `Procedure` | Kind of the award procedure (Vergabeart). | `OpenProcedure`, `ClosedProcedure`, `NegotiatedProcedure`, `NegotiatedProcedureOpen`, `CompetitiveDialogue`, `InnovationPartnership`, `OpenCall`, `SelectiveCall`, `SelectiveCallAfterCompetition`, `NegotiatedContract`, `InternationalNato` |
| `Provisional` | Kind of a provisional item. | `WithTotal`, `WithoutTotal` |
| `QuantityKind` | Kind of a catalogue quantity. | `Absolute`, `Percent` |
| `QuantityMethod` | Method of the quantity determination. | `Reb23003_1979`, `Reb23003_2009` |
| `Sector` | Sector of a bidder. | `Industry`, `Crafts`, `Dealer`, `Utility`, `OtherSector` |
| `SpecialAward` | Special kind of an award. | `Maintenance`, `MasterAgreement`, `MaintenanceMasterAgreement` |
| `StandardLibrary` | Library of a standard text. | `StLB`, `StLK`, `StlbBauZ` |
| `Subcontracting` | Whether work is done by the bidder or by subcontractors. | `InHouse`, `LackOfCapacity`, `DespiteCapacity` |
| `TextCompleteness` | Which texts a bill of quantities contains. | `All`, `Outline`, `Detail` |
| `TextReference` | How an item uses another item's text. | `Reference`, `Repetition` |
| `TimeUnit` | A time unit. | `Minute`, `Hour`, `Day`, `Week`, `Month` |
| `Urgency` | Urgency of a maintenance order. | `Immediately`, `Rush`, `AsArranged` |
| `VerticalAlign` | Vertical alignment of a row or cell. | `Bottom`, `Middle`, `Top` |
| `WarrantyUnit` | Unit of the duration of a warranty. | `Months`, `Years` |
| `YesNo` | Yes or no; some flags know only yes, or are absent. | `Yes`, `No` |
