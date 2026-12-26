---
id: BOM-10
title: Value that does not parse or is not a standard one
status: done
summary: R, C or L value unreadable, oddly written or in no E series.
code:
  - erc_checks/src/bom/bom_10.rs
  - erc_checks/src/bom/written_value.rs
---

High-ohm resistors (`min_high_ohm`, 50 MΩ) may have round values.
