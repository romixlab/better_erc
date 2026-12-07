# `MUX-3` SLG* (GreenPAK): suggest using all pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on netlist |

<!-- berc:facts-end -->

**Looks at.** The part's free pins, nearby signals.

**What it catches.** A GreenPAK (or similar configurable mixed-signal part) with unused pins on a board where nearby signals could use them: monitoring a power-good, driving an enable, adding an inversion or delay.

**Why it matters.** A GreenPAK is reprogrammable glue: once it is on the board, extra functions cost only a trace. Free pins routed to enables and status lines make later fixes a configuration change instead of a rework.

**Example.** An SLG46826 that sequences two rails has six free GPIOs; routing the third regulator's `PG` and `EN` through it would allow fixing the sequence later without a board spin.

**How to check.** List unconnected pins of SLG* parts and the control nets (enables, power-goods, resets) in the same area; what to route is a design decision.

**Fix.** Route candidates to free pins (with a 0 Ω option where the direct path should stay default).

**References.** Renesas GreenPAK overview; SLG46826 product page.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
