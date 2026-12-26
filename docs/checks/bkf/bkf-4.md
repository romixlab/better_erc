# `BKF-4` Backfeed through the MOSFETs of a DC-DC converter

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-5 |

**Missing:** an outside supply on a connector of a rail the board makes; an input that falls while the converter still switches. A load switch that stays closed while its input loses its source is reported as an estimate, unless a pin drives its enable: no key of a circuit says that a chip opens its switch at a reverse voltage. A load switch or MOSFET array with a circuit (NET-33) is judged by the diode of its circuit, in each state by itself.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states, part data.

<!-- berc:facts-end -->

**Looks at.** The power states of the board, the buck converters, load switches and MOSFETs between two rails, what else is on the rail in front of them, and `reverse_blocked` in the [part data](../../part-database.md).

**What it catches.** A synchronous converter whose output can be held up by another source (a battery, a second supply ORed in, a large capacitor) while its input is off or falling. Also a power-path MOSFET with source and drain swapped, which lets the external supply into the battery or the second input.

**Why it matters.** The high-side FET's body diode connects the output to the input: a buck with a live output and a dead input powers its own input rail, and everything else on that rail, through the diode. With the controller still switching as VIN falls, the converter can also run backwards (current flows from output to input through the low-side FET) and the reverse current can destroy the low-side FET.

**Example.** A 12 V → 5 V synchronous buck whose 5 V output is joined straight to a USB 5 V input, with no diode or switch between them. Unplug the 12 V supply with USB connected, and the 12 V rail, with every load on it, rises to about 4.3 V through the buck's high-side body diode.

**How to check.** Look for a power state in which the rail behind a part is on from another source while the rail in front is off, because a connector is absent or a switch is off. Four kinds of path pass current back then:

- a buck converter, through its inductor and the body diode of its high-side switch. The finding is an estimate unless the part data says so.
- a load switch whose [circuit](../../part-circuits.md) has a diode from the output to the input, or whose part data says that it does not block reverse current. The circuit is asked in each power state by itself, so a diode that is there only while the switch is off counts only then. If it is not known whether the diode conducts, the finding is an estimate.
- a MOSFET between two rails with its body diode towards the rail that is off.
- a load switch that stays closed when its input loses its source. It then holds its own input up from the output, even if it blocks reverse current while it is off. Its enable is tied to a rail or a ground, so nothing opens it. The finding is an estimate, because a circuit does not say whether the chip opens the switch at a reverse voltage. Read that in the datasheet.

If a pin of another part drives the enable, a closed switch is not reported: the pin can open it, and the design decides when. Check that it does so when the input goes away.

A power-path MOSFET is judged on its own. It is a P-channel MOSFET between a battery or another power input ([`PIN-12`](../pin/pin-12.md)) and the load, and an external supply on its gate (straight or through one resistor) turns it off. Its body diode must lead from the battery to the load. When it leads from the rail of the external supply to the battery or the other input, it carries current with the MOSFET off, and that is the only finding on this MOSFET. A MOSFET that logic switches is in [`DRV-11`](../drv/drv-11.md), and one between two rails of known voltage with more than a diode drop across it in [`SHORT-9`](../short/short-9.md).

A boost or a four-switch buck-boost converter has a body diode the other way round at its output and is not reported. Nothing is reported either when only the part itself and capacitors are on the rail in front.

Not seen: a connector on a rail that the board makes, which counts as an outlet (a USB port joined straight to such a rail is in [`BKF-11`](bkf-11.md)); an input that falls while the converter still switches; a power path with N-channel MOSFETs, or with a gate that a transistor or a controller drives.

**Fix.** Swap source and drain of a power-path MOSFET that is the wrong way round. For the others: an ideal diode or a diode on the shared output, a converter with reverse-current blocking, or an input UVLO (EN divider) set above the output voltage so the converter stops before VIN falls to VOUT.

**References.** SLUA962 §2 "Reverse Current Forming Mechanism", §3 "Low-side MOSFET Failure Mechanism", §4 "Solutions" (input UVLO above VOUT); SLVAE57 §8 "ORing Power Supplies with Ideal Diode Controllers".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-4` reports on it.

### `bkf-4_live_output`

<div class="berc-sheet" markdown>
![The test schematic bkf-4_live_output](../../assets/schematics/bkf-4_live_output.svg#only-light){ width="2640" }
![The test schematic bkf-4_live_output](../../assets/schematics/bkf-4_live_output-dark.svg#only-dark){ width="2640" }
</div>

```text
  error      BKF-4 #3ap     +12V is off when J1 is absent, while +5V is on: +5V feeds +12V through the inductor and the high-side switch of U1, and with it J1 (estimate)
                            net +5V, net +12V, part U1
                            related: part J1
                            +12V off while +5V is on = without_j1 (derived power state `without_j1`)
                            path = the inductor and the high-side switch of U1 (assumed the high-side switch of a buck converter has a body diode)
                            fix: an ideal diode or a Schottky diode in series with the output, a switch of two MOSFETs back to back, or a part that blocks reverse current
                            input in1:e8d3e677eabca2de
  error      BKF-4 #emv     +3V3_IN is off when J3 is absent, while +3V3_SW is on: +3V3_SW feeds +3V3_IN through the body diode of Q1, and with it J3 and U3
                            net +3V3_IN, net +3V3_SW, part Q1
                            related: part J3, part U3
                            +3V3_IN off while +3V3_SW is on = without_j3 (derived power state `without_j3`)
                            path = the body diode of Q1 (derived the direction of the MOSFET)
                            fix: an ideal diode or a Schottky diode in series with the output, a switch of two MOSFETs back to back, or a part that blocks reverse current
                            input in1:e5adba2b56746cdb
```

### `bkf-4_swapped_input`

<div class="berc-sheet" markdown>
![The test schematic bkf-4_swapped_input](../../assets/schematics/bkf-4_swapped_input.svg#only-light){ width="1860" }
![The test schematic bkf-4_swapped_input](../../assets/schematics/bkf-4_swapped_input-dark.svg#only-dark){ width="1860" }
</div>

```text
  error      BKF-4 #bjh     J1 (+5V_J) turns Q2 off, but still drives current from +VSYS_P into BT1 (+VBAT_P) through its body diode: source and drain are swapped
                            net +VBAT_P, net +VSYS_P, part Q2
                            related: net +5V_J, part BT1, part J1
                            path = the body diode of Q2 (derived the direction of the MOSFET)
                            fix: swap source and drain: the drain to the battery or input, the source to the load
  error      BKF-4 #bfd     J1 (+5V_J) turns Q1 off, but still drives current from +VSYS_B into J2 (+VIN_B) through its body diode: source and drain are swapped
                            net +VIN_B, net +VSYS_B, part Q1
                            related: net +5V_J, part J1, part J2
                            path = the body diode of Q1 (derived the direction of the MOSFET)
                            fix: swap source and drain: the drain to the battery or input, the source to the load
```

<!-- berc:generated-end -->
