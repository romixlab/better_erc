# `DRV-16` Gate driver bootstrap diode or capacitor missing

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Driver pin roles (HB/HS, VB/VS), whether the diode is internal.

**What it catches.** A half-bridge or high-side gate driver whose bootstrap capacitor (between its bootstrap pin and the switch node) is missing, or whose bootstrap diode (from the driver supply to the bootstrap pin) is missing on a part without an internal one.

**Why it matters.** The high-side gate is driven from the bootstrap capacitor, which floats on the switch node and is recharged through the diode each time the low side is on. Without the capacitor the high side never turns on; without the diode it turns on once and then decays.

**Example.** An IR2104 half-bridge driver with C between VB and VS but no external diode from VCC to VB: the high side switches for a few cycles from the initial charge and then stays off.

**How to check.** Driver parts by pin roles (`NET-7`): a capacitor between the bootstrap pin and the switch node, and a diode from the driver supply to the bootstrap pin unless the part data says it is internal.

**Fix.** Add both; size the capacitor for the high-side gate charge and the longest on time (SLUA887).

**References.** SLUA887 §2 "Basic Operation of Bootstrap Circuit", §3.1 "Bootstrap Capacitor", §3.3 "External Bootstrap Diode"; SLUA618 §5.2.2 "Bootstrap Gate-Drive Technique"; Toshiba gate drive §3.2 "Bootstrap circuit".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
