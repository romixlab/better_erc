# `RATE-21` Linear regulator dissipation vs its package

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on RPT-2, CFG-2, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Input and output voltage, output current, the package's thermal resistance.

**What it catches.** A linear regulator whose dissipation, (Vin − Vout) × Iout, raises its junction above the maximum temperature for its package and board: a SOT-23 at about 250 °C/W cannot dissipate 0.3 W at room temperature, let alone in a warm box.

**Why it matters.** LDOs are chosen by current and dropout; the heat is forgotten. An LDO dropping 5 V to 1.8 V at 100 mA burns 0.32 W, and in a SOT-23 that is about 80 °C above ambient. The regulator goes into thermal shutdown and the rail cycles on and off, or the part runs at the edge of its rating for its whole life.

**Example.** For B200A's planned adjustable IO supply (an LDO from VBUS), the worst case of about 14 outputs shorted through their 255 Ω at 1.8 V is about 90 mA, roughly 0.3 W from 5 V: the TLV702's SOT-23 (RθJA 249.2 °C/W) would rise about 75 °C, too much; the B200 change list asks for SOT-223 or a DFN with a pad.

**How to check.** Take Vin (the input rail's maximum), Vout and the maximum output current (`RPT-2` or the project); compute P = (Vin − Vout) × Iout plus Vin × Iq; multiply by RθJA from the part data for the package and add the board's maximum ambient; report above the maximum junction temperature (with margin).

**Fix.** A package with lower thermal resistance and copper under it, a lower input voltage (a buck first), or a switching regulator.

**References.** TLV702 datasheet §6.4 "Thermal Information" (RθJA 249.2 °C/W for SOT-23); SLVA118 §3 (power dissipation), §4 (thermal equations); SPRA953 §1; B200 rev B change list (adjustable LDO, heat).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
