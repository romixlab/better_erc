---
id: VIEW-58
title: Drawing sheet template
status: wip
summary: A sheet has the frame, title block and pictures of its project's drawing sheet template.
code:
  - erc_model/src/drawing_sheet.rs
  - erc_kicad/src/wks/mod.rs
  - better_erc/src/workspace/query/sheets.rs
  - better_erc_app/src/views/sheets/picture/paper.rs
related:
  - VIEW-13
  - VIEW-59
---
Missing: `${CURRENT_DATE}` is not filled in; a text with a largest width gets smaller as a whole, not only narrower; a path through
KiCad's folder of user templates or a path variable other than `${KIPRJMOD}`.

- The template is the one the project file names: a path (relative, from `${KIPRJMOD}` or absolute), or a file embedded in the root
  schematic. Without a name it is KiCad's default sheet.
- A template that cannot be read gives a reason, and KiCad's default sheet stands in for it.
- A file is not trusted: the sizes of the file, of its pictures and texts, and the counts of items and repeats have limits.
- A picture has the size its file states, or 300 pixels per inch, times its scale. One that cannot be decoded is left out, and the page says
  so.
- The layout for a page has the repeats written out, the variables filled in, and the items of this page only.
