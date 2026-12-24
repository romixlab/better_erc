---
id: RPT-18
title: Revision report
status: done
summary: "`berc diff --format md`: what changed between two revisions of a design as one Markdown page."
code:
  - better_erc/src/diff/revision_report.rs
  - better_erc/src/diff/revision_report/render.rs
  - berc/src/cli/diff.rs
related: [RPT-16, RPT-17, RPT-30]
---

The counts come first, then the findings, the changes of the nets by kind, the parts and the BOM lines, for each linked
board. The text and JSON formats have the same content.

A change is said once. The pins of a new or gone part are listed with the part, not as changes of its nets; a net that
changed only by them is counted in a note.

Text of the design is escaped: a value cannot add Markdown to the page.
