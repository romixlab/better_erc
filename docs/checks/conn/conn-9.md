# `CONN-9` Bipolar protector on a unipolar signal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Protector polarity (part data), signal range of the net.

**What it catches.** A bidirectional TVS on a line that never goes below ground in normal operation (logic, a 0-5 V sensor, a 5 V USB VBUS).

**Why it matters.** A unidirectional diode clamps negative transients at a forward drop, about −0.7 V; a bidirectional one only at its reverse breakdown, −6 V or more for a 5 V part. Many inputs tolerate −0.3 V and a few milliamps (`CONN-2`): a negative ESD or a reversed supply then reaches the protected pin at volts below ground.

**Example.** An SMF5V0CA (bidirectional) on a 5 V VBUS input to a buck converter whose VIN pin is rated −0.3 V: a reversed bench supply or a negative transient is clamped only around −6 V and the converter dies; the SMF5V0A (unidirectional) clamps the same event at a diode drop.

**How to check.** Bidirectional protectors (MPN suffix `CA`, library) on nets whose range (net class, rail, logic level, `CFG-2`) is non-negative.

**Fix.** The unidirectional variant of the same family, working voltage above the signal's maximum.

**References.** SSZB130 §2.2 (polarity: a unidirectional diode "helps protect downstream devices that cannot tolerate a negative voltage"); DS13560 Table 22 (negative injection limit).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
