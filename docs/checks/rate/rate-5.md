# `RATE-5` MOSFET dissipation too high

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on CFG-2, CFG-5, RPT-4 |

**Missing:** switching losses without a stated `edge_time` (from the gate charge and the gate resistor) and those of a converter's MOSFETs, parallel FETs on the high side, parallel FETs of different part numbers, gates with an unknown state.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The stated current through a MOSFET that switches a supply or a load to ground, its gate voltage when on, its on-resistance at that drive, its thermal resistance and its highest junction temperature.

**What it catches.** A MOSFET whose estimated dissipation (conduction I²·Rds(on), plus switching losses in a converter) raises its junction above the rated temperature with its package and copper.

**Why it matters.** Rds(on) is quoted at 10 V gate drive and 25 °C; at 3.3 V drive and a hot junction it can be several times higher, and dissipation rises with it. A small SOT-23 FET that switches 2 A "easily" on the datasheet's front page runs at well above 100 °C on a real board. The FET then fails, or its Rds(on) runs away.

**Example.** An SOT-23 load switch with 50 mΩ at 4.5 V gate drive carrying 2 A: 0.2 W, and with Rds(on) rising about 1.5× at a hot junction, 0.3 W; at a junction-to-ambient resistance around 200 °C/W (typical for SOT-23 on modest copper, compare SPRA953) that is 60 °C above ambient.

**How to check.** The current is `current` under `[nets.NET]` in the project file: of the rail behind a high-side switch, or of the drain net of a low-side one. The gate voltage comes from the pins and resistors that drive the gate. The on-resistance is the datasheet's maximum at the highest gate voltage it is specified for that the drive reaches, times `hot_ohms` (1.5) for a hot junction. The AO3400A, for one, goes from 26.5 mΩ at 25 °C to 38 mΩ at 125 °C, a factor of 1.43 at the maximum and 1.56 at the typical value.

I²·R times the thermal resistance from junction to ambient, on top of the hottest `ambient` of the project (25 °C when none is stated, a chosen value), must not exceed the highest junction temperature. The thermal resistance holds for the datasheet's board, often a square inch of copper, so a small footprint gets hotter than this says.

The MOSFETs of one package heat each other. On the high side of such a package only the current stated for the load of each MOSFET counts, not that of their common supply. When two of them carry a stated current, their heat is added up, both taken as on at the same time, and the sum is multiplied by the package's thermal resistance. When the current or the gate voltage of one is not known, its heat is left out and the finding says so.

MOSFETs of one part number in parallel from one net to ground, with one gate net, are taken to share the current evenly. The hottest of them carries at least that much, so a finding holds however they really share it. MOSFETs of different part numbers or with different gate nets are not judged.

Switching losses count only when the project states both numbers they need: `speed` of the gate net, and `edge_time`, how long voltage and current overlap at each edge, which depends on the gate charge and the gate resistor. They are V·I·t·f, a triangle at the turn-on and one at the turn-off, for a MOSFET to ground whose drain has a diode to the supply of the load. A load without that diode is taken as resistive, which loses a third of this, and its switching losses are left out.

A converter's MOSFETs are left out. The check says nothing about a gate whose level is not fully known, about two MOSFETs of one package in parallel or back to back on the high side, or about a MOSFET without these figures in the part database.

**Fix.** A FET with lower Rds(on) at the actual gate drive, more gate drive, a larger package or more copper.

