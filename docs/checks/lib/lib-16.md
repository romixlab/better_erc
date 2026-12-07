# `LIB-16` Pin without a pad, pad without a pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3, IMP-1 |

<!-- berc:facts-end -->

**Looks at.** Symbol pin numbers, footprint pad numbers.

**What it catches.** A mismatch between the symbol's pin numbers and the footprint's pad numbers: a pin whose number has no pad (its net never reaches copper), a pad with no pin (it gets no net), or two pins on the same pad with different nets.

**Why it matters.** A pin without a pad is the worst case: the schematic shows a connection that does not exist on the board, and nothing downstream knows. A pad without a pin is often an exposed pad or a mounting tab that should be ground and is left floating (`LIB-10`). Both typically come from a symbol and a footprint made for different packages or with different numbering conventions (letters vs numbers for BGAs, `EP` vs `17` for exposed pads).

**Example.** A TLV702 LDO symbol for the 5-pin SOT-23 (1 IN, 2 GND, 3 EN, 4 NC, 5 OUT) placed on a 3-pad SOT-23 footprint: pins 4 and 5 have no pad, so the output net never reaches copper and the rail it feeds is unconnected on the board. "Update PCB from schematic" warns about the missing pads, but only in a dialog nobody re-reads.

**How to check.** Read the pad numbers of each footprint (board file or library, `TOOL-3`) and the pin numbers of the symbol (netlist `libparts`, `IMP-1`); report pins without pads, pads without pins that are not mechanical (`MP`, `SH` per KLC S3.7), and duplicated pin numbers with different nets.

**Fix.** Pick the footprint that matches the symbol's package, or fix the numbering in one of them; give the exposed pad a pin.

**References.** KLC S3.7 (pin numbering for specialized pads), S4.3 (pin stacking), F4.3 (connected copper elements share a pad number); KiCad PCB "Update PCB From Schematic (forward annotation)" ([docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html#forward-annotation)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
