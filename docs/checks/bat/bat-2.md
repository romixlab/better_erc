# `BAT-2` Charger thermistor pin floating or tied so it disables charging

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Charger pin roles (TS, NTC, THERM), the documented way to disable the function.

**What it catches.** A charger's temperature-sense input (TS, NTC, THERM) that is left unconnected, tied to ground or to a rail, instead of going to a thermistor in the pack or to the fixed resistor the datasheet gives for "no thermistor".

**Why it matters.** The charger reads the TS voltage against a window: too high reads as cold, too low as hot, and either suspends charging. A floating pin is pulled out of the window by the charger's own bias current, so the board never charges; tied to ground it reads as a permanently hot pack. Each family documents one specific way to disable the check, and it differs between parts.

**Example.** A BQ24075 with TS tied to ground "because there is no thermistor": TS reads below the hot threshold and charging stays suspended, while CHG keeps showing "charging". The datasheet asks for a 10 kΩ resistor from TS to VSS, or a 103AT-2 type 10 kΩ NTC in the pack.

**How to check.** The pin with role TS of a part classed as charger (`NET-7`): flag it unconnected, on a rail or on ground with no resistor, unless the part's data says that is its documented disable option; compare a fixed resistor with the value the part data gives.

**Fix.** Wire the pack's thermistor, or the fixed resistor (or divider) the datasheet documents for "TS not used".

**References.** BQ2407x §9.3.6 (battery pack temperature monitoring, 10 kΩ from TS to VSS when not used), §10.2.2.3 (TS function), §7 (pin functions, TS).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
