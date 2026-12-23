# `DRV-4` Several gates on one driver: charge-pump capacity

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, CFG-5 |

**Missing:** controllers without data; pumps with a reservoir capacitor.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The drivers whose datasheet gives the current of their charge pump (`gate_current` in the part database), and the MOSFETs whose gates their output reaches, directly or through gate resistors up to `gate_resistor_max`. For two MOSFETs or more it adds up the gate charges, and the current that resistors from the gates to the sources or to ground take at full gate voltage.

**What it catches.** Several gates on the charge pump of an ideal-diode, hot-swap or high-side controller, if charging them takes longer than `turn_on_max` (1 ms, or `ideal_diode_turn_on_max`, 10 ms, for an ideal-diode controller) or the resistors at the gates take more than `load_share_max` (half) of the lowest current the datasheet gives for the pump. These limits are chosen values, not datasheet figures. An ideal-diode controller has the longer one, as its load current flows in the body diodes until the gates are up. The body diodes heat the MOSFETs during that time: lower the limit for a large current.

**What it leaves out.** A driver without data in the part database, and a charge pump that supplies its gates from a reservoir capacitor: there the capacitor counts, not the current. A single MOSFET is not judged. A MOSFET without a gate charge in the part database adds nothing to the time, so the real time is longer.

**Why it matters.** A charge pump supplies microamps to a few hundred microamps. Each extra gate adds its charge and its leakage (and that of any gate TVS or pull-down): turn-on slows from microseconds to milliseconds, the FETs sit in their linear region meanwhile, and a gate-source resistor sized for one FET may hold the gate below full enhancement.

**Example.** An ideal-diode controller whose datasheet assumes one FET, given two in parallel for current: the turn-on time doubles, and a 100 kΩ gate pull-down per FET (two in parallel, 50 kΩ) takes enough of the charge pump's current that the gates never reach their full drive.

**How to check.** Divide the sum of the gate charges by the driver's gate current for the turn-on time. A controller whose input or supply pin is on the sources of all its N-channel MOSFETs is an ideal diode; one with its supply on the drains is a switch. Divide the gate drive voltage by the gate-source resistors in parallel for their current, and compare it with the lowest gate current in the datasheet.

**Fix.** Check the driver's charge-pump current against the total; use a driver with a stronger pump or a separate supply, or fewer, larger FETs.

**References.** AN11158 §2.6.2.1 "Gate charge"; SLVAE57 §6.6.1 "Back-to-Back FET Driving Ideal Diode Controllers"; the driver's datasheet (charge-pump current).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-4"]`, or for one run with `--set DRV-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-4.turn_on_max` | 0.001 s | the longest time that the driver's current may take to charge all of its gates |
| `DRV-4.ideal_diode_turn_on_max` | 0.01 s | the same time for an ideal-diode controller, whose load current flows in the body diodes meanwhile |
| `DRV-4.load_share_max` | 0.5 | the largest share of the driver's lowest current that the resistors at the gates may take |
| `DRV-4.gate_resistor_max` | 1000 ohm | the largest resistor between the driver and a gate that counts as a gate resistor |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-4` reports on it.

### `drv-4_charge_pump_gates`

<div class="berc-sheet" markdown>
![The test schematic drv-4_charge_pump_gates](../../assets/schematics/drv-4_charge_pump_gates.svg#only-light){ width="2678" }
![The test schematic drv-4_charge_pump_gates](../../assets/schematics/drv-4_charge_pump_gates-dark.svg#only-dark){ width="2678" }
</div>

```text
  warning    DRV-4 #dww     U7.5 (GATE) gives 32 µA to the gates of Q12, Q13, Q14, Q15, Q16, Q17 and Q18: it takes 10.5 ms to charge their 336 nC
                            part Q12, part Q13, part Q14, part Q15, part Q16, part Q17, part Q18, pin U7.5
                            U7 gate current = 32 µA (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            Q12 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            Q13 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            Q14 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            Q15 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            Q16 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            Q17 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            Q18 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            fix: a driver with a stronger charge pump, fewer MOSFETs with a lower gate charge, or larger resistors at the gates
                            input in1:847a64c368eb13d7
  warning    DRV-4 #exs     U8.5 (GATE) gives 32 µA to the gates of Q19 and Q20: it takes 3 ms to charge their 96 nC
                            part Q19, part Q20, pin U8.5
                            U8 gate current = 32 µA (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            Q19 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            Q20 gate charge = 48 nC (datasheet IRLZ44N p. 2, at 5 V)
                            fix: a driver with a stronger charge pump, fewer MOSFETs with a lower gate charge, or larger resistors at the gates
                            input in1:f4a64a59f1a52093
  warning    DRV-4 #pd9     U2.5 (GATE) gives 32 µA to the gates of Q3 and Q4: R3 and R4 take 240 µA at full gate voltage, of 20 µA that the driver gives at least
                            part Q3, part Q4, pin U2.5
                            related: part R3, part R4
                            U2 gate current = 32 µA (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            U2 gate drive = 12 V (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            fix: a driver with a stronger charge pump, fewer MOSFETs with a lower gate charge, or larger resistors at the gates
                            input in1:e967f42a27584968
  warning    DRV-4 #twd     U5.5 (GATE) gives 32 µA to the gates of Q8 and Q9: R5 takes 12 µA at full gate voltage, of 20 µA that the driver gives at least
                            part Q8, part Q9, pin U5.5
                            related: part R5
                            U5 gate current = 32 µA (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            U5 gate drive = 12 V (datasheet SNVS629F table 6.6 p. 5, at 12 V to 75 V)
                            fix: a driver with a stronger charge pump, fewer MOSFETs with a lower gate charge, or larger resistors at the gates
                            input in1:e2dfce3cc64a519b
```

<!-- berc:generated-end -->
