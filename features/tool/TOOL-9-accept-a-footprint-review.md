---
id: TOOL-9
title: Accept a footprint review
status: done
summary: "`berc fp accept`: record a review in the part source and refresh the parts snapshot."
code:
  - better_erc/src/fp/accept.rs
  - better_erc/src/kicad_write.rs
---

`--footprint` records and writes nothing while KiCad has a file to change, or the root schematic, open.
