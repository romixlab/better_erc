# `CONN-20` Exposed metal with no ESD path

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Parts with touchable metal and their frame pins, mechanical intent.

**What it catches.** Metal a user can touch (connector shells, button and switch frames, card housings, rotary encoder and potentiometer shafts, display bezels) with no path to chassis or ground for an ESD strike.

**Why it matters.** A finger at 8 kV discharges into the first metal it reaches. With no path from that metal to ground the discharge jumps across to the closest trace or pin inside, past all the TVS diodes that sit on the connector lines. Shafts and frames are the classic hole in an otherwise protected product, because they are not "connectors" in the schematic.

**Example.** An EC11 rotary encoder on a plastic front panel, its metal shaft and bushing touchable, the frame pins left unconnected in the schematic: the IEC 61000-4-2 test on the knob resets the MCU through the encoder's A/B lines. Grounding the frame pins (or the bushing to the panel's chassis) gives the strike its path.

**How to check.** better_erc can list candidates: parts with frame, shell, mount or shield pins (encoders, pots, switches, card sockets, connectors) whose those pins are unconnected or not on a ground or chassis net; whether the metal is touchable in the product is the designer's call, recorded per part (`CFG-2`).

**Fix.** Tie the frame or shell to chassis or ground, close to where the strike enters; for a shaft through an insulated panel, a grounded bushing or a plastic knob.

**References.** Ott chapter 15 (§15.5 preventing ESD entry, §15.7 ESD grounding); SLVA680 §1, §2.4 (grounding schemes for ESD); IEC 61000-4-2.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
