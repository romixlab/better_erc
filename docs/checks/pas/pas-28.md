# `PAS-28` NTC thermistor biased so its self-heating exceeds the measurement's accuracy

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-23, CFG-5, RPT-6 |

<!-- berc:facts-end -->

**Looks at.** The NTC's bias network, supply, dissipation constant and the accuracy wanted.

**What it catches.** An NTC thermistor in a measuring divider whose dissipation at the operating point, divided by its dissipation constant, warms it by more than the temperature accuracy the design needs.

**Why it matters.** Every thermistor heats itself: the error is `P / δ`, with δ from about 1 to 2 mW/K for small chips to 7 mW/K for leaded parts in still air (Vishay NTCLE100). A 10 kΩ NTC on 3.3 V with a 10 kΩ partner dissipates 0.27 mW at 25 °C: a few tenths of a kelvin for a chip, worse with lower values or higher voltages, and worst in still air or on an insulated board.

**Example.** A 1 kΩ NTC chip in a divider from 5 V for a battery temperature sense: over 1 K of self-heating, so the charger reads the battery warmer than it is.

**How to check.** For NTCs in a divider (`RPT-6`), compute the power at the expected temperature range's ends and the error `P / δ`; report above the budget (the project's or a default of 0.5 K).

**Fix.** A higher NTC and partner resistance, a lower bias voltage, or bias only while measuring.

**References.** V-NTC.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
