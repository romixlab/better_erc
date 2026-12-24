---
id: VIEW-55
title: Provisions for editing sheets
status: wip
summary: Tools, operations with their inverse, undo and snapping for sheets, as an API without egui; the app moves fields in a .kicad_sch when a setting allows it.
code:
  - better_erc/src/edit/mod.rs
  - better_erc/src/edit/kicad.rs
  - better_erc_app/src/views/sheets/toolbar.rs
  - better_erc_app/src/views/sheets/editing.rs
related:
  - VIEW-13
---
Missing: writing anything but moved fields to a .kicad_sch, selection by a frame, wires that stretch with a moved symbol, snapping to buses and
bus entries, a junction dot where a new wire ends at two or more wire ends, turning a label, junctions in the preview, and wires
and labels that stay for another try after a refused write. That one comes before the Wire and Label tools turn on.

- A tool is a state machine: pointer and key events in the sheet's nanometres go in, effects come out. The tools are Select,
  Move, Wire and Label. Those that change the sheet are off, with the reason, while the setting or the file does not allow it.
- A tool that takes text gets each typed character with its case, and no letter is a shortcut meanwhile.
- What the pointer hits on a field names the field and its symbol, so that a drag can move that field alone.
- An operation is data that names items by UUID. A document applies it and gives the inverse, which undo applies.
- A refused operation changes nothing and says why. The document of a KiCad sheet takes moved fields, alone or several at once, and
  refuses every other operation.
- A write replaces the file in one step, and changes only the bytes of the place. A sheet is not written while KiCad has it or its
  root schematic open, or when the file is write-protected. Undo gives back the
  first text while nobody else changed the symbol.
- Each sheet file has one undo list for the whole app, which stays when a page closes. A change by another program clears it. One change is
  written at a time, and none starts before the page shows the file as it was written.
