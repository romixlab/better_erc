---
id: VIEW-59
title: KiCad's colour theme on the sheet
status: wip
summary: A sheet is drawn in the colours of the theme chosen in KiCad's schematic editor.
code:
  - erc_model/src/theme.rs
  - erc_kicad/src/theme.rs
  - erc_kicad/src/settings.rs
  - better_erc/src/theme_watch.rs
  - better_erc_app/src/session/theme.rs
  - better_erc_app/src/views/sheets/inks.rs
  - better_erc_app/src/views/sheets/colours.rs
related:
  - VIEW-13
  - VIEW-58
---
Missing: the cross over a part that is not fitted; rule areas.

- The sheets follow KiCad: another theme chosen there, or a change of the theme's file, shows without a restart.
- A junction on a bus has the theme's colour for one.
- In a theme that overrides the colours of items, the ground a file gives a shape stays, as in what `kicad-cli` 10 draws.
- Every schematic colour of a theme file is read. A key the file leaves out has the colour of KiCad's default theme.
- The chosen theme is `appearance.color_theme` in the `eeschema.json` of the newest KiCad configuration: a file in `colors`, or one of the
  two themes KiCad has built in. One that cannot be read gives a reason, and KiCad's default theme stands in for it.
- The setting `Sheet colours` picks KiCad's theme (the default) or the app's own light or dark colours.
- With a KiCad theme, the colour a file gives an item shows as it is, unless the theme overrides the colours of items.
- The app's own marks (selection, hover, findings, changes) are moved towards black or white until they read on the paper of the theme.
