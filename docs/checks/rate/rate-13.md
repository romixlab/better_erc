# `RATE-13` Diode current or reverse voltage

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The diode's path current and reverse voltage, its ratings.

**What it catches.** A diode whose average forward current exceeds its rating, or whose reverse voltage in the circuit is above (or close to) its maximum repetitive reverse voltage: a 20 V Schottky on a 24 V rail, a 200 mA diode in a 1 A path.

**Why it matters.** Schottky diodes in particular have low reverse ratings and a leakage current that rises steeply with temperature; near the rating they leak, heat, leak more and fail short. Overloaded in the forward direction, small diodes overheat. Reverse-polarity and OR-ing diodes carry the whole board's current, so a small-signal part chosen "because it was in the library" is overloaded at once.

**Example.** A BAT54 (Schottky, 30 V VRRM, 200 mA) used as an OR-ing diode between USB and a battery pack on a board drawing 500 mA: more than twice its rated current. The same diode on a 24 V rail has only 25 % reverse margin, before transients.

**How to check.** For each diode, take the reverse voltage across it in the worst case from its rails and the path current from the project (or the downstream loads); compare with VRRM and IF(AV) from the part data, with a margin.

**Fix.** A diode rated for the current and with margin on reverse voltage (Schottkys at 1.5-2× the rail), or an ideal-diode controller with a FET for higher currents.

**References.** Diodes Inc., BAT54 datasheet DS11005 (VRRM 30 V, IO 200 mA) ([diodes.com](https://www.diodes.com/assets/Datasheets/ds11005.pdf)); SLVA477 §4 (rectifier diode current rating in a buck converter).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
