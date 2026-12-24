---
id: VIEW-13
title: Schematic viewer
status: wip
summary: The Sheets page of the app draws each sheet of a schematic from its geometry, with the tree of sheets in its panel.
code:
  - better_erc_app/src/views/sheets/mod.rs
  - better_erc/src/workspace/query/sheets.rs
  - better_erc/src/workspace/query/sheet_items.rs
related:
  - VIEW-14
  - VIEW-53
  - VIEW-54
  - VIEW-55
---
Missing: what is under the pointer lit and named, the selected item brought into view on its sheet, findings on their items, the selected net on
every sheet and its sheets marked in the tree, links followed to the linked board.

- The view shows an instance of a sheet. A file placed twice is two rows in the tree, each with its own references and nets.
- The shown sheet is the page's filter, so the panel and the view share it and it is kept with the project's tab.
- Each sheet keeps its own zoom and position while the app runs.
- A click selects the smallest item under the pointer: a part, a pin, a net or a sheet. With Ctrl or Shift it adds to the selection.
  A double click on a sheet symbol opens the sheet.
- A selection made on another page opens the first sheet that shows it, unless the shown one does.
- What lies over the sheet (the selection, the hover, the findings) has a layer each, so the sheet is not drawn again for them.
- Text is in the app's font, fitted to the box measured for KiCad's font. Text too small to read is not drawn.
- A sheet without geometry (a netlist, a PDF) stays in the tree, and the view says why there is no drawing.
- Frame times, and what the geometry does not say yet: [schematic view notes](../../docs/schematic-view-notes.md).
