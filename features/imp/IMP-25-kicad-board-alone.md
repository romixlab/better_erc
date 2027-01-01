---
id: IMP-25
title: KiCad board without its schematic
status: done
summary: "A lone .kicad_pcb gives parts, pins and nets, so the checks that need them run."
code:
  - erc_import/src/kicad_board.rs
  - erc_import/src/board_parts.rs
related:
  - NET-17
  - IMP-5
---

A `.kicad_pcb` or `.kicad_pro` without the schematic of its name. Pins take their names and types from the pads, net classes come from the project file. The checks that compare a board with its schematic do not run.
