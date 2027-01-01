# `RATE-18` Relay, solenoid or motor beyond its driver or coil rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, CFG-2, NET-10 |

**Missing:** start and stall current unless stated; the voltage lost in the driver of a relay coil.

**Data it needs:** graph, part classes, rails, rail voltages, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** Each net between a load and the one thing that switches it. The load is a relay whose coil resistance is in the [part database](../../part-database.md), or a relay, solenoid or motor on a net with `nets.NET.current` in the project file. A stated current wins. Otherwise the current is the highest voltage of the supply over the lowest coil resistance, summed over the coils on the net. It is compared with the continuous current of the transistor (`switch_current_max`), or with the maximum output current of the IC pin (`current_max`). The transistors of a half bridge are judged one by one, and so are those in one package. The check is quiet on a coil with no data, on a driver with no rating, and where two drivers share the load, those of one package included.

For a driver array, the currents of all its open-drain outputs are added up and compared with the limit for their sum (`io_sink_total`). A load of unknown current is left out, so the sum is the least it can be.

For a relay, the supply across the coil is compared with two figures of the part data. The lowest voltage has to be above the pick-up voltage (`pick_up`) by `pick_up_margin`, 10 % unless the project file says otherwise. The highest voltage must not be above `voltage`: the maximum of the coil or, where the datasheet gives only that, the highest recommended one. The voltage lost in the driver and the higher resistance of a hot coil are not counted. A coil that is held with a reduced duty cycle can have a higher supply on purpose: waive the finding there.

**What it catches.** An inductive or high-current load (relay coil, solenoid, motor) driven by something rated for less: a GPIO driving a relay coil directly, a small BJT below the coil current, a driver channel over its per-channel or package rating. It also catches a relay of the wrong coil voltage, for example a 5 V relay on 3.3 V or on 12 V.

**Why it matters.** The driver overheats or fails, often slowly: a GPIO driving 70 mA works on the bench and fails in the field. A coil below its pick-up voltage switches on some boards and not on others, and a coil above its highest voltage overheats. Motors draw several times their running current at start and stall, and a driver sized for running current fails at the first blocked rotor.

**Example.** A 5 V relay with a 70 Ω coil (about 71 mA) on an MCU pin rated around 20 mA: the pin's output sags, the relay may not pull in, and the MCU's IO structure is stressed. A ULN2003A channel (500 mA peak per output) handles it, but seven channels at 300 mA together exceed what the package can dissipate.

**How to check.** Follow the load back to its driver. Compute the load current from the coil resistance and the supply, or state it in the project file: for a motor, use the current at start or stall. Compare it with the rating of the transistor, the driver channel or the GPIO. Compare the sum of all channels that are on together with the limit of the package. Compare the lowest and the highest voltage of the coil's supply with the relay's pick-up voltage and highest coil voltage.

**Fix.** A transistor or driver rated for the current (with a freewheeling diode for inductive loads), parallel channels where the driver allows, or a load that draws less. For the voltage: a relay with the coil voltage of the supply.

