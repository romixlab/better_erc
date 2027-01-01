# `RAIL-15` Enable pin above its maximum or below its high threshold

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, pin thresholds, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The enable and shutdown pins of regulators and load switches: the highest voltage that reaches the pin itself, against the pin's absolute maximum and high threshold (VIH) in the part data. The voltage is that of the rail the pin is tied to, of the resistor network in front of it (a pull-up, a divider, a series resistor) with every rail at its maximum, or of the supply of the pin that drives it. Levels count from the part's own ground pin: a buck converter that makes -12 V has its ground there, so an enable on GND is 12 V high.

**What it catches.** An EN pin tied straight to a rail above its absolute maximum, or driven from a rail or GPIO whose high is below the EN high threshold.

Also an enable that is tied or pulled to the level that turns the part off for good, while ICs take their supply from its output and nothing else brings it.

**What it leaves out.** A pin without limits in the part data, a rail without a known voltage, and a net that a connector, a zener, a diode or a pin of unknown use also reaches. A pin held at the level that turns the part off is taken as off on purpose when no IC hangs on the output, when another source may supply the output (a connector, a diode, another regulator), or when an unfitted part on the enable gives another build another level. The high threshold is not judged on an active-low pin, nor on one with an internal pull-up. Above the maximum behind a resistor the finding is an estimate, because a part with an internal clamp may allow it with a limited current.

**Why it matters.** Many regulators have a low-voltage EN (6 V, or Vin + 0.3 V) even when Vin goes much higher; tying EN to Vin is a habit copied from parts whose EN is high-voltage. Above the rating the pin breaks down; below VIH the part never starts or starts at random.

**Example.** An AP64060 with EN tied to VIN is fine, its EN "is a high-voltage pin and can be directly connected to VIN". The same tie on a TLV702 is out of rating above 6 V (EN max is VIN + 0.3 V or 6 V, whichever is smaller); an AOZ1375DI (EN max 6 V) tied to a 20 V VBUS breaks down.

