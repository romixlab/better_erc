# `RAIL-17` Regulator configuration pins floating where the datasheet says tie them

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Pin roles (MODE, SYNC, FREQ, FPWM, VSEL), the datasheet rule.

**What it catches.** A MODE, SYNC, FREQ, FPWM or VSEL pin on a single-pin net when the datasheet says to tie it high or low (or allows floating only for some options).

**Why it matters.** A floating CMOS configuration input picks a mode at random, per board and per temperature: one unit runs in PFM with its light-load ripple, the next in forced PWM; a VSEL picks the output voltage.

**Example.** A buck with a MODE pin (high = forced PWM, low = PFM) left open because an older sibling had an internal pull-down: on the part fitted, the pin drifts, the converter changes between PFM and PWM from board to board, and the light-load ripple on the ADC rail with it.

**How to check.** Single-pin nets on configuration pins (`NET-7` role); report unless the part data marks the pin as having a defined internal pull.

**Fix.** Tie to the level the design wants, or through a 0 Ω option for both.

**References.** RT5760 Ordering Information (the operating mode is fixed by the part option there, not a pin: one reason the same check must read the part data).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
