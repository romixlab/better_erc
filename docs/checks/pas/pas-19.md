# `PAS-19` Thin-film or small thick-film resistor where pulses or ESD arrive

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-7 |

<!-- berc:facts-end -->

**Looks at.** The resistor's role (exposed series resistor, inrush limiter, discharge path, snubber), its technology and case.

**What it catches.** Thin-film resistors and small (0402, 0201) standard thick-film resistors in positions that take pulses: series resistors on connector lines in front of protection, the resistor of an RC input filter at a connector, inrush limiters, bleeder and discharge resistors of bulk capacitors, snubber resistors.

**Why it matters.** Thin films are thin: ESD and surge energy concentrate in the trimming cut and shift the value or open it. Small standard thick-film chips have little mass for a pulse and a lower ESD rating (Vishay CRCW: 400 V HBM in 0402, 2000 V in 1206). Anti-surge thick-film, MELF and carbon composition parts are built for it. The energy of a known pulse against the part's pulse curve is `RATE-27`; this check is the technology on an exposed line, where the pulse is not known.

**Example.** A 100 Ω 0402 thin-film resistor between a USB data line connector and an ESD diode: after an ESD event the line works but the resistor has drifted to 200 Ω.

**How to check.** For resistors in roles `ConnectorSeries`, `InrushLimiter`, `Discharge` and `Snubber`, report thin film and thick film below a case size (default 0603) not of an anti-surge series.

**Fix.** Anti-surge thick-film (Panasonic ERJ-P, Rohm ESR, Vishay CRCW-HP), thin-film MELF (Vishay MMA, MMB), or a larger case.

**References.** V-PULSE12; V-CRCW (ESD by case); P-ERJP; R-ESR; VPG-ESD (thin film shifts up to 5 % before it opens); V-MELF.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
