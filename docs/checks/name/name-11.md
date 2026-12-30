# `NAME-11` Negative rail named without its sign

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on `NET-5` |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Net names, the power structure (`NET-5`).

**What it catches.** A negative rail named without a minus (`5V_NEG`, `VEE`, `V5N`), or with a sign in a form the name parser does not read.

**Why it matters.** A name without its sign is read by a rule, not stated: better_erc reads `-5V0` as −5 V, and `5V0_NEG` as −5 V too, but only because of the `NEG` marker (the voltage fact says so in its note). A marker it does not know (`V5N`, `5V_M`) leaves a +5 V rail where −5 V sits, and a check that compares pin ratings sees the wrong sign. People misread it the same way when they look for "the 5 V rail" with a meter.

**Example.** An op-amp supply `+5V0` and `5V0_NEG`: a parser that finds `5V0` in both gives the negative supply +5 V and the op-amp's V− pin looks shorted to V+ in every voltage check.

**How to check.** Rails whose name contains `NEG`, `VEE`, `VSS_A` style markers or which a converter makes below ground, and whose parsed voltage is positive or missing. A converter makes a rail below ground if its inductor goes from the switching node to ground only, or if it is a linear regulator that its symbol describes as negative (`Negative 1A 35V Linear Regulator`). The negative half of a pair (`BR_N` beside `BR_P`) is left out: its suffix names the half, not the sign.

**Fix.** Name negative rails with a leading minus (`-5V0`, `-12V`) and make sure the parser reads it.

**References.** better_erc `erc_analysis/src/power.rs` (`read_name`: the sign from a `NEG`, `VEE`, `VNEG` or `V-` marker, `NetName::sign_from_marker`; `VEE` is a negative rail, not a ground); catalogue `RAIL-3`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-11` reports on it.

### `name-11_negative_rail_names`

<div class="berc-sheet" markdown>
![The test schematic name-11_negative_rail_names](../../assets/schematics/name-11_negative_rail_names.svg#only-light){ width="1195" }
![The test schematic name-11_negative_rail_names](../../assets/schematics/name-11_negative_rail_names-dark.svg#only-dark){ width="1195" }
</div>

```text
  suggestion NAME-11 #5e5   5V0_NEG is read as -5 V only by its negative marker: write the sign (`-5V`)
                            net 5V0_NEG, pin U1.4
                            voltage = -5 (derived voltage from the net name, negative by its NEG marker)
                            fix: name negative rails with a leading minus (`-5V0`, `-12V`)
  suggestion NAME-11 #10k   VAUX carries negative supply pins U2.4 (V-) but reads without a sign
                            net VAUX, pin U2.4
                            fix: name negative rails with a leading minus (`-5V0`, `-12V`)
```

### `name-11_negative_regulators`

<div class="berc-sheet" markdown>
![The test schematic name-11_negative_regulators](../../assets/schematics/name-11_negative_regulators.svg#only-light){ width="1832" }
![The test schematic name-11_negative_regulators](../../assets/schematics/name-11_negative_regulators-dark.svg#only-dark){ width="1832" }
</div>

```text
  suggestion NAME-11 #rgc   /+5V_INV is made below ground by U1 but reads +5 V
                            net /+5V_INV
                            related: part U1
                            voltage = 5 (derived voltage from the net name)
                            fix: name negative rails with a leading minus (`-5V0`, `-12V`)
  suggestion NAME-11 #8zq   /VCC_BIAS is made below ground by U3 but reads without a sign
                            net /VCC_BIAS
                            related: part U3
                            fix: name negative rails with a leading minus (`-5V0`, `-12V`)
```

NAME-11 also fires on the test schematics of other checks: `pas-23_high_voltage_divider`.

<!-- berc:generated-end -->
