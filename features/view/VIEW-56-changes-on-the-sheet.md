---
id: VIEW-56
title: Changes since an older revision on the sheet
status: wip
summary: The Sheets page marks what is new, changed or gone since the revision chosen on the Compare page, and the tree counts it per sheet.
code:
  - better_erc_app/src/views/sheets/changes/mod.rs
  - better_erc_app/src/views/sheets/changes/model.rs
  - better_erc_app/src/views/sheets/layers/changes.rs
related:
  - VIEW-13
  - VIEW-50
---
Missing: marks for no-connect flags, buses, junctions, free texts and graphics, the pins of sheet symbols and net classes, and a list of the
marks to step through.

- The switch Changes in the row of tools shows the marks. It is on by default, and off with the reason while no revision is chosen, while the
  older one cannot be read, and on a linked board that was not compared.
- New has a solid frame and a plus, changed a dashed one and a zigzag, gone a dotted one and a minus. Wires and pins have such a line
  along them. So the kinds differ without their colours.
- What is gone is drawn faint from the older drawing at its old place.
- The hover says what changed: `Value: 10k to 12k`, `Pin 2: /SDA to /SCL`. It works on gone things too.
- The tree says how many changes a sheet has, and its hover names each. The switch does not change the tree.
- A move alone is not marked and not counted. A reviewer asks whether the circuit is another one, and a sheet that was only tidied would
  hide the one real change among its marks. This holds for a part or a label that moved, also to another sheet, for a wire laid another way,
  and for a net drawn in other pieces. A changed part that moved too is marked at its new place.
- Parts pair by designator, then by the UUID of their symbols: one with only another designator is changed, not new.
- A wire or a label counts when its net connects other pins or has another name, and it joins other things than before. Only the pieces
  without an older wire under them are marked.
- A pin is marked when its net is not the one that its older net became. Nets become each other by the same pins, else by name, else by
  the most pins in common.
- A sheet that is gone is marked at its symbol in the parent, with the parts that went with it. All of a new sheet is new.
- Linked boards are compared by name.
- The older design is read once for a revision, off the UI thread, for the layer, the hover and the tree together. It is read again when the
  open design was read again or another power state is chosen.
- A row of the Compare page opens the sheet of its part or net, as every selection does.