**References.** ECSS-Q-ST-30-11C Rev.2, 6.25.1 h and i (coil voltage against the pick-up voltage with a margin of 10 %, and against the maximum); TI ULN200x datasheet (SLRS027T): 500 mA per output, package dissipation ([ti.com/lit/ds/symlink/uln2003a](https://www.ti.com/lit/ds/symlink/uln2003a.pdf)); AoE3 chapter 2 (BJT switches with inductive loads).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-18"]`, or for one run with `--set RATE-18.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-18.pick_up_margin` | 0.1 | how far a relay coil's voltage has to be above its pick-up voltage, as a fraction |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-18` reports on it.

### `rate-18_array_total`

<div class="berc-sheet" markdown>
![The test schematic rate-18_array_total](../../assets/schematics/rate-18_array_total.svg#only-light){ width="2613" }
![The test schematic rate-18_array_total](../../assets/schematics/rate-18_array_total-dark.svg#only-dark){ width="2613" }
</div>

```text
  warning    RATE-18 #pj0   U1 (ULN2003ADR) sinks 2.8 A with M1, M2, M3, M4, M5, M6 and M7 on at once, and all its outputs together may sink 2.5 A
                            part U1
                            related: net /M1_LOW, net /M2_LOW, net /M3_LOW, net /M4_LOW, net /M5_LOW, net /M6_LOW, net /M7_LOW, part M1, part M2, part M3, part M4, part M5, part M6, part M7
                            /M1_LOW current = 400 mA (project rate-18_array_total.berc.toml nets."/M1_LOW".current)
                            /M2_LOW current = 400 mA (project rate-18_array_total.berc.toml nets."/M2_LOW".current)
                            /M3_LOW current = 400 mA (project rate-18_array_total.berc.toml nets."/M3_LOW".current)
                            /M4_LOW current = 400 mA (project rate-18_array_total.berc.toml nets."/M4_LOW".current)
                            /M5_LOW current = 400 mA (project rate-18_array_total.berc.toml nets."/M5_LOW".current)
                            /M6_LOW current = 400 mA (project rate-18_array_total.berc.toml nets."/M6_LOW".current)
                            /M7_LOW current = 400 mA (project rate-18_array_total.berc.toml nets."/M7_LOW".current)
                            U1 highest total current = 2.5 A (SLRS027T section 5.1 p. 4, total emitter-terminal current) (partdb builtin:ti/uln2003a.toml ULN2003A)
                            fix: fewer loads on the driver, or a second driver; waive it if the firmware never turns all of them on at once
                            input in1:d9adf30203145e70
```

### `rate-18_coil_voltage`

<div class="berc-sheet" markdown>
![The test schematic rate-18_coil_voltage](../../assets/schematics/rate-18_coil_voltage.svg#only-light){ width="2605" }
![The test schematic rate-18_coil_voltage](../../assets/schematics/rate-18_coil_voltage-dark.svg#only-dark){ width="2605" }
</div>

```text
  warning    RATE-18 #v9k   K2 (EE2-5NU-L) gets up to 12 V from +12V, above the 5.25 V that its datasheet gives for the coil
                            net +12V, part K2
                            +12V voltage = 12 V (derived voltage from the net name)
                            K2 highest coil voltage = 5.25 V (R7002 recommended relay drive conditions p. 10, nominal voltage +5 %) (partdb builtin:kemet/ec2-ee2.toml EC2/EE2 5 V, non-latching)
                            fix: a relay with a higher coil voltage, or a lower supply for the coil
                            input in1:a020e3e74b0836d9
  warning    RATE-18 #yfa   K1 (EE2-5NU-L) gets 3.3 V from +3V3, below the 4.12 V it takes to pull in for certain (3.75 V with a margin of 10 %)
                            net +3V3, part K1
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            K1 pick-up voltage = 3.75 V (R7002 non-latch coil specifications p. 9, 20 °C) (partdb builtin:kemet/ec2-ee2.toml EC2/EE2 5 V, non-latching)
                            margin = 10 % (derived RATE-18 default)
                            fix: a relay with a lower coil voltage, or a higher supply for the coil
                            input in1:491231a6bb790294
  warning    RATE-18 #sa9   K6 (EE2-12NU-L) gets up to 14 V from +BATT, above the 12.6 V that its datasheet gives for the coil
                            net +BATT, part K6
                            +BATT voltage = 14 V (project rate-18_coil_voltage.berc.toml nets."+BATT".voltage)
                            K6 highest coil voltage = 12.6 V (R7002 recommended relay drive conditions p. 10, nominal voltage +5 %) (partdb builtin:kemet/ec2-ee2.toml EC2/EE2 12 V, non-latching)
                            fix: a relay with a higher coil voltage, or a lower supply for the coil
                            input in1:56823874861a5df9
```

### `rate-18_dual_transistors`

<div class="berc-sheet" markdown>
![The test schematic rate-18_dual_transistors](../../assets/schematics/rate-18_dual_transistors.svg#only-light){ width="2219" }
![The test schematic rate-18_dual_transistors](../../assets/schematics/rate-18_dual_transistors-dark.svg#only-dark){ width="2219" }
</div>

```text
  warning    RATE-18 #fc7   M1 draws the 400 mA of /M1_LOW through Q1 (NX3020NAKS,115), which is rated for 180 mA
                            part M1, part Q1
                            related: net /M1_LOW
                            /M1_LOW current = 400 mA (project rate-18_dual_transistors.berc.toml nets."/M1_LOW".current)
                            Q1 (NX3020NAKS,115) rated current = 180 mA (NX3020NAKS p. 3) (partdb builtin:nexperia/nx3020naks.toml NX3020NAKS)
                            fix: a transistor or driver channel rated for the current, with a freewheeling diode for the coil
                            input in1:9b6a22ba2d19241a
```

### `rate-18_load_current`

<div class="berc-sheet" markdown>
![The test schematic rate-18_load_current](../../assets/schematics/rate-18_load_current.svg#only-light){ width="2794" }
![The test schematic rate-18_load_current](../../assets/schematics/rate-18_load_current-dark.svg#only-dark){ width="2794" }
</div>

```text
  warning    RATE-18 #0fb   K1 draws up to 31.2 mA from +5V through U1.3 (PA0), which is rated for 20 mA
                            part K1, pin U1.3
                            related: net +5V, net /K1_LOW
                            +5V voltage = 5 V (derived voltage from the net name)
                            K1 coil resistance = 160.2 Ω (R7002 non-latch coil specifications p. 9, 20 °C, ±10 %) (partdb builtin:kemet/ec2-ee2.toml EC2/EE2 5 V, non-latching)
                            U1.3 (PA0) rated current = 20 mA (partdb builtin:st/stm32g474.toml STM32G474)
                            fix: a transistor or driver channel rated for the current, with a freewheeling diode for the coil
                            input in1:b05c8468f4403f7b
  warning    RATE-18 #8dn   M1 draws the 1.2 A of /M1_LOW through Q2 (MMBT3904LT1G), which is rated for 200 mA
                            part M1, part Q2
                            related: net /M1_LOW
                            /M1_LOW current = 1.2 A (project rate-18_load_current.berc.toml nets."/M1_LOW".current)
                            Q2 (MMBT3904LT1G) rated current = 200 mA (MMBT3904LT1 maximum ratings p. 1) (partdb builtin:onsemi/mmbt3904l.toml MMBT3904L)
                            fix: a transistor or driver channel rated for the current, with a freewheeling diode for the coil
                            input in1:9d96b03694f5889c
  warning    RATE-18 #3fk   M3 draws the 700 mA of /M3_LOW through U2.16 (1C), which is rated for 500 mA
                            part M3, pin U2.16
                            related: net /M3_LOW
                            /M3_LOW current = 700 mA (project rate-18_load_current.berc.toml nets."/M3_LOW".current)
                            U2.16 (1C) rated current = 500 mA (partdb builtin:ti/uln2003a.toml ULN2003A)
                            fix: a transistor or driver channel rated for the current, with a freewheeling diode for the coil
                            input in1:bf7137349597fee8
```

<!-- berc:generated-end -->
