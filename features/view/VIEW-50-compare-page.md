---
id: VIEW-50
title: Compare page
status: done
summary: "Two revisions of a design and its linked boards compared: the changed nets, parts, BOM lines and findings, grouped."
code:
  - better_erc_app/src/views/compare
  - better_erc/src/diff/revision.rs
  - better_erc/src/diff/net_changes.rs
  - better_erc/src/diff/revision_findings.rs
related: [VIEW-44, RPT-30]
---

The open design is compared with another one, a file or a folder, or with a git revision of itself. The choice is kept
with the project's tab.

A copy of the view follows the project in front or shows one of its own. A text typed in the revision field counts only
while the page is in front.

The page lists one row for each net, part, BOM line and finding that is not the same in both: its name, how it changed,
what only the older revision has and what only the open design has. The rows stand under *Nets*, *Parts*, *BOM lines* and
*Findings*, which fold; the panel has the same groups with their counts. A click on a net, part or finding selects its
items in every view; what the open design does not have says so on hover.

A change of the nets is one row. The nets with another name come first, then the pins that moved, the nets that are new
and those that are gone, and last the nets that only gained or lost pins or have another class. Pins that went from one
net to another are one row, also when one of the two nets is new or gone with them; a pin whose name is there twice, as
before annotation, is not followed. The pins of a part that is new or gone stand in the rows of its nets, since the row
of the part does not say what it is connected to.

The findings are those the checks have now and did not have in the older revision, then those that are gone, each by
severity. The older revision is checked for them with its own project file, which takes longer than the rest: the nets,
parts and BOM lines show at once, the head of the findings says that the check runs. When it fails its reason shows, and
the rest stays. A finding of both revisions that only gained or lost its waiver says so.

The linked boards are compared too, each under its name. Instances of one linked board that changed alike are shown
once, under the names of all of them. A linked board that only one revision has, or that cannot be compared, is named
above the table with the reason.

A revision that cannot be read shows its reason, and the counts of the panel are not known then. *Read again* notices a
branch that moved or an older file that changed: the app watches only the open design.
