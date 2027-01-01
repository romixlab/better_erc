---
id: IMP-24
title: ODB++
status: wip
summary: "Boards of any tool from ODB++ jobs: layers, stackup, copper, drills, nets and parts."
code:
  - erc_import/src/odb/mod.rs
  - erc_import/src/odb/board.rs
  - erc_import/src/odb/board/texts.rs
  - erc_import/src/odb/matrix.rs
  - erc_import/src/odb/features.rs
  - erc_import/src/odb/symbols.rs
  - erc_import/src/odb/gapped.rs
  - erc_import/src/odb/paint.rs
  - erc_import/src/odb/pads.rs
  - erc_import/src/archive.rs
  - erc_import/tests/odb.rs
related:
  - NET-17
  - IMP-5
---

Versions 7 and 8 are read, from a directory, a zip, tar or gzipped tar archive, with members packed by `compress` too. Layers get their roles from the type and the order in the matrix. A step that repeats another one is a panel; the board is read once and a note tells the count.

The reader states only what a job gives. Zones as drawn, courtyards, the fabrication drawing, the silkscreen of each part and library data are never stated, because the format does not have them or does not say which part a shape belongs to.

A negative copper layer is the board inside its outline less the features, and its net is that of the pins and vias joined to it. Features that take copper away are taken from the areas drawn before them.

Texts are read from lines that name the text they are a part of.

Missing: the silkscreen as stated data. A job does not say which part a shape belongs to, and checks of the marks of a part would find none and say nothing.

Missing: pads and tracks that a later feature cuts. The board model has them only as a whole, so such a board does not state its copper.

Missing: negative solder masks and stencils, and openings that a later feature takes away. Such a board does not state its mask or paste.

Missing: the standard symbols whose shape the specification leaves open. These are thermals with gaps at 45 degrees in an area that is not square, thermals with open corners, rings and thermals with rounded corners, plates with rounded corners, `dshape`, `radhplate`, `cross`, `dogbone` and `moire`. A pad or track drawn with one leaves the pads or the copper unstated.

Missing: backdrills and second drill diameters, which the board model has no place for.

Missing: a test against a job that another tool than KiCad wrote. The unit tests use made-up jobs of both versions.
