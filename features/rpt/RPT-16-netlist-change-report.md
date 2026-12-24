---
id: RPT-16
title: Netlist change report
status: done
summary: "The changed nets between two git revisions or two designs: `berc diff --nets`."
code:
  - better_erc/src/diff.rs
  - better_erc/src/diff/net_changes.rs
  - better_erc/src/diff/revision_report.rs
  - berc/src/cli/diff.rs
related: [RPT-18, VIEW-50]
---

`berc diff DESIGN REVISION --nets` compares the design on disk with a git revision, `berc diff DESIGN OLD NEW --nets` two
revisions, with the linked boards. Git is only read.

A change is one line: a net with another name; pins that went from one net to another, also when one of the two is new or
gone with them; a new net; a net that is gone; a net with other pins or another class.

`berc diff --nets A B` in text or JSON compares two designs from different programs too, such as a schematic and a Smart
PDF: the nets match by their pins, and each is listed whole. Linked boards are left out there.
