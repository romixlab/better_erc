---
id: TOOL-14
title: Fields sync
status: done
summary: "`berc fields sync`: resistor and capacitor display fields from the parts snapshot."
code:
  - erc_checks/src/fields_sync.rs
  - better_erc/src/kicad_write.rs
---

`--write` changes no file while KiCad has one of the sheets, or the root schematic of their design, open.
