# `PAS-37` Coupled inductor and topology do not match

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-6, NET-7, NET-24, CFG-5 |

**Missing:** two inductors in place of a coupled one, and its ratio and coupling, in a SEPIC, Cuk or Zeta converter; flyback controllers with an external switch or an optocoupler.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The converter topology (part data), whether the magnetics are one coupled part or two inductors, its coupling and ratio.

**What it catches.** A SEPIC, Cuk, Zeta or flyback whose datasheet design (or the inductance computed for it) assumes a coupled inductor, fitted with two separate inductors, or the other way round; a coupled inductor whose ratio or coupling is not what the topology needs (1:1 for SEPIC and Zeta, 1:N for a flyback, loose coupling for some SEPIC designs).

**Why it matters.** With close coupling the ripple current is shared and the required inductance per winding halves (Coilcraft: two 22 µH singles become one 11 µH coupled part); fitted with two separate parts of the coupled value, the ripple doubles. A coupled part's saturation rating applies to the sum of both windings' currents and its RMS rating differs for one winding or both.

**Example.** A SEPIC designed with a 10 µH 1:1 coupled inductor rebuilt with two 10 µH single inductors: peak currents beyond the switch limit.

**How to check.** From the regulator's topology and its `required` magnetics, compare with the inductors found on its switching nodes (one part with four pins and a coupling, or two parts), and the coupled part's ratio and coupling.

better_erc (`erc_checks/src/pas/pas_37.rs`) judges flyback converters with their switch inside that measure the output at the primary winding, without an optocoupler. It needs the part data of the converter (`[part.primary_sense]`) and of the transformer (`[part.transformer]`), one transformer at the switching node and one rectified output. One finding names all that does not fit:

- **The turns ratio.** The output is `VREF × RFB / RREF / ratio`, less the drop of the rectifier (`rectifier_drop_min` to `rectifier_drop_max`). It is more than `output_error` away from the voltage of the rail.
- **The primary inductance.** At its lowest peak current the switch must stay on, and then off, for its shortest times. That takes at least `tON(MIN) × VIN(MAX) / ISW(MIN)` and `tOFF(MIN) × ratio × (VOUT + VF) / ISW(MIN)`.
- **The voltage at the switch.** The highest input voltage and the output reflected through the ratio are together above the absolute maximum rating. The spike of the leakage inductance comes on top and is not counted.

A converter with a plain inductor is not reported: some of these parts also work without isolation. The defaults of the three settings are chosen values: no source states them.

**Fix.** The magnetics the design assumes, or the inductance recomputed for what is fitted.

**References.** CC639; CCcpl; LT8304 data sheet, output voltage (p. 10-11), primary inductance requirement (p. 13) and turns ratio (p. 14) ([analog.com](https://www.analog.com/media/en/technical-documentation/data-sheets/8304fa.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-37"]`, or for one run with `--set PAS-37.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-37.rectifier_drop_min` | 0.2 V | the least that the rectifier behind the transformer drops |
| `PAS-37.rectifier_drop_max` | 1 V | the most that the rectifier behind the transformer drops |
| `PAS-37.output_error` | 10 % | how far the output that the turns ratio gives may be from the voltage of the rail |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-37` reports on it.

### `pas-37_flyback_transformer`

<div class="berc-sheet" markdown>
![The test schematic pas-37_flyback_transformer](../../assets/schematics/pas-37_flyback_transformer.svg#only-light){ width="2624" }
![The test schematic pas-37_flyback_transformer](../../assets/schematics/pas-37_flyback_transformer-dark.svg#only-dark){ width="2624" }
</div>

```text
  warning    PAS-37 #b5v    T1 does not suit the flyback converter U1: with a ratio of 6:1, R11 and R12 set +5V_A to about 1.18 V, not 5 V (estimate)
                            part T1, part U1
                            related: net +5V_A, net +48V, part R11, part R12
                            T1 turns ratio = 6:1 (datasheet WE750315125 electrical properties p. 1)
                            T1 primary inductance = 40 µH (datasheet WE750315125 electrical properties p. 1)
                            rectifier drop = 0.2 V to 1 V (assumed PAS-37.rectifier_drop_max)
                            +48V voltage = 48 V (derived voltage from the net name)
                            +5V_A voltage = 5 V (derived voltage from the net name)
                            U1 reference voltage = 1 V (datasheet 8304FA p. 3)
                            U1 lowest peak current = 480 mA (datasheet 8304FA p. 3)
                            U1 switch voltage limit = 150 V (datasheet 8304FA p. 2)
                            U1 shortest on-time = 160 ns (datasheet 8304FA p. 3)
                            U1 shortest off-time = 350 ns (datasheet 8304FA primary inductance requirement p. 13)
                            fix: a transformer with the ratio and the primary inductance that the converter's datasheet computes for this input and output, or a feedback resistor for the ratio of the one fitted
                            input in1:781766ac88a6f013
  warning    PAS-37 #x2k    T2 does not suit the flyback converter U2: its primary winding has 40 µH, and the shortest on and off times of the switch need at least 106 µH; at 72 V on +72V the ratio puts 217 V on the switch, which is rated for 150 V (estimate)
                            part T2, part U2
                            related: net +24V_B, net +72V, part R21, part R22
                            T2 turns ratio = 6:1 (datasheet WE750315125 electrical properties p. 1)
                            T2 primary inductance = 40 µH (datasheet WE750315125 electrical properties p. 1)
                            rectifier drop = 0.2 V to 1 V (assumed PAS-37.rectifier_drop_max)
                            +72V voltage = 72 V (derived voltage from the net name)
                            +24V_B voltage = 24 V (derived voltage from the net name)
                            U2 reference voltage = 1 V (datasheet 8304FA p. 3)
                            U2 lowest peak current = 480 mA (datasheet 8304FA p. 3)
                            U2 switch voltage limit = 150 V (datasheet 8304FA p. 2)
                            U2 shortest on-time = 160 ns (datasheet 8304FA p. 3)
                            U2 shortest off-time = 350 ns (datasheet 8304FA primary inductance requirement p. 13)
                            fix: a transformer with the ratio and the primary inductance that the converter's datasheet computes for this input and output, or a feedback resistor for the ratio of the one fitted
                            input in1:49d654c4977cca02
```

<!-- berc:generated-end -->
