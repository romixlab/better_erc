---
id: VIEW-56
title: Changes since an older revision on the sheet
status: wip
summary: The Sheets page marks what is new, changed or gone since the revision chosen on the Compare page, and the tree counts it per sheet.
code:
  - better_erc_app/src/views/sheets/changes/mod.rs
  - better_erc_app/src/views/sheets/changes/model.rs
  - better_erc_app/src/views/sheets/changes/joints.rs
  - better_erc_app/src/views/sheets/changes/buses.rs
  - better_erc_app/src/views/sheets/layers/changes.rs
related:
  - VIEW-13
  - VIEW-50
---
Missing: marks for other rules of a net class with the same name, such as another track width. Pins with one number that are drawn on different nets: the
schematic reader gives a number one net, so a change of the others does not show.

- The switch Changes in the row of tools shows the marks. It is on by default, and off with the reason while no revision is chosen, while the
  older one cannot be read, and on a linked board that was not compared.
- New has a solid frame and a plus, changed a dashed one and a zigzag, gone a dotted one and a minus. Wires and pins have such a line
  along them. So the kinds differ without their colours.
- A sign is outside of its frame and beside its line, where it covers no other mark, unless there is no such place.
- What is gone is drawn faint from the older drawing at its old place.
- The hover says what changed: `Value: 10k to 12k`, `Pin 2: /SDA to /SCL`. It works on gone things too, and on
  the texts of a part. On an item it names only the changes at that item, not those of one close to it.
- The tree says how many changes a sheet has, and its hover names each. The switch does not change the tree.
- A move alone is not marked and not counted. A reviewer asks whether the circuit is another one, and a sheet that was only tidied would
  hide the one real change among its marks. This holds for a part or a label that moved, also to another sheet, for a wire laid another way,
  and for a net drawn in other pieces. A changed part that moved too is marked at its new place.
- Parts pair by designator, then by the UUID of their symbols: one with only another designator is changed, not new.
- A wire or a label counts when its net connects other pins or has another name, and it joins other things than before. Only the pieces
  without an older wire under them are marked.
- A pin is marked when its net is not the one that its older net became. Nets become each other by the same pins, else by name, else by
  the most pins in common. A pin that only one revision's symbol has is told as well: `Pin 8: gone, was on /VCC`.
  A number that an older netlist has on several nets is told as not known.
- A no-connect flag is known by the pin it is on, directly or through a wire: `Gone: no-connect flag on U1.5`.
- A junction is marked where it joins or splits what was not so before, and no marked wire or bus says it already.
- A bus counts as a wire does. A bus entry is known by its place, else by its wire and its bus.
- The pin of a sheet symbol is known by its name, else by its place on the box. Another name, type or net is a change.
- A label with another type (input, output) is changed. A net class flag that is new or gone is marked too.
- A net of another net class is marked at all of its wires, or at its labels and pins where it has no wires: `Net class: Default to Fast,Default`,
  as KiCad names a class that takes the rules it leaves out from the default one.
  Where only one revision has a project file, the classes are not compared, and the hovers of the switch and of the tree say so.
- Texts, graphics and the title block have no marks: they do not change the circuit. The hover of the switch says what is not marked, and the
  count of the tree leaves the same things out.
- There is no list of the marks to step through: the Compare page is that list, and its rows go to the sheet.
- A sheet that is gone is marked at its symbol in the parent, with the parts that went with it. All of a new sheet is new.
- Linked boards are compared by name.
- The older design is read once for a revision, off the UI thread, for the layer, the hover and the tree together. It is read again when the
  open design was read again or another power state is chosen. Until then there are no marks and no counts, since those of the design as
  it was would lie at wrong places; the hover says `Comparing with v1.0`.
- A row of the Compare page opens the sheet of its part or net, as every selection does.
