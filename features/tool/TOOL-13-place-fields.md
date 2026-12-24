---
id: TOOL-13
title: Place fields
status: done
summary: "`berc place-fields`: symbol fields moved to clear overlaps, the fix of `DRAW-9` and `DRAW-34` ([docs/place-fields.md](docs/place-fields.md))."
code:
  - erc_checks/src/draw/place.rs
  - better_erc/src/place.rs
  - better_erc/src/kicad_write.rs
related: [DRAW-9, DRAW-34]
---

`--write` changes no file while KiCad has one of the sheets, or the root schematic of their design, open.
