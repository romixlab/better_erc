---
id: TEST-8
title: Comparison of edges and findings
status: done
summary: "A test fails when an edge of a test schematic is lost without a reason in the list of lost ones."
code:
  - test_schematics/cases/src/compare.rs
  - test_schematics/cases/tests/edges.rs
related:
  - NET-33
---

`BLESS=1` adds new edges; a lost one needs a line with its reason in `edges/lost.txt`. With `BERC_HW_BEFORE` it compares a folder of private designs with an earlier dump, edges and findings, and says that it skipped them without one.
