---
id: IMP-24
title: ODB++
status: wip
summary: "Boards of any tool from ODB++ jobs: layers, stackup, copper, drills, nets and parts."
code:
  - erc_import/src/odb/mod.rs
  - erc_import/src/odb/board.rs
  - erc_import/src/odb/matrix.rs
  - erc_import/src/odb/features.rs
  - erc_import/src/odb/symbols.rs
  - erc_import/src/odb/pads.rs
  - erc_import/src/archive.rs
  - erc_import/tests/odb.rs
related:
  - NET-17
  - IMP-5
---

Versions 7 and 8 are read, from a directory, a zip, tar or gzipped tar archive, with members packed by `compress` too. Layers get their roles from the type and the order in the matrix. A step that repeats another one is a panel; the board is read once and a note tells the count.

The reader states only what a job gives. Zones as drawn, courtyards, the fabrication drawing, the silkscreen of each part and library data are never stated, because the format does not have them or does not say which part a shape belongs to.

Missing: negative copper layers and features that take copper away. Their copper is not worked out, so such a board does not state its fills.

Missing: the shapes of thermals, butterflies, half ovals and some rings among the standard symbols. A pad or track drawn with one leaves the pads or the copper unstated.

Missing: backdrills and second drill diameters, which the board model has no place for.

Missing: a test against a job that another tool than KiCad wrote. The unit tests use made-up jobs of both versions.
