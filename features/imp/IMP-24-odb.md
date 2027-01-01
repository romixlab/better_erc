---
id: IMP-24
title: ODB++
status: stub
summary: "Boards of any tool from ODB++ jobs: layers, stackup, copper, drills, nets and parts."
code:
  - erc_import/src/odb/mod.rs
  - erc_import/src/archive.rs
related:
  - NET-17
  - IMP-5
---

Missing: the reader. A job in a zip, tar or gzipped tar archive is recognised by its `matrix/matrix`, unpacked in memory and refused with this feature's id.

Missing: members compressed with `compress` (`features.Z`), which older tools write. They need an LZW decoder of their own.
