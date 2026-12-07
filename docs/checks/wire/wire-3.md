# `WIRE-3` Label not attached to a wire or pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The schematic (labels and wire geometry).

**What it catches.** A net label whose connection point touches no wire end, wire segment or pin: placed beside the wire, or one grid step off after a move.

**Why it matters.** A label that touches nothing names nothing. The wire it was meant for gets an auto name, the other labels of the same name form a net without it, and the drawing still reads as connected. The netlist loses the label entirely, which is why this needs the schematic.

**Example.** `CAN_STB` dragged together with a block and left 1.27 mm (half a grid) off its wire: the transceiver's STB pin floats on an auto-named net, a TCAN1042 stays in standby (its STB has an internal pull-up), CAN is silent.

**How to check.** For every label in the schematic, test its anchor against wire segments and pin ends on the same sheet; KiCad reports the same as a dangling label.

**Fix.** Snap the label onto the wire; keep the schematic grid at 1.27 mm (50 mil) so it cannot sit between points.

**References.** KiCad "Label not connected" (`label_dangling`), "Symbol pin or wire end off connection grid" (`endpoint_off_grid`); Altium ERC "Floating net labels".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
