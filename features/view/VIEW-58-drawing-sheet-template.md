---
id: VIEW-58
title: Drawing sheet template
status: testing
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
- A path of the project file can have KiCad's path variables: those of *Configure Paths*, those of the environment that start with
  `KICAD`, and `${KICAD_USER_TEMPLATE_DIR}`, the user's template folder. Another variable of the environment is not read, and the page says so.
- `${CURRENT_DATE}` is the day the sheet is drawn.
- A text with a largest width is drawn narrower and stays as high, as in KiCad.
- The template is the one the project file names: a path (relative, from `${KIPRJMOD}` or absolute), or a file embedded in the root
  schematic. Without a name it is KiCad's default sheet.
- A template that cannot be read gives a reason, and KiCad's default sheet stands in for it.
- A file is not trusted: the sizes of the file, of its pictures and texts, and the counts of items and repeats have limits.
- A picture has the size its file states, or 300 pixels per inch, times its scale. One that cannot be decoded is left out, and the page says
  so.
- The layout for a page has the repeats written out, the variables filled in, and the items of this page only.
