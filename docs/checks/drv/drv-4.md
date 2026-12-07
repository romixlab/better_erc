# `DRV-4` Several gates on one driver: charge-pump capacity

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Driver type and its charge-pump current, gate charge.

**What it catches.** A gate driver with a built-in charge pump (ideal-diode controllers, hot-swap and high-side drivers) whose output drives several FET gates in parallel.

**Why it matters.** A charge pump supplies microamps to a few hundred microamps. Each extra gate adds its charge and its leakage (and that of any gate TVS or pull-down): turn-on slows from microseconds to milliseconds, the FETs sit in their linear region meanwhile, and a gate-source resistor sized for one FET may hold the gate below full enhancement.

**Example.** An ideal-diode controller whose datasheet assumes one FET, given two in parallel for current: the turn-on time doubles, and a 100 kΩ gate pull-down per FET (two in parallel, 50 kΩ) takes enough of the charge pump's current that the gates never reach their full drive.

**How to check.** Driver outputs (by part role) whose net reaches more than one gate; report the gate count, the sum of gate charge and the DC load on the gate net.

**Fix.** Check the driver's charge-pump current against the total; use a driver with a stronger pump or a separate supply, or fewer, larger FETs.

**References.** AN11158 §2.6.2.1 "Gate charge"; SLVAE57 §6.6.1 "Back-to-Back FET Driving Ideal Diode Controllers"; the driver's datasheet (charge-pump current).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
