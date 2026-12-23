//! Python bindings for `bimrails-gaeb`.

/// Native extension module `bimrails_gaeb._core`.
#[pyo3::pymodule]
mod _core {
    #[pymodule_export]
    use bimrails_gaeb::{
        AdditionalText, Address, Alternative, Article, AwardInfo, Bank, BillOfQuantities,
        Breakdown, CashDiscount, Catalogue, CatalogueAssignment, Category, ChangeOrder,
        ChangeOrderMark, Communication, ComplementValue, ComponentLabel, ComponentTotals, Content,
        ContractParty, CostApproach, CostType, CpvCode, Creation, Currency, Description, Document,
        Entry, Image, IndividualOrder, Insurance, Item, ItemFlags, LifeCycleStage, LotGroup,
        Maintenance, MarkedQuantity, MarkupItem, MasterAgreement, NamedAddress, PaymentDays,
        PerformanceDescription, Price, PriceRange, Product, Project, QuantityDetermination,
        QuantityDeterminationInfo, QuantityDeterminationLine, QuantitySplit, Remark, Site, Span,
        StlbBau, StlbCharacteristic, SubDescription, SustainabilityIndicator,
        SustainabilityIndicatorInfo, Table, Text, TextComplement, TextNode, TextSource, Totals,
        Usage, VatPart, Version, WageChange, WageChangeGroup, WageChangePart, read_str, version,
        write_string,
    };
}
