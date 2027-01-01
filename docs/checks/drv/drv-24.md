# `DRV-24` Motor energy with no way out of the supply

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-5, NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following. **Folds in:** [`DRV-14`](drv-14.md).

<!-- berc:facts-end -->

**Looks at.** The supply of each bridge that drives a motor or a coil both ways, or that leads to a connector: two transistors between the supply and ground, or an IC that its symbol describes as a motor driver or a bridge, but not as a converter, a regulator or an amplifier.

**What it catches.** A supply that takes no energy back. All its sources sit behind a diode, an ideal diode or a converter, and nothing on it takes the energy: no TVS or zener to ground, and no brake resistor with a transistor.

**Why it matters.** A motor that is braked is a generator, and the bridge works as a step-up converter that returns the energy of the turning mass to the supply. A battery or a supply on the same net takes it. Behind a diode only the capacitors can, and their voltage rises until the energy is stored: V = √(V₀² + 2E/C). The transistors of the bridge and every other part on the supply see that voltage.

**Example.** A 24 V motor bridge behind a reverse-polarity diode has 1000 µF. When the motor is stopped quickly, 2 J come back. They charge the capacitor to 68 V, and the 55 V transistors break down.

**How to check.** The way goes from the bridge back to its sources, through fuses, ferrites, inductors, and resistors up to 1 Ω. A connector, a battery or a load switch on the supply ends it: the energy may leave there, and nothing is reported. A clamp on the supply, or a resistor of up to `chopper_ohms` (100 Ω, a chosen value) that a transistor switches to ground, ends it too. Whether either is strong enough is not checked.

The energy is not in the schematic, so without more data each such supply is a candidate. State it in the project file as `braking_energy` of the supply's net, in joules: ½·J·ω² of everything that turns, or ½·L·I² of a coil. The check then compares the voltage that the capacitors reach with the lowest absolute maximum of the ICs on the supply and the transistors of the bridge. Behind diodes a higher voltage is a warning. Behind a converter it stays a candidate, because some converters take current back. A lower voltage is not reported.

**Fix.** A brake resistor that a transistor switches on above the supply voltage, a TVS that is rated for the energy, more bulk capacitance, or a supply that takes current back.

**References.** KiCad Schematic Review, motor control checklist ("Regeneration/braking energy must have a path: bus capacitance, brake chopper, supply absorption, or explicit overvoltage shutdown").

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-24"]`, or for one run with `--set DRV-24.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-24.chopper_ohms` | 100 Ω | the largest resistor that counts as a brake resistor when a transistor switches it across the supply |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-24` reports on it.

### `drv-24_braking_energy`

```text
  warning    DRV-24 #013    2 J of the stopping load M4 charge 1 mF of capacitors on +24V_D to 67.6 V, and Q2 stands 55 V: +24V_D is fed through D2, which takes no current back
                            net +24V_D
                            related: part C5, part D2, part M4, part Q2, part Q3
                            braking energy = 2 J (project drv-24_braking_energy.berc.toml nets."+24V_D".braking_energy)
                            Q2 absolute maximum = 55 V (IRLZ44N p. 2) (partdb builtin:infineon/irlz44n.toml IRLZ44N)
                            fix: a brake resistor that a transistor switches on above the supply voltage, a TVS for the energy, enough bulk capacitance, or a supply that takes current back
                            input in1:f5996d436776360f
  warning    DRV-24 #8br    +12V_C feeds the bridge of U5 through U4, which may take no current back: when the load on J2 stops, its energy goes into 220 µF of capacitors on +12V_C and raises the voltage
                            net +12V_C
                            related: part C4, part J2, part U4, part U5
                            fix: a brake resistor that a transistor switches on above the supply voltage, a TVS for the energy, enough bulk capacitance, or a supply that takes current back
                            input in1:9f8dbe86cff35b3d
  warning    DRV-24 #d48    +24V_A feeds the bridge of U1 through D1, which takes no current back: when the load M1 stops, its energy goes into 470 µF of capacitors on +24V_A and raises the voltage
                            net +24V_A
                            related: part C1, part D1, part M1, part U1
                            fix: a brake resistor that a transistor switches on above the supply voltage, a TVS for the energy, enough bulk capacitance, or a supply that takes current back
                            input in1:3bc90b7b8adbccbe
  warning    DRV-24 #358    +24V_B feeds the bridge of U3 through Q1, which takes no current back: when the load M2 stops, its energy goes into 470 µF of capacitors on +24V_B and raises the voltage
                            net +24V_B
                            related: part C3, part M2, part Q1, part U3
                            fix: a brake resistor that a transistor switches on above the supply voltage, a TVS for the energy, enough bulk capacitance, or a supply that takes current back
                            input in1:8341ac7f9c01b5c7
```

<!-- berc:generated-end -->
