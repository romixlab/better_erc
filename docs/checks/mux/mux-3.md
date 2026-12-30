# `MUX-3` GreenPAK with unused pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on netlist |

<!-- berc:facts-end -->

**Looks at.** The free pins of a GreenPAK (`SLG46…`, `SLG47…`) or a TPLD, and the enables, power-goods and resets of the other parts on its sheet.

**What it catches.** A GreenPAK (or similar configurable mixed-signal part) with unused pins on a board where nearby signals could use them: monitoring a power-good, driving an enable, adding an inversion or delay.

**Why it matters.** A GreenPAK is reprogrammable glue: once it is on the board, extra functions cost only a trace. Free pins routed to enables and status lines make later fixes a configuration change instead of a rework.

**Example.** An SLG46826 that sequences two rails has six free GPIOs; routing the third regulator's `PG` and `EN` through it would allow fixing the sequence later without a board spin.

**How to check.** better_erc (`erc_checks/src/mux/mux_3.rs`) lists the unconnected `IO`, `GPIO`, `GPI` and `GPO` pins of such a part, and the nets on its sheet with an enable, a power-good or a reset pin of another part that the GreenPAK is not on. Each part with both is a candidate: what to route is a design decision. A part is known by its value or its symbol's name. Parts on a linked board do not count: their nets are reached only over pins of the connector.

**Fix.** Route candidates to free pins (with a 0 Ω option where the direct path should stay default).

**References.** Renesas GreenPAK overview; SLG46826 product page.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
