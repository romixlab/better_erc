---
id: LAY-27
title: Fast signal changes its reference plane without a return via
status: done
summary: Fast signal changes its reference plane without a return via.
code:
  - erc_checks/src/lay/lay_27.rs
  - erc_analysis/src/board/returns.rs
related:
  - NET-38
  - NET-37
---

The lines of a bus or a pair that change between the same two planes are one finding (`FastNets::bundle_of`). A change between planes of different nets is a candidate: no document at hand gives the distance of a capacitor.
