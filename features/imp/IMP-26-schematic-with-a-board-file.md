---
id: IMP-26
title: Schematic with a board file of another tool
status: done
summary: "`berc check DESIGN --board FILE` joins a schematic or netlist with a board from an exchange or placement file."
code:
  - erc_checks/src/board_file.rs
  - berc/src/cli/mod.rs
related:
  - NET-17
  - IMP-5
---

Footprints go to parts by designator, pads to nets by name. A board that shares no designator with the design is refused, and nets that only the board has are a note.
