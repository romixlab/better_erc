# `LAY-25` Hot part next to a sensitive one

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, RPT-2, NET-7 |

**Missing:** the switching losses of converters, and the transistors of a converter with its switches outside; converters whose part data give no switch resistance; thermistors; slots, airflow, board edges.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, layout, board positions, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The regulators, series resistors, series diodes and MOSFETs whose current follows from the project file, and the distance from each to the crystals, oscillators, voltage references, ADCs, temperature sensors and aluminium electrolytic capacitors on the board.

**What it catches.** Parts that dissipate noticeable power (regulators, power resistors, FETs, LED drivers) placed next to parts whose accuracy depends on temperature: crystals and oscillators, voltage references, ADC front ends, temperature sensors. The same next to aluminium electrolytic capacitors, which dry out faster when warm.

**Why it matters.** Heat spreads through the board's copper. A temperature sensor next to an LDO measures the LDO; a reference next to a power resistor drifts with the load; a crystal's frequency shifts with its temperature. Errors like these show up as "the reading depends on what the board is doing". The liquid in an aluminium electrolytic capacitor is lost faster in the heat: its expected life halves with each 10 °C (WE-SN008), and Nippon Chemi-Con asks to keep heat sources away from it.

**Example.** A TMP117 (±0.1 °C sensor) placed 3 mm from an LDO dissipating 0.3 W: the sensor reads the LDO's temperature rise. The TMP117 datasheet warns that even the I2C pull-up resistor can be a heat source and asks for some distance between it and the sensor.

**How to check.** Give the nets their current under `[nets]` in the project file. A linear regulator then turns (Vin − Vout) · I into heat, a resistor in series with a supply I² · R, and a diode there Vf · I, with the forward voltage of the [part data](../../part-database.md).

A MOSFET in series with a supply, or one that alone switches a load to ground, turns I² · R into heat. R is the lowest on-resistance that its datasheet guarantees at any gate voltage, as the gate voltage is not looked at. A buck or boost converter with its switches inside turns at least I² · (D · R1 + (1 − D) · R2) into heat. R1 (`switch_ohms_high`) is its switch at the higher voltage, R2 (`switch_ohms_low`) the one to ground, D the lower voltage over the higher one, and I the inductor current. The losses at the switching edges come on top and are not counted, so a finding on a converter is on the safe side and a missing one proves nothing. A converter without these figures in the part data is not judged. The heat of all outputs of one part is added up, and the phases that make one output together share its current.

The board is taken as a large sheet whose copper (`copper`, all layers together) spreads the heat evenly and whose two faces give it to still air, with the figures of AN-2020: 71.4 °C/W for a square of 35 µm copper, and 1 mW/°C for each cm² of a face. At a distance r from the part the board is then P · θ / 2π · K0(r · √(2 · h · θ)) warmer: with 70 µm of copper about 12 °C for each watt at 5 mm and 5 °C at 20 mm. A temperature sensor that gets more than `sensor_rise`, an aluminium electrolytic capacitor that gets more than `capacitor_rise`, or another sensitive part that gets more than `rise`, is reported with the hot part. References, ADCs and sensors are known by the description of the part or its symbol, electrolytics by the technology that a field, the part data or the order code gives. Polymer capacitors are left out, as they have no liquid that dries. The estimate knows no slots, gaps in the pours, airflow or board edges. The transistors of a converter with its switches outside need a look by eye, and so do thermistors, which often sit at a hot part on purpose. The 5 °C of `rise` and the 1 °C of `sensor_rise` are chosen values; the 10 °C of `capacitor_rise` are the step that halves the life.

**Fix.** Move the sensitive part away, cut the copper between them (a slot or a thermal gap in the pour), or move the hot part to the far side of the board.