**How to check.** The voltage at the EN pin (the rail from `NET-5` through the resistors in front of the pin, or the driving pin's supply) against the part's EN absolute maximum and VIH (`NET-7`). A maximum relative to the supply (VIN + 0.3 V) is taken with that supply at its own maximum. An enable held off is a warning, because the schematic does not say whether the supply is wanted.

**Fix.** A divider from Vin (which also sets a UVLO, `RAIL-25`), or drive EN from logic of the right level.

**References.** AP64060 "Enable"; TLV702 §6.1 (EN absolute maximum, note 3), §6.5 (VEN(high)); AOZ1375DI Absolute Maximum Ratings (EN to GND 6 V).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-15` reports on it.

### `rail-15_enable_levels`

<div class="berc-sheet" markdown>
![The test schematic rail-15_enable_levels](../../assets/schematics/rail-15_enable_levels.svg#only-light){ width="2659" }
![The test schematic rail-15_enable_levels](../../assets/schematics/rail-15_enable_levels-dark.svg#only-dark){ width="2659" }
</div>

```text
  error      RAIL-15 #h8c   U1.3 (EN) of TLV70218 gets 5 V from +5V, above its maximum of 3.6 V
                            pin U1.3
                            related: net +5V
                            maximum = 3.6 V (SLVSAG6D table 6.1 p. 4, table 6.5 p. 5) (partdb builtin:ti/tlv702.toml TLV702)
                            +5V voltage = 5 V (derived voltage from the net name)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:5395ea119b83e127
  error      RAIL-15 #tev   U11.3 (EN) of TLV70218 gets 5 V from U12.3 (PA0), supplied by +5V, above its maximum of 3.6 V
                            pin U11.3
                            related: net +5V, pin U12.3
                            maximum = 3.6 V (SLVSAG6D table 6.1 p. 4, table 6.5 p. 5) (partdb builtin:ti/tlv702.toml TLV702)
                            +5V voltage = 5 V (derived voltage from the net name)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:5395ea119b83e127
  error      RAIL-15 #hrh   U2.3 (EN) of AOZ1375DI-01 gets 24 V from +24V, above its maximum of 6 V
                            pin U2.3
                            related: net +24V
                            maximum = 6 V (AOZ1375DI p. 3, thresholds p. 4, open pin p. 12) (partdb builtin:aos/aoz1375di.toml AOZ1375DI)
                            +24V voltage = 24 V (derived voltage from the net name)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:7aa3a8441eb003fc
  error      RAIL-15 #ym3   U3.3 (EN) of RT5760A gets 24 V from +24V through R1, above its maximum of 6.5 V (estimate)
                            pin U3.3
                            related: net +24V, part R1
                            maximum = 6.5 V (DS5760-04 p. 9 and 10, open pin p. 3) (partdb builtin:richtek/rt5760.toml RT5760)
                            +24V voltage = 24 V (derived voltage from the net name)
                            pin current = none (assumed the pin has no internal clamp and draws no current through its resistor)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:eb27122e08e1911b
  error      RAIL-15 #znb   U4.3 (EN) of RT5760A gets at most 454.545 mV from +5V through R2 and R3, below its high threshold of 950 mV: the part may never start
                            pin U4.3
                            related: net +5V, part R2, part R3
                            high threshold = 950 mV (DS5760-04 p. 9 and 10, open pin p. 3) (partdb builtin:richtek/rt5760.toml RT5760)
                            +5V voltage = 5 V (derived voltage from the net name)
                            fix: an enable from a higher rail, or a divider that gives more than the threshold
                            input in1:f0f436e410a716ef
  error      RAIL-15 #ws8   U5.3 (EN) of TLV70218 gets at most 800 mV from +0V8, below its high threshold of 900 mV: the part may never start
                            pin U5.3
                            related: net +0V8
                            high threshold = 900 mV (SLVSAG6D table 6.1 p. 4, table 6.5 p. 5) (partdb builtin:ti/tlv702.toml TLV702)
                            +0V8 voltage = 800 mV (derived voltage from the net name)
                            fix: an enable from a higher rail, or a divider that gives more than the threshold
                            input in1:b030e1385ca93f82
```

### `rail-15_enables_held_off`

<div class="berc-sheet" markdown>
![The test schematic rail-15_enables_held_off](../../assets/schematics/rail-15_enables_held_off.svg#only-light){ width="2623" }
![The test schematic rail-15_enables_held_off](../../assets/schematics/rail-15_enables_held_off-dark.svg#only-dark){ width="2623" }
</div>

```text
  warning    RAIL-15 #hja   U1.3 (EN) of TLV70233 is held at GND for good and turns the part on only when high: +3V3_A never comes on, and U7 has no other supply
                            pin U1.3
                            related: net +3V3_A, net GND, part U7
                            U1.3 turns on = when high (derived pin name `EN` on a regulator)
                            fix: an enable tied or pulled to the level that turns the part on, or a pin that drives it; leave the part unfitted when the supply is not wanted
                            input in1:1e8d3acdfa4b5948
  warning    RAIL-15 #z53   U2.3 (EN) of TLV70233 is held at GND through R2 for good and turns the part on only when high: +3V3_B never comes on, and U8 has no other supply
                            pin U2.3
                            related: net +3V3_B, net GND, part R2, part U8
                            U2.3 turns on = when high (derived pin name `EN` on a regulator)
                            fix: an enable tied or pulled to the level that turns the part on, or a pin that drives it; leave the part unfitted when the supply is not wanted
                            input in1:1e8d3acdfa4b5948
```

### `rail-15_negative_ground`

<div class="berc-sheet" markdown>
![The test schematic rail-15_negative_ground](../../assets/schematics/rail-15_negative_ground.svg#only-light){ width="2033" }
![The test schematic rail-15_negative_ground](../../assets/schematics/rail-15_negative_ground-dark.svg#only-dark){ width="2033" }
</div>

```text
  error      RAIL-15 #0c8   U3.3 (EN) of LM2596S-ADJ gets 27.634 V above its own ground -12V_C from +15V, above its maximum of 25 V
                            pin U3.3
                            related: net +15V, net -12V_C
                            maximum = 25 V (SNVS124G section 6 p. 4, thresholds from -40 °C to 125 °C table 7.9 p. 7) (partdb builtin:ti/lm2596.toml LM2596)
                            +15V voltage = 15 V (derived voltage from the net name)
                            fix: a divider that keeps the pin within its maximum, or an enable from logic of the right level
                            input in1:6df06c7b4bcb0fcb
```

RAIL-15 also fires on the test schematics of other checks: `rate-11_voltage_drop`.

<!-- berc:generated-end -->
