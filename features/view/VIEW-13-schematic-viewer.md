---
id: VIEW-13
title: Schematic viewer
status: wip
summary: The Sheets page of the app draws each sheet of a schematic from its geometry, with the tree of sheets in its panel.
code:
  - better_erc_app/src/views/sheets/mod.rs
  - better_erc/src/workspace/query/sheets.rs
  - better_erc/src/workspace/query/sheet_items.rs
  - better_erc/src/workspace/drawn.rs
  - better_erc/src/workspace/query/drawn.rs
  - erc_model/src/markup.rs
related:
  - VIEW-14
  - VIEW-53
  - VIEW-54
  - VIEW-55
  - VIEW-58
  - VIEW-59
  - VIEW-60
---
Missing: a click on a title block that the template draws from single lines, not as a rectangle; the flipped way of a USB-C link, as
only the way that is drawn is followed; a new power state without drawing the sheet again; a test of a net's pin common to all units of a
part on two sheets; the graphic style of a pin (inverted, clock), which the importer does not read; the cross over a sheet symbol that is
not fitted; KiCad's rule that a part in a rule area marked DNP is not fitted.

- The view shows an instance of a sheet. A file placed twice is two rows in the tree, each with its own references and nets.
- The shown sheet is the page's filter, so the panel and the view share it and it is kept with the project's tab.
- Each sheet keeps its own zoom and position while the app runs.
- A click selects the smallest item the pointer is on: a part, a pin, a net or a sheet. Where it is on none, it takes the nearest within 4
  points. The name and the number of a pin select the pin, the texts of a part select the part. With Ctrl or Shift a click adds to the
  selection.
- Everything drawn can be selected: also a bus, a junction, a no-connect flag, a text, a table cell, a graphic and the title block. A click on
  a wire or a label selects the net and keeps which segment or label it was; one on a field selects the part and keeps the field. The
  inspector says what it is, its text, its net and its sheet.
- Another click at the same place selects the next item that lies there, and the tooltip says which. The mark of a finding comes first.
- A drag with Shift draws a frame. To the right it selects the items that are whole in it, to the left also those it touches. With Ctrl
  it adds to the selection. A drag without Shift moves the sheet. Escape clears the selection.
- A selected item has a thick outline and a tint; a selected pin has them around its name and number too. While the inspector is closed, the
  bottom bar names the selection, and a click there opens the inspector.
  A double click on a sheet symbol opens the sheet. One on a linked connector pin opens the other board with the paired pin selected.
- A selection made on another page opens the first sheet that shows it, unless the shown one does, and moves to it once.
- What the pointer is on, in any view, is outlined, and a tooltip names it.
- A selected net is lit on every sheet. The tree marks the sheets that show something of the selection.
- A finding is marked on the items it is about. Its text shows under the pointer, and a click selects the items. One that is only about the
  board has no place on a sheet: the Findings page has it.
- What lies over the sheet (the selection, the hover, the findings) has a layer each, so the sheet is not drawn again for them.
- A symbol is drawn from its library graphics, each with its own width, style, colour and fill, as KiCad draws them. Symbols that look alike
  share what is drawn.
- `~{RESET}` has a bar over it, `_{sub}` and `^{super}` are smaller and off the line: in pins, labels, fields, sheet pins and free texts.
- A part that is not fitted is pale and has a cross over it, of the size KiCad gives it. Rule areas show as closed outlines.
- Text is in the app's font, fitted to the box measured for KiCad's font. Text too small to read is not drawn.
- A sheet without geometry (a netlist, a PDF) stays in the tree, and the view says why there is no drawing.
- Frame times, and what the geometry does not say yet: [schematic view notes](../../docs/schematic-view-notes.md).