**References.** TI AN-2020 (SNVA419C), *Thermal Design By Insight, Not Hindsight*, Table 1 ([ti.com/lit/an/snva419c](https://www.ti.com/lit/an/snva419c/snva419c.pdf)); WE-SN008 (Würth Elektronik SN008, *Expected Lifetime of Aluminum Electrolytic and Aluminum Polymer Capacitor*, equation 2, [we-online.com](https://www.we-online.com/components/media/o173043v410%20SN008a%20EN.pdf)); Nippon Chemi-Con CAT. No. E1001A, *Precautions and Guidelines (Aluminum Electrolytic Capacitors)*, p. 2 ([chemi-con.co.jp](https://www.chemi-con.co.jp/products/relatedfiles/capacitor/catalog/al-precaution-e.pdf)); TMP117 datasheet (SNOSD82D) §10.1 "Layout Guidelines" ([ti.com/lit/ds/symlink/tmp117](https://www.ti.com/lit/ds/symlink/tmp117.pdf)); TI SPRA953, *Semiconductor and IC Package Thermal Metrics*, Rev. D, §1 (RθJA depends mostly on the PCB, Table 1-1) ([ti.com/lit/an/spra953](https://www.ti.com/lit/an/spra953/spra953.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-25"]`, or for one run with `--set LAY-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-25.rise` | 5 °C | how much a hot part may warm the board at an oscillator, a crystal, a reference or an ADC |
| `LAY-25.sensor_rise` | 1 °C | how much a hot part may warm the board at a temperature sensor |
| `LAY-25.capacitor_rise` | 10 °C | how much a hot part may warm the board at an aluminium electrolytic capacitor, whose life halves with each 10 °C |
| `LAY-25.copper` | 70 µm | the thickness of all copper that spreads the heat, together: two full layers of 35 µm |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-25` reports on it.

### `lay-25_hot_diode`

<div class="berc-sheet" markdown>
![The test schematic lay-25_hot_diode](../../assets/schematics/lay-25_hot_diode.svg#only-light){ width="1743" }
![The test schematic lay-25_hot_diode](../../assets/schematics/lay-25_hot_diode-dark.svg#only-dark){ width="1743" }
</div>

```text
  suggestion LAY-25 #75a    D1 turns up to 658 mW into heat at the 1.4 A of /+5V and warms the board at the temperature sensor U2, 6 mm away, by about 7.3 °C (estimate)
                            part D1
                            related: net /+5V, part U2
                            positions = middle to middle (pcb lay-25_hot_diode.kicad_pcb)
                            copper that spreads the heat = 70 µm (assumed LAY-25.copper)
                            D1 forward voltage = 470 mV (datasheet CUS15S40 section 5 p. 2, 1.5 A, 25 °C)
                            sensor_rise = at most 1 °C (derived LAY-25 default)
                            /+5V current = 1.4 A (project lay-25_hot_diode.berc.toml nets."/+5V".current)
                            fix: more distance, a slot or a gap in the pours between them, or less heat: a diode with a lower forward voltage
                            input in1:c0c8b3a3c5f3054b
```

### `lay-25_hot_neighbours`

<div class="berc-sheet" markdown>
![The test schematic lay-25_hot_neighbours](../../assets/schematics/lay-25_hot_neighbours.svg#only-light){ width="1946" }
![The test schematic lay-25_hot_neighbours](../../assets/schematics/lay-25_hot_neighbours-dark.svg#only-dark){ width="1946" }
</div>

```text
  suggestion LAY-25 #26a    U1 turns up to 850 mW into heat at the 500 mA of /+3V3_A and warms the board at the temperature sensor U2, 6 mm away, by about 9.5 °C and the crystal Y1, 6 mm away, by about 9.5 °C (estimate)
                            part U1
                            related: net /+3V3_A, part U2, part Y1
                            positions = middle to middle (pcb lay-25_hot_neighbours.kicad_pcb)
                            copper that spreads the heat = 70 µm (assumed LAY-25.copper)
                            /+5V voltage = 5 V (derived voltage from the net name)
                            /+3V3_A voltage = 3.3 V (partdb builtin:diodes/ap2112.toml AP2112)
                            rise = at most 5 °C (derived LAY-25 default)
                            sensor_rise = at most 1 °C (derived LAY-25 default)
                            /+3V3_A current = 500 mA (project lay-25_hot_neighbours.berc.toml nets."/+3V3_A".current)
                            fix: more distance, a slot or a gap in the pours between them, or less heat: a switching regulator, a lower input voltage
                            input in1:b9d448e359ad7973
```

### `lay-25_hot_switches`

<div class="berc-sheet" markdown>
![The test schematic lay-25_hot_switches](../../assets/schematics/lay-25_hot_switches.svg#only-light){ width="4295" }
![The test schematic lay-25_hot_switches](../../assets/schematics/lay-25_hot_switches-dark.svg#only-dark){ width="4295" }
</div>

```text
  suggestion LAY-25 #d5z    Q1 turns up to 800 mW into heat at the 4 A of /+3V3_SWA and warms the board at the crystal Y1, 6 mm away, by about 8.9 °C (estimate)
                            part Q1
                            related: net /+3V3_SWA, part Y1
                            positions = middle to middle (pcb lay-25_hot_switches.kicad_pcb)
                            copper that spreads the heat = 70 µm (assumed LAY-25.copper)
                            Q1 on-resistance = 50 mΩ (datasheet AO3401A p. 2)
                            rise = at most 5 °C (derived LAY-25 default)
                            /+3V3_SWA current = 4 A (project lay-25_hot_switches.berc.toml nets."/+3V3_SWA".current)
                            fix: more distance, a slot or a gap in the pours between them, or less heat: a MOSFET with a lower on-resistance
                            input in1:fb1cf00768d53a2b
  suggestion LAY-25 #qex    Q3 turns up to 662 mW into heat at the 5 A of /LOAD and warms the board at the crystal Y3, 6 mm away, by about 7.4 °C (estimate)
                            part Q3
                            related: net /LOAD, part Y3
                            positions = middle to middle (pcb lay-25_hot_switches.kicad_pcb)
                            copper that spreads the heat = 70 µm (assumed LAY-25.copper)
                            Q3 on-resistance = 26.5 mΩ (datasheet AO3400A p. 2)
                            rise = at most 5 °C (derived LAY-25 default)
                            /LOAD current = 5 A (project lay-25_hot_switches.berc.toml nets."/LOAD".current)
                            fix: more distance, a slot or a gap in the pours between them, or less heat: a MOSFET with a lower on-resistance
                            input in1:ed527ab6827b61c5
  suggestion LAY-25 #brv    U1 turns at least 1.06 W into heat at the 6 A of /+5V and warms the board at the electrolytic capacitor C2, 6 mm away, by about 11.8 °C (estimate)
                            part U1
                            related: net /+5V, part C2
                            positions = middle to middle (pcb lay-25_hot_switches.kicad_pcb)
                            copper that spreads the heat = 70 µm (assumed LAY-25.copper)
                            /+12V voltage = 12 V (derived voltage from the net name)
                            /+5V voltage = 5 V (derived voltage from the net name)
                            U1 high-side switch = 41 mΩ (datasheet SNVSB70F table 8.5 p. 7)
                            U1 switch to ground = 21 mΩ (datasheet SNVSB70F table 8.5 p. 7)
                            capacitor_rise = at most 10 °C (derived LAY-25 default)
                            /+5V current = 6 A (project lay-25_hot_switches.berc.toml nets."/+5V".current)
                            fix: more distance, a slot or a gap in the pours between them, or less heat: a converter with less resistance in its switches
                            input in1:ab59d3037523107a
```

### `lay-25_two_outputs`

<div class="berc-sheet" markdown>
![The test schematic lay-25_two_outputs](../../assets/schematics/lay-25_two_outputs.svg#only-light){ width="1831" }
![The test schematic lay-25_two_outputs](../../assets/schematics/lay-25_two_outputs-dark.svg#only-dark){ width="1831" }
</div>

```text
  suggestion LAY-25 #j6n    U1 turns up to 102 mW into heat at the 30 mA of /+3V3 and 16 mA of /+1V8 and warms the board at the temperature sensor U2, 6 mm away, by about 1.1 °C (estimate)
                            part U1
                            related: net /+1V8, net /+3V3, part U2
                            positions = middle to middle (pcb lay-25_two_outputs.kicad_pcb)
                            copper that spreads the heat = 70 µm (assumed LAY-25.copper)
                            /+5V voltage = 5 V (derived voltage from the net name)
                            /+3V3 voltage = 3.3 V (derived voltage from the net name)
                            /+1V8 voltage = 1.8 V (derived voltage from the net name)
                            sensor_rise = at most 1 °C (derived LAY-25 default)
                            /+3V3 current = 30 mA (project lay-25_two_outputs.berc.toml nets."/+3V3".current)
                            /+1V8 current = 16 mA (project lay-25_two_outputs.berc.toml nets."/+1V8".current)
                            fix: more distance, a slot or a gap in the pours between them, or less heat: a switching regulator, a lower input voltage
                            input in1:ea83abb06b48709f
```

<!-- berc:generated-end -->
