---
id: VIEW-55
title: Provisions for editing sheets
status: wip
summary: Tools, operations with their inverse, undo and snapping for sheets, as an API without egui; the app does not change sheets yet.
code:
  - better_erc/src/edit/mod.rs
  - better_erc_app/src/views/sheets/toolbar.rs
  - better_erc_app/src/views/sheets/editing.rs
related:
  - VIEW-13
---
Missing: the tools to move, wire and label, the places of a sheet to snap to, the preview, and the writing of operations to a .kicad_sch.

- A tool is a state machine: pointer and key events in the sheet's nanometres go in, effects come out. The select tool is the only one with
  behaviour.
- A tool that takes text gets each typed character with its case, and no letter is a shortcut meanwhile.
- What the pointer hits on a field names the field and its symbol, so that a drag can move that field alone.
- An operation is data that names items by UUID. A document applies it and gives the inverse, which undo applies.
- A refused operation changes nothing and says why. The document of a KiCad sheet refuses every operation so far.
