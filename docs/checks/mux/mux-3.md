# `MUX-3` GreenPAK with unused pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on netlist |

**Missing:** control nets on the sheets next to the part's own, free pins whose symbol names them by number alone.

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** The free pins of a GreenPAK (`SLG46…`, `SLG47…`) or a TPLD, and the enables, power-goods and resets of the other parts on its sheet.

**What it catches.** A GreenPAK (or similar configurable mixed-signal part) with unused pins on a board where nearby signals could use them: monitoring a power-good, driving an enable, adding an inversion or delay.

**Why it matters.** A GreenPAK is reprogrammable glue: once it is on the board, extra functions cost only a trace. Free pins routed to enables and status lines make later fixes a configuration change instead of a rework.

**Example.** An SLG46826 that sequences two rails has six free GPIOs; routing the third regulator's `PG` and `EN` through it would allow fixing the sequence later without a board spin.

**How to check.** better_erc (`erc_checks/src/mux/mux_3.rs`) lists the unconnected `IO`, `GPIO`, `GPI` and `GPO` pins of such a part, and the nets on its sheet with an enable, a power-good or a reset pin of another part that the GreenPAK is not on. Each part with both is a candidate: what to route is a design decision. A part is known by its value or its symbol's name. Parts on a linked board do not count: their nets are reached only over pins of the connector.

**Fix.** Route candidates to free pins (with a 0 Ω option where the direct path should stay default).

**References.** Renesas GreenPAK overview; SLG46826 product page.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-3` reports on it.

### `mux-3_free_pins`

<div class="berc-sheet" markdown>
![The test schematic mux-3_free_pins](../../assets/schematics/mux-3_free_pins.svg#only-light){ width="1034" }
![The test schematic mux-3_free_pins](../../assets/schematics/mux-3_free_pins-dark.svg#only-dark){ width="1034" }
</div>

```text
  suggestion MUX-3 #3jz     U1 is configurable and has pins without a use: U1.2 (IO1), U1.3 (IO2) and U1.4 (IO3). Its sheet has /IO_A and /REG_PG that it could watch, delay or drive
                            part U1
                            related: net /IO_A, net /REG_PG, pin U1.2, pin U1.3, pin U1.4
                            fix: route the enables, power-goods and resets that a later fix may need to the free pins, with a 0 Ω resistor where the direct way stays the default
```

<!-- berc:generated-end -->
