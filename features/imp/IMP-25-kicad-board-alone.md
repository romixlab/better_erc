---
id: IMP-25
title: KiCad board without its schematic
status: planned
summary: "A lone .kicad_pcb gives parts, pins and nets, so the checks that need them run."
related:
  - NET-17
  - IMP-5
---

Missing: all of it. A board file alone has a layout and no parts today. `erc_import/src/board_parts.rs` makes parts, pins and nets from the layout of a placement file and can do it from a KiCad layout, which also names the pads' nets, pin names and pin types.
