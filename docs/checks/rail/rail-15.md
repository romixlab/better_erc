# `RAIL-15` Enable pin tied or driven above its maximum, or below its high threshold

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** EN absolute maximum and VIH, the voltage of what drives it.

**What it catches.** An EN pin tied straight to a rail above its absolute maximum, or driven from a rail or GPIO whose high is below the EN high threshold.

**Why it matters.** Many regulators have a low-voltage EN (6 V, or Vin + 0.3 V) even when Vin goes much higher; tying EN to Vin is a habit copied from parts whose EN is high-voltage. Above the rating the pin breaks down; below VIH the part never starts or starts at random.

**Example.** The AP64060 on B153A has EN tied to VIN: fine, its EN "is a high-voltage pin and can be directly connected to VIN". The same tie on a TLV702 is out of rating above 6 V (EN max is VIN + 0.3 V or 6 V, whichever is smaller); an AOZ1375DI (EN max 6 V) tied to a 20 V VBUS breaks down.

**How to check.** The EN net's voltage (rail from `NET-5`, or the driving pin's bank) against the part's EN absolute maximum and VIH (`NET-7`).

**Fix.** A divider from Vin (which also sets a UVLO, `RAIL-25`), or drive EN from logic of the right level.

**References.** AP64060 "Enable"; TLV702 §6.1 (EN absolute maximum, note 3), §6.5 (VEN(high)); AOZ1375DI Absolute Maximum Ratings (EN to GND 6 V).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
