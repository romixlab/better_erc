---
id: NET-32
title: Circuits as data
status: done
summary: Circuits as typed objects with a text form and a file that keeps every edit (`berc circuit`).
code:
  - circuit_model/src/kinds.rs
  - circuit_tape/src/file.rs
  - circuit_kicad/src/lib.rs
  - berc/src/cli/circuit.rs
related:
  - IMP-22
  - NET-15
  - VIEW-15
---

One representation for schematics and for the inside of parts: pins, nodes, devices with named terminals, values with
limits and units, expressions as trees, conditions, repeats. Positions are optional. `circuit_model` holds the types,
the text form and the comparison by meaning; `circuit_tape` the file on `ww_tape`; `circuit_kicad` reads a KiCad
schematic with its hierarchical labels as the pins. Format: [docs/circuit-format.md](../../docs/circuit-format.md).

Missing: checks and part data do not use circuits yet; drawn wires are not imported from KiCad; no merge of two files;
no engine for scripted parts.
