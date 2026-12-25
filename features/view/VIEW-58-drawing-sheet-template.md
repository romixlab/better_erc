---
id: VIEW-58
title: Drawing sheet template
status: wip
summary: A sheet has the frame, title block and pictures of its project's drawing sheet template.
code:
  - erc_model/src/drawing_sheet.rs
  - erc_kicad/src/wks/mod.rs
  - better_erc/src/workspace/query/sheets.rs
related:
  - VIEW-13
  - VIEW-59
---
Missing: the picture draws a frame of its own; `${CURRENT_DATE}` is not filled in.

- The template is the one the project file names: a path (relative, from `${KIPRJMOD}` or absolute), or a file embedded in the root
  schematic. Without a name it is KiCad's default sheet.
- A template that cannot be read gives a reason, and KiCad's default sheet stands in for it.
- A file is not trusted: the sizes of the file, of its pictures and texts, and the counts of items and repeats have limits.
- The layout for a page has the repeats written out, the variables filled in, and the items of this page only.
