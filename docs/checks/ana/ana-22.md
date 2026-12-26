# `ANA-22` Mid-rail bias divider without a capacitor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** Dividers from a rail, op-amp inputs, capacitors.

**What it catches.** A divider from a supply rail to ground that sets the bias of a single-supply stage (often two equal resistors to mid-rail), with no capacitor from its midpoint to ground.

**Why it matters.** The divider passes half of all supply noise straight into the signal path: the stage's power-supply rejection is now that of a resistor divider, 6 dB, instead of the op-amp's 80 dB or more. In single-supply audio and sensor stages this is the usual source of hum, digital whine and "motor-boating".

**Example.** A 3.3 V microphone stage biased by 100 kΩ / 100 kΩ from the same rail as a BLE radio: the radio's current pulses at 1.6 kHz appear in the audio at half their supply amplitude. A 10 µF capacitor at the midpoint puts the corner at 0.3 Hz.

**How to check.** Two resistors between a rail and ground (`NET-5`) whose midpoint drives an op-amp input (directly or through a resistor) with no capacitor from that midpoint to ground.

A capacitor to the divider's own supply is right where the signal follows that supply too: the amplifier's other input hangs on the same rail by a resistor and has none to ground, such as the load resistor of a transistor in front of it. The supply's noise is then on both inputs, and the amplifier rejects it. With any other signal such a capacitor puts the noise on the bias, and the check reports it.

**Fix.** A capacitor from the midpoint to ground (corner well below the signal band), or a buffered reference shared by several stages.

**References.** Kitchin, "Preserving power-supply rejection (PSR) when amplifiers are referenced from the supply rail using voltage dividers" (Figure 10), "Decoupling single-supply op-amp circuits" (Figures 12, 13); MT-035 "Circuit design considerations for single-supply systems".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-22` reports on it.

### `ana-22_bias_divider_caps`

<div class="berc-sheet" markdown>
![The test schematic ana-22_bias_divider_caps](../../assets/schematics/ana-22_bias_divider_caps.svg#only-light){ width="2863" }
![The test schematic ana-22_bias_divider_caps](../../assets/schematics/ana-22_bias_divider_caps-dark.svg#only-dark){ width="2863" }
</div>

```text
  suggestion ANA-22 #dak    bias divider R1 and R2 on /BIAS feeds U1 with no capacitor to ground: the supply's noise rides on the bias
                            net /BIAS, part R1, part R2
                            related: part U1
                            fix: a capacitor from the midpoint to ground (corner well below the signal band), or a buffered reference
```

### `ana-22_bias_to_supply`

<div class="berc-sheet" markdown>
![The test schematic ana-22_bias_to_supply](../../assets/schematics/ana-22_bias_to_supply.svg#only-light){ width="2886" }
![The test schematic ana-22_bias_to_supply](../../assets/schematics/ana-22_bias_to_supply-dark.svg#only-dark){ width="2886" }
</div>

```text
  suggestion ANA-22 #sa7    bias divider R5 and R6 on /BIAS_2 feeds U2 with no capacitor to ground: the supply's noise rides on the bias
                            net /BIAS_2, part R5, part R6
                            related: part U2
                            fix: a capacitor from the midpoint to ground (corner well below the signal band), or a buffered reference
  suggestion ANA-22 #avf    bias divider R13 and R14 on /BIAS_4 feeds U4 with no capacitor to ground: the supply's noise rides on the bias
                            net /BIAS_4, part R13, part R14
                            related: part U4
                            fix: a capacitor from the midpoint to ground (corner well below the signal band), or a buffered reference
  suggestion ANA-22 #fpb    bias divider R15 and R16 on /SENSE_4 feeds U4 with no capacitor to ground: the supply's noise rides on the bias
                            net /SENSE_4, part R15, part R16
                            related: part U4
                            fix: a capacitor from the midpoint to ground (corner well below the signal band), or a buffered reference
```

ANA-22 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-13_adc_full_scale`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-5_reference_divider`, `ana-6_common_mode_range`, `ana-7_output_swing`, `ana-8_input_beyond_supply`, `mux-6_analog_on_digital_pin`, `pas-5_megohm_dividers`, `pas-6_timing_capacitors`.

<!-- berc:generated-end -->
