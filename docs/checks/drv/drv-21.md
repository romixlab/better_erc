# `DRV-21` MOSFET gate held near its threshold

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-7, CFG-5 |

**Missing:** gates with a connector on the network or a diode that conducts; levels an output drives.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The lowest and highest VGS(th) of each MOSFET (part data), and the gate-source voltage that the resistors around its gate leave it while no output drives it: with its buttons, switches and other transistors open, and with each of them closed.

**What it catches.** A MOSFET whose gate rests between off and on: closer than `threshold_margin` (0.1 V) to the lowest VGS(th), or above it but below the highest. A divider that was meant to give a logic level, or a pull-down much weaker than the pull-up beside it, leaves such a voltage.

**Why it matters.** At VGS(th) a MOSFET already conducts its specified test current, 250 µA or 1 mA in most data sheets, and tens of millivolts below it still microamperes. The threshold also falls by about 2 mV for each °C. A strap or an enable with a pull-down of 1 MΩ goes high on 2 µA, so the transistor counts as on there although it was meant to be off. One board works, the next one or a warm one does not.

**Example.** A slide switch puts 75 kΩ to ground on a line with a 10 kΩ pull-up to 3.3 V. An MCU reads the line as high, 2.9 V. The gate of a P-channel MOSFET on the same line rests 0.39 V from its source, and VGS(th) of that MOSFET starts at 0.4 V. With 470 kΩ in place of 75 kΩ only 0.07 V remain.

**How to check.** For each MOSFET with its source on a rail or ground, solve the resistor network from the gate to the rails, once for each switch position. A source behind a current-sense resistor of up to 1 Ω (a chosen value) counts as on the rail or ground at the far end; the drop across the resistor is not known and only lowers the gate-source voltage. A Zener between gate and source or a diode over the gate resistor changes nothing while the voltages keep it off: a diode up to 0.15 V forward, a Zener up to 80 % of its voltage (chosen values). A gate network with a diode that may conduct, a connector or an output that always drives is not judged, nor is a fixed divider that nothing switches: that one is a bias on purpose. A gate whose drive is too low to turn the transistor on is `DRV-1`'s, and a P-channel MOSFET that no level turns off is `DRV-2`'s.

The default of `threshold_margin` is a chosen value, not a datasheet figure.

**Fix.** Choose the resistors so that every position leaves the gate at its source, or well past the threshold: a pull-down of at least 20 times the pull-up, or a switch straight to ground.

**References.** SSM3J35MFV data sheet p. 2 (Vth 0.4 V to 1.0 V); AN11158 §2.6.1 (VGS(th) over temperature, subthreshold current).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-21"]`, or for one run with `--set DRV-21.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-21.threshold_margin` | 0.1 V | how far below the minimum VGS(th) a gate has to rest to count as off, for the threshold's fall in the heat |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-21` reports on it.

### `drv-21_gate_near_threshold`

