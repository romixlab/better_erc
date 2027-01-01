---
id: IMP-26
title: Schematic with a board file of another tool
status: planned
summary: "`berc check DESIGN --board FILE` joins a schematic or netlist with a board from an exchange or placement file."
related:
  - NET-17
  - IMP-5
---

Missing: all of it. An Altium or OrCAD design has its netlist in one file and its board in another (IPC-2581, ODB++, placement file). `Board::finish` already links footprints to parts by designator.
