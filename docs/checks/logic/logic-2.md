# `LOGIC-2` IO going to two MCUs or SoCs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-9 |

<!-- berc:facts-end -->

**Looks at.** Which parts are controllers.

**What it catches.** A net with IO pins of two different programmable controllers.

**Why it matters.** Two controllers on one line need an agreement: who drives, when, and what each does while the other is in reset or unpowered (backfeed through the unpowered one's clamp diodes). IRQs and buttons shared by two MCUs are the classic trap: one MCU sets its pin as an output by mistake, or a button that should wake both also reaches a reset input of one.

**Example.** A button on a line that goes both to the application MCU's wake-up pin and, via a forgotten net tie, to the supervisor's `NRST`: pressing it to wake the board resets the supervisor.

**How to check.** Nets with IOs of two or more parts that are controllers (`NET-9`); report the pin roles on both sides (`NET-7`) for review, and add a backfeed check when the two have different rails.

**Fix.** A series resistor (limits the fight and the backfeed), an open-drain arrangement with a pull-up, or a buffer owned by one side; document which controller owns the line.

**References.** AN4899 §6.2 (cross-domain leakage); AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