<div class="berc-sheet" markdown>
![The test schematic drv-21_gate_near_threshold](../../assets/schematics/drv-21_gate_near_threshold.svg#only-light){ width="2565" }
![The test schematic drv-21_gate_near_threshold](../../assets/schematics/drv-21_gate_near_threshold-dark.svg#only-dark){ width="2565" }
</div>

```text
  warning    DRV-21 #26d    Q1 is neither off nor on with SW1 closed: its gate rests 388.235 mV from its source, and its threshold is 400 mV to 1 V
                            net /GATE1, part Q1
                            related: net +3V3, net /LOAD1, part R1, part R2, part SW1
                            Q1 type = P-channel MOSFET (partdb builtin:toshiba/ssm3j35mfv.toml SSM3J35MFV)
                            R1 = 10 kΩ (sch drv-21_gate_near_threshold.kicad_sch)
                            R2 = 75 kΩ (sch drv-21_gate_near_threshold.kicad_sch)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q1 VGS(th) min = 400 mV (SSM3J35MFV p. 2) (partdb builtin:toshiba/ssm3j35mfv.toml SSM3J35MFV)
                            Q1 VGS(th) max = 1 V (SSM3J35MFV p. 2) (partdb builtin:toshiba/ssm3j35mfv.toml SSM3J35MFV)
                            fix: resistor values that leave the gate at its source, or well past the threshold, in every state
                            input in1:6c538789f43c2eba
  warning    DRV-21 #crg    Q2 is neither off nor on with nothing driving its gate: its gate rests 891.892 mV from its source, and its threshold is 500 mV to 1.3 V
                            net /GATE2, part Q2
                            related: net +3V3, net /LOAD2, part R3, part R4
                            Q2 type = P-channel MOSFET (partdb builtin:aos/ao3401a.toml AO3401A)
                            R3 = 10 kΩ (sch drv-21_gate_near_threshold.kicad_sch)
                            R4 = 27 kΩ (sch drv-21_gate_near_threshold.kicad_sch)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q2 VGS(th) min = 500 mV (AO3401A p. 2) (partdb builtin:aos/ao3401a.toml AO3401A)
                            Q2 VGS(th) max = 1.3 V (AO3401A p. 2) (partdb builtin:aos/ao3401a.toml AO3401A)
                            fix: resistor values that leave the gate at its source, or well past the threshold, in every state
                            input in1:3f9d91014056c908
  warning    DRV-21 #hta    Q7 is neither off nor on with SW4 closed: its gate rests 701.575 mV from its source, and its threshold is 600 mV to 1.1 V
                            net /GATE7, part Q7
                            related: net /LOAD7, net /SHUNT7, part R11, part R15, part SW4
                            Q7 type = N-channel MOSFET (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            R11 = 100 kΩ (sch drv-21_gate_near_threshold.kicad_sch)
                            R15 = 27 kΩ (sch drv-21_gate_near_threshold.kicad_sch)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q7 VGS(th) min = 600 mV (SSM3K16FV p. 2) (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            Q7 VGS(th) max = 1.1 V (SSM3K16FV p. 2) (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            fix: resistor values that leave the gate at its source, or well past the threshold, in every state
                            input in1:36c5eb3f57da2fd6
```

### `drv-21_gate_with_diodes`

<div class="berc-sheet" markdown>
![The test schematic drv-21_gate_with_diodes](../../assets/schematics/drv-21_gate_with_diodes.svg#only-light){ width="2116" }
![The test schematic drv-21_gate_with_diodes](../../assets/schematics/drv-21_gate_with_diodes-dark.svg#only-dark){ width="2116" }
</div>

```text
  warning    DRV-21 #v8m    Q1 is neither off nor on with SW1 closed: its gate rests 750 mV from its source, and its threshold is 500 mV to 1.3 V
                            net /GATE1, part Q1
                            related: net +12V, net /OUT1, part D1, part R1, part R2, part SW1
                            Q1 type = P-channel MOSFET (partdb builtin:aos/ao3401a.toml AO3401A)
                            R1 = 10 kΩ (sch drv-21_gate_with_diodes.kicad_sch)
                            R2 = 150 kΩ (sch drv-21_gate_with_diodes.kicad_sch)
                            +12V voltage = 12 V (derived voltage from the net name)
                            Q1 VGS(th) min = 500 mV (AO3401A p. 2) (partdb builtin:aos/ao3401a.toml AO3401A)
                            Q1 VGS(th) max = 1.3 V (AO3401A p. 2) (partdb builtin:aos/ao3401a.toml AO3401A)
                            fix: resistor values that leave the gate at its source, or well past the threshold, in every state
                            input in1:c5a2a6537ca5b6a3
  warning    DRV-21 #f9p    Q2 is neither off nor on with nothing driving its gate: its gate rests 891.892 mV from its source, and its threshold is 600 mV to 1.1 V
                            net /GATE2, part Q2
                            related: net /OUT2, net GND, part D2, part R3, part R4, part R5
                            Q2 type = N-channel MOSFET (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            R3 = 27 kΩ (sch drv-21_gate_with_diodes.kicad_sch)
                            R4 = 10 kΩ (sch drv-21_gate_with_diodes.kicad_sch)
                            R5 = 100 Ω (sch drv-21_gate_with_diodes.kicad_sch)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q2 VGS(th) min = 600 mV (SSM3K16FV p. 2) (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            Q2 VGS(th) max = 1.1 V (SSM3K16FV p. 2) (partdb builtin:toshiba/ssm3k16fv.toml SSM3K16FV)
                            fix: resistor values that leave the gate at its source, or well past the threshold, in every state
                            input in1:e37c1552344172b4
```

<!-- berc:generated-end -->
