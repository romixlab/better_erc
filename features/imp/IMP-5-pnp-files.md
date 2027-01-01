---
id: IMP-5
title: PnP files
status: done
summary: Placement files from KiCad (CSV and .pos), Altium and Allegro as a layout of footprints and their parts.
code:
  - erc_import/src/pnp.rs
  - erc_import/src/board_parts.rs
---

The file states positions only. The checks that need no more run on it, the others say what would give the data they lack. Distances count from the bodies, whose size comes from part data or the package name (`erc_analysis/src/board/body.rs`). `docs/importers.md` lists which checks run.
