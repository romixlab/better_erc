---
id: VIEW-59
title: KiCad's colour theme on the sheet
status: wip
summary: A sheet is drawn in the colours of the theme chosen in KiCad's schematic editor.
code:
  - erc_model/src/theme.rs
  - erc_kicad/src/theme.rs
  - erc_kicad/src/settings.rs
related:
  - VIEW-13
  - VIEW-58
---
Missing: the app draws in its own colours only.

- Every schematic colour of a theme file is read. A key the file leaves out has the colour of KiCad's default theme.
- The chosen theme is `appearance.color_theme` in the `eeschema.json` of the newest KiCad configuration: a file in `colors`, or one of the
  two themes KiCad has built in. One that cannot be read gives a reason, and KiCad's default theme stands in for it.
