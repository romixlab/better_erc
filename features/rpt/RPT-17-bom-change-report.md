---
id: RPT-17
title: BOM change report
status: done
summary: "The BOM lines and parts that changed between two git revisions or two designs: `berc diff --bom`, `--parts`."
code:
  - better_erc/src/diff/revision.rs
  - better_erc/src/diff/revision_report.rs
  - berc/src/cli/diff.rs
related: [RPT-18, VIEW-50]
---

A BOM line is new, gone, or has another number of fitted parts. Its designators are listed when the parts are not compared
as well.

`--parts` lists the parts that are new and gone, each with its pins on nets, and the fields that changed.
