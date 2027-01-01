# The Sheets page

The Sheets page draws each sheet as it is in the schematic, and adds what better_erc knows: the findings, and which nets and parts have power.

![The sheet "USB and power" of the demo board with the 3.3 V net lit](../assets/app/sheets-light.png#only-light)
![The sheet "USB and power" of the demo board with the 3.3 V net lit](../assets/app/sheets-dark.png#only-dark)

## Look at a sheet

The panel of the page lists the sheets as a tree. When the design has several boards, each has a row over its sheets with the name of the board; click it to fold the sheets away. Drag to move the sheet, turn the wheel to zoom at the pointer, and choose "Fit" to see all of it. A double click on a sheet symbol opens that sheet.

A click selects anything drawn: a part, a pin, a net, also a text, a table cell, or a graphic. On a wire or a label it selects the whole net, and the inspector says which segment or label it was. Where several lie on each other, click again to select the next one; the tooltip says which it is. Drag with Shift to select in a frame: to the right it takes what is whole in it, to the left also what it touches. Escape clears the selection. While the inspector is closed, the bottom bar names what is selected, and a click there opens the inspector. A selected net is lit on every sheet, and the tree marks the sheets that show the selection. A part, pin, or net that you select on another page comes into view on its sheet.

## See findings and power on the sheet

- Each finding has a mark at the items it is about. The text shows under the pointer, and a click selects the items.
- A part without power in the state now is grey. A part for which the app cannot tell has a dotted frame. The text under the pointer gives the reason.
- A net that is on in the state now glows. One for which the app cannot tell has a dashed line, and one that is off has nothing.
- Dots move along the wires of a net that is on, from its source to its loads. Their speed says nothing about the current. Where the way is not known, as in a loop or between two sources, the net glows and nothing moves. "Power on the sheets" in the settings turns the glow and the movement off, each on its own.
- A double click on a pin of a linked connector opens the other board with the paired pin selected.

![A part of the sheet USB and power: the nets that are on glow, and dots move along them into the converter U2 and out to the 3.3 V rail](../assets/app/sheets-power-light.png#only-light)
![A part of the sheet USB and power: the nets that are on glow, and dots move along them into the converter U2 and out to the 3.3 V rail](../assets/app/sheets-power-dark.png#only-dark)

In the picture, the dots come from the fuse into the supply pins of the converter U2, and go from the inductor L1 to the loads on `+3V3`. The feedback line to `FB` has no dots: it carries a signal and no supply.

To see what a missing board or source does to a circuit, choose [a state](power-states.md#choose-a-state) in the bottom bar while you look at the sheet.

## Move a field

The Move tool moves the fields of a symbol, such as its reference, in the `.kicad_sch` file. It is off until you turn on "Tools that change sheets" in the settings. Each change is written at once, and "Undo" takes it back. The app does not write a sheet while KiCad has it open.

## Colours

The sheets have the colours of the theme that is chosen in KiCad's schematic editor, and follow it when it changes. "Sheet colours" in the [settings](settings.md#settings) picks the colours of the app instead.