**References.** SPRA953 §1 (RθJA depends strongly on the PCB); SLVA477 §2 (peak switch current in a buck converter); AO3400A datasheet, electrical characteristics (RDS(ON) at TJ = 125 °C); AoE3 chapter 3 (FET switches) and chapter 9.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-5"]`, or for one run with `--set RATE-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-5.ambient` | 25 °C | the ambient temperature when the project file states none |
| `RATE-5.hot_ohms` | 1.5 | the on-resistance of a MOSFET with a hot junction over the one at 25 °C |
| `RATE-5.edge_time` | 0 s | how long voltage and current overlap at each turn-on and each turn-off of a MOSFET whose gate net has a `speed` in the project file; 0 leaves its switching losses out |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-5` reports on it.

### `rate-5_mosfet_heat`

<div class="berc-sheet" markdown>
![The test schematic rate-5_mosfet_heat](../../assets/schematics/rate-5_mosfet_heat.svg#only-light){ width="2759" }
![The test schematic rate-5_mosfet_heat](../../assets/schematics/rate-5_mosfet_heat-dark.svg#only-dark){ width="2759" }
</div>

```text
  warning    RATE-5 #6n0    Q1 (AO3401A) carries the 3 A of +5V_A with 5 V at its gate (up to 60 mΩ): 1.5 times that resistance when hot turns this into 810 mW, and at 60 °C ambient that puts its junction at about 161 °C, above the 150 °C it may reach (estimate)
                            net /GATE1, part Q1
                            related: net +5V, net +5V_A, pin U1.3
                            Q1 type = P-channel MOSFET (partdb builtin:aos/ao3401a.toml AO3401A)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            Q1 on-resistance from 4.5 V at /GATE1 = 60 mΩ (datasheet AO3401A p. 2)
                            +5V_A current = 3 A (project rate-5_mosfet_heat.berc.toml nets."+5V_A".current)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q1 thermal resistance = 125 °C/W (datasheet AO3401A p. 1, SOT-23, steady state, 1 in² of 2 oz copper)
                            Q1 highest junction temperature = 150 °C (datasheet AO3401A p. 1)
                            ambient = 60 °C (project rate-5_mosfet_heat.berc.toml intent.ambient)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:644f59aa08f3d5b5
  warning    RATE-5 #8py    Q9 (AO4800) carries the 3 A of /DRAIN8 with 3.3 V at its gate (up to 50 mΩ) and the 3 A of /DRAIN9 with 3.3 V at its gate (up to 50 mΩ): 1.5 times that resistance when hot turns this into 1.35 W, and at 60 °C ambient that puts its junction at about 182 °C, above the 150 °C it may reach (estimate)
                            net /GATE3, net /GATE4, part Q9
                            related: net /DRAIN8, net /DRAIN9, net GND, pin U1.5, pin U1.6
                            Q9 type = N-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q9 on-resistance from 2.5 V at /GATE3 = 50 mΩ (datasheet AO4800 p. 2, at 2.5 V)
                            /DRAIN8 current = 3 A (project rate-5_mosfet_heat.berc.toml nets."/DRAIN8".current)
                            Q9 on-resistance from 2.5 V at /GATE4 = 50 mΩ (datasheet AO4800 p. 2, at 2.5 V)
                            /DRAIN9 current = 3 A (project rate-5_mosfet_heat.berc.toml nets."/DRAIN9".current)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q9 thermal resistance = 90 °C/W (datasheet AO4800 p. 1, SOIC-8, steady state, 1 in² of 2 oz copper)
                            Q9 highest junction temperature = 150 °C (datasheet AO4800 p. 1)
                            ambient = 60 °C (project rate-5_mosfet_heat.berc.toml intent.ambient)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:892450488f4b001f
  warning    RATE-5 #5rr    Q3 (AO3400A) carries the 4 A of /DRAIN3 with 3.3 V at its gate (up to 48 mΩ): 1.5 times that resistance when hot turns this into 1.15 W, and at 60 °C ambient that puts its junction at about 204 °C, above the 150 °C it may reach (estimate)
                            net /GATE3, part Q3
                            related: net /DRAIN3, net GND, pin U1.5
                            Q3 type = N-channel MOSFET (partdb builtin:aos/ao3400a.toml AO3400A)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q3 on-resistance from 2.5 V at /GATE3 = 48 mΩ (datasheet AO3400A p. 2, at 2.5 V)
                            /DRAIN3 current = 4 A (project rate-5_mosfet_heat.berc.toml nets."/DRAIN3".current)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q3 thermal resistance = 125 °C/W (datasheet AO3400A p. 1, SOT-23, steady state, 1 in² of 2 oz copper)
                            Q3 highest junction temperature = 150 °C (datasheet AO3400A p. 1)
                            ambient = 60 °C (project rate-5_mosfet_heat.berc.toml intent.ambient)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:5c7b1278f8b9d817
  warning    RATE-5 #9tk    Q11 (AO4800) carries the 4 A of /DRAIN12 with 3.3 V at its gate (up to 50 mΩ): 1.5 times that resistance when hot turns this into 1.2 W, and at 60 °C ambient that puts its junction at about 168 °C, above the 150 °C it may reach; the heat of its other MOSFET, whose current or gate voltage is not known, comes on top (estimate)
                            net /GATE5, part Q11
                            related: net /DRAIN12, net GND, pin U1.7
                            Q11 type = N-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q11 on-resistance from 2.5 V at /GATE5 = 50 mΩ (datasheet AO4800 p. 2, at 2.5 V)
                            /DRAIN12 current = 4 A (project rate-5_mosfet_heat.berc.toml nets."/DRAIN12".current)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q11 thermal resistance = 90 °C/W (datasheet AO4800 p. 1, SOIC-8, steady state, 1 in² of 2 oz copper)
                            Q11 highest junction temperature = 150 °C (datasheet AO4800 p. 1)
                            ambient = 60 °C (project rate-5_mosfet_heat.berc.toml intent.ambient)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:049571d70a8119ec
