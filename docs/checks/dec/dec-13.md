# `DEC-13` Datasheet-specified bias or set resistors missing, off value, or too loose

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Pin roles (RBIAS, RZQ...), datasheet value and tolerance.

**What it catches.** A pin that must carry a precision resistor (to ground or to a rail) with no resistor, a different value, or a looser tolerance than the datasheet asks.

**Why it matters.** These resistors set internal currents: a USB PHY's transceiver bias, an Ethernet PHY's output amplitude, a DDR ZQ calibration (240 Ω 1 %), a charger's current. Off value means out-of-spec eye diagrams, wrong termination after calibration, or the wrong charge current, and the board works on the bench and fails compliance. A 5 % jellybean of the right value passes a value check and still misses the spec.

**Example.** The USB2514B on B153A has RBIAS 12K; DS00001692C Table 3-2 asks "12.0 kΩ (±1 %)" from RBIAS to ground. The check reads the tolerance from the BOM line: a 12K 5 % from the generic library would be flagged.

**How to check.** Pin roles and the required value and tolerance from the library (`NET-7`); compare with the resistor on the pin's net (`IMP-6` for the value, the BOM field for the tolerance).

**Fix.** The exact value and tolerance (1 % or better), placed next to the pin with nothing else on the net.

**References.** DS00001692C Table 3-2 (RBIAS 12.0 kΩ ±1 %).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
