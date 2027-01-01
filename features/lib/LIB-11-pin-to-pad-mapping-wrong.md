---
id: LIB-11
title: Symbol pins mapped to wrong pads on a polarized part
status: wip
summary: Symbol pins mapped to wrong pads on a polarized part, and a transistor symbol of the other polarity.
code:
  - erc_checks/src/lib/lib_11.rs
  - erc_checks/src/lib/lib_11_pads.rs
  - erc_checks/src/lib/lib_11_polarity.rs
  - erc_checks/src/lib/terminals.rs
---

Missing: transistors, Zeners and diodes with three or more leads without pad names in the part data, LEDs and polarized
capacitors on footprints outside KiCad's libraries.