```

### `rate-5_shared_and_switched`

<div class="berc-sheet" markdown>
![The test schematic rate-5_shared_and_switched](../../assets/schematics/rate-5_shared_and_switched.svg#only-light){ width="2464" }
![The test schematic rate-5_shared_and_switched](../../assets/schematics/rate-5_shared_and_switched-dark.svg#only-dark){ width="2464" }
</div>

```text
  warning    RATE-5 #sd1    Q1 (AO3400A) carries 4 A in each transistor, side by side in Q1 and Q2, of the 8 A of /DRAIN1 with 3.3 V at its gate (up to 48 mΩ): 1.5 times that resistance when hot turns this into 1.15 W, and at 60 °C ambient that puts its junction at about 204 °C, above the 150 °C it may reach (estimate)
                            net /GATE1, part Q1, part Q2
                            related: net /DRAIN1, net GND, pin U1.3
                            Q1 type = N-channel MOSFET (partdb builtin:aos/ao3400a.toml AO3400A)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q1 on-resistance from 2.5 V at /GATE1 = 48 mΩ (datasheet AO3400A p. 2, at 2.5 V)
                            /DRAIN1 current = 8 A (project rate-5_shared_and_switched.berc.toml nets."/DRAIN1".current)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q1 thermal resistance = 125 °C/W (datasheet AO3400A p. 1, SOT-23, steady state, 1 in² of 2 oz copper)
                            Q1 highest junction temperature = 150 °C (datasheet AO3400A p. 1)
                            ambient = 60 °C (project rate-5_shared_and_switched.berc.toml intent.ambient)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:6aaeda613cded1e9
  warning    RATE-5 #sfy    Q5 (AO4800) carries 1/2 in each transistor of the 8 A of /DRAIN3 with 3.3 V at its gate (up to 50 mΩ): 1.5 times that resistance when hot turns this into 2.4 W, and at 60 °C ambient that puts its junction at about 276 °C, above the 150 °C it may reach (estimate)
                            net /GATE1, part Q5
                            related: net /DRAIN3, net GND, pin U1.3
                            Q5 type = N-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q5 on-resistance from 2.5 V at /GATE1 = 50 mΩ (datasheet AO4800 p. 2, at 2.5 V)
                            /DRAIN3 current = 8 A (project rate-5_shared_and_switched.berc.toml nets."/DRAIN3".current)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q5 thermal resistance = 90 °C/W (datasheet AO4800 p. 1, SOIC-8, steady state, 1 in² of 2 oz copper)
                            Q5 highest junction temperature = 150 °C (datasheet AO4800 p. 1)
                            ambient = 60 °C (project rate-5_shared_and_switched.berc.toml intent.ambient)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:dee3cc11b2244663
  warning    RATE-5 #6d2    Q9 (AO3400A) carries the 2 A of /DRAIN5 with 3.3 V at its gate (up to 48 mΩ): 1.5 times that resistance when hot turns this into 1.25 W, 960 mW of it at the switching edges, and at 60 °C ambient that puts its junction at about 216 °C, above the 150 °C it may reach (estimate)
                            net /GATE4, part Q9
                            related: net +24V, net /DRAIN5, net GND, pin U1.6
                            Q9 type = N-channel MOSFET (partdb builtin:aos/ao3400a.toml AO3400A)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q9 on-resistance from 2.5 V at /GATE4 = 48 mΩ (datasheet AO3400A p. 2, at 2.5 V)
                            /GATE4 speed = 200 kHz (project rate-5_shared_and_switched.berc.toml nets."/GATE4".speed)
                            time of a switching edge = 0.10 µs (project rate-5_shared_and_switched.berc.toml checks.RATE-5.edge_time)
                            /DRAIN5 current = 2 A (project rate-5_shared_and_switched.berc.toml nets."/DRAIN5".current)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q9 thermal resistance = 125 °C/W (datasheet AO3400A p. 1, SOT-23, steady state, 1 in² of 2 oz copper)
                            Q9 highest junction temperature = 150 °C (datasheet AO3400A p. 1)
                            ambient = 60 °C (project rate-5_shared_and_switched.berc.toml intent.ambient)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:b37a334c29ecb531
  warning    RATE-5 #t19    Q8 (AO4800) carries the 4 A of +5V_B with 7 V at its gate (up to 32 mΩ) and the 4 A of +5V_A with 7 V at its gate (up to 32 mΩ): 1.5 times that resistance when hot turns this into 1.54 W, and at 60 °C ambient that puts its junction at about 198 °C, above the 150 °C it may reach (estimate)
                            net /GATE7, net /GATE8, part Q8
                            related: net +5V, net +5V_A, net +5V_B
                            Q8 type = N-channel MOSFET (derived class from the library symbol)
                            +5V_B voltage = 5 V (derived voltage from the net name)
                            +12V voltage = 12 V (derived voltage from the net name)
                            Q8 on-resistance from 4.5 V at /GATE8 = 32 mΩ (datasheet AO4800 p. 2)
                            +5V_B current = 4 A (project rate-5_shared_and_switched.berc.toml nets."+5V_B".current)
                            +5V_A voltage = 5 V (derived voltage from the net name)
                            Q8 on-resistance from 4.5 V at /GATE7 = 32 mΩ (datasheet AO4800 p. 2)
                            +5V_A current = 4 A (project rate-5_shared_and_switched.berc.toml nets."+5V_A".current)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q8 thermal resistance = 90 °C/W (datasheet AO4800 p. 1, SOIC-8, steady state, 1 in² of 2 oz copper)
                            Q8 highest junction temperature = 150 °C (datasheet AO4800 p. 1)
                            ambient = 60 °C (project rate-5_shared_and_switched.berc.toml intent.ambient)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:239e3479e943491c
```

<!-- berc:generated-end -->
