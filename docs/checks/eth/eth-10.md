# `ETH-10` PoE device without isolation or a classification resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-5, NET-7 |

**Missing:** cables that the project file does not describe, metal cases without a chassis net; the class where the project file states no current and voltage of the PoE supply.

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The PoE powered device controllers that the part data describes: the detection and classification resistors their datasheet asks for, the nets of the negative supply before and after the controller's switch, the current and voltage that the project states for the supply of the device, the ground pins of USB, HDMI and debug connectors, and the chassis ground.

**What it catches.** A PoE powered device whose PD side is not isolated from everything a user or another cable can touch, or whose PD controller has no classification resistor (or no detection resistor), or one that selects a reserved class or a class of less power than the device draws.

**Why it matters.** IEEE 802.3 Clause 33 keeps the cable floating: the PSE's up to 57 V and the cable pairs must stay isolated from ground and every other system potential, tested at 1500 Vac. A PD converter that ties the cable side to the board ground is only acceptable when nothing else on the board reaches the outside; with a USB port, a debug header or a metal case it makes a ground loop through the PSE or a shock path. Without the class resistor the PSE sees class 0 and budgets 13 W, or a wrong resistor claims too little power and the PSE cuts the PD under load; without the 24.9 kΩ detection signature the PSE never turns power on.

**Example.** A TPS2378 PD followed by a non-isolated buck on a board that also has a USB-C port and two isolated CAN channels: the USB host's ground is now tied to a PoE pair. Same board with RCLS left out: a 25 W design negotiates class 0 and the PSE allows 13 W.

**How to check.** A classification or detection pin that is open, has no resistor to the pin its datasheet names, or has one outside the allowed values is a finding. A resistor that the controller has inside, or that its datasheet allows to be absent, is not asked for. For isolation, no ground pin of a USB or HDMI connector may be on the negative supply of the cable side, also not through ties, ferrites or inductors. The same holds for a debug connector, and for any connector that the project file gives `own_supply = true`, except one that the PoE supply itself comes in on; `own_supply = false` leaves any connector out, USB and HDMI too. A chassis or earth ground that ties, ferrites or inductors join to that negative supply is a finding too. A debug connector gives a warning, unless the project file gives it `own_supply = true`, because it may serve only on the bench. Other cables, and a metal case without a chassis net, are not judged, because the schematic does not show them.

The class is the one whose resistor in the class table of the datasheet is within 5 % of the fitted one. Its power is compared with the highest `current` that the project file states for a supply net of the controller, times the lowest `voltage` stated for the positive one:

```toml
[nets."/VPORT_P"]
voltage = { min = 37, max = 57, nominal = 48 }
current = 0.162
```

Without a current the class is not judged, except for a reserved one.

**Fix.** RDEN 24.9 kΩ, RCLS from the class table, and an isolated converter (flyback, active clamp forward) unless the product is fully enclosed with no other port.

**References.** TPS2378 §7.3.3 and Table 1 (class resistor), §7.3.4 (DEN 24.9 kΩ), §7.4.1 (PoE overview, IEEE 802.3at / Clause 33), §7.4.11 (cable isolated from ground, 1500 Vac); IEEE 802.3 Clause 33; Wikipedia, Power over Ethernet.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-10` reports on it.

### `eth-10_power_class`

<div class="berc-sheet" markdown>
![The test schematic eth-10_power_class](../../assets/schematics/eth-10_power_class.svg#only-light){ width="2585" }
![The test schematic eth-10_power_class](../../assets/schematics/eth-10_power_class-dark.svg#only-dark){ width="2585" }
</div>

```text
  error      ETH-10 #tsv    PoE powered device U3: its cable side is joined to the chassis ground CHASSIS, so the metal case grounds the network cable
                            net CHASSIS, part U3
                            cable side = VPORTN and POUT (datasheet 4267fc pin functions p. 8)
                            fix: no part that conducts DC between the cable side and the chassis, only a capacitor rated 2 kV
  error      ETH-10 #e7x    PoE powered device U1: R1 on U1.5 (RCLASS): class 1 allows 3.84 W, and the device draws 5.994 W, so the power source may switch it off under load
                            pin U1.5
                            related: net /PD1_VP, part R1, part U1
                            power of class 1 = 3.84 W (datasheet 4267fc table 2 p. 12, class 4 reserved)
                            current of /PD1_VP = 162 mA (project eth-10_power_class.berc.toml nets."/PD1_VP".current)
                            lowest voltage of /PD1_VP = 37 V (project eth-10_power_class.berc.toml nets."/PD1_VP".voltage)
                            fix: class 2, 68.1 Ω from RCLASS to VPORTN
                            input in1:c6ddc315614bbf6d
  error      ETH-10 #3jp    PoE powered device U2: R2 on U2.5 (RCLASS) selects class 4, which its datasheet says not to use
                            pin U2.5
                            related: part R2, part U2
                            power classes = reserved class (datasheet 4267fc table 2 p. 12, class 4 reserved)
                            fix: the resistor of the lowest class that covers the power of the device
                            input in1:13b7f59ecc14dada
  warning    ETH-10 #nqn    PoE powered device U1: its cable side is not isolated from J1 (both on GND), so a device plugged in there grounds the network cable
                            part J1, part U1
                            related: net GND
                            cable side = VPORTN and POUT (datasheet 4267fc pin functions p. 8)
                            fix: an isolated converter (flyback, active clamp forward) between the powered device and the rest of the board
```

### `eth-10_powered_device`

<div class="berc-sheet" markdown>
![The test schematic eth-10_powered_device](../../assets/schematics/eth-10_powered_device.svg#only-light){ width="1373" }
![The test schematic eth-10_powered_device](../../assets/schematics/eth-10_powered_device-dark.svg#only-dark){ width="1373" }
</div>

```text
  error      ETH-10 #4mr    PoE powered device U2: its cable side is not isolated from J1 (both on GND), so a device plugged in there grounds the network cable
                            part J1, part U2
                            related: net GND
                            cable side = VSS and RTN (datasheet SLVSB99C pin functions p. 3)
                            fix: an isolated converter (flyback, active clamp forward) between the powered device and the rest of the board
  error      ETH-10 #x0n    PoE powered device U2: U2.3 (CLS) is open: the power source cannot tell how much power the device draws
                            pin U2.3
                            related: part U2, pin U2.4
                            classification resistor = 63.4 Ω to 1.27 kΩ (datasheet SLVSB99C table 1 p. 11)
                            fix: a classification resistor of 63.4 Ω to 1.27 kΩ from CLS to VSS
  error      ETH-10 #gz0    PoE powered device U3: the detection resistor of U3.2 (DEN), R5, is 10 kΩ, outside 23.75 kΩ to 26.25 kΩ
                            pin U3.2
                            related: part R5, part U3, pin U3.1
                            detection resistor = 23.75 kΩ to 26.25 kΩ (datasheet SLVSB99C section 7.3.4 p. 11)
                            R5 = 10k (sch eth-10_powered_device.kicad_sch)
                            fix: a detection resistor of 23.75 kΩ to 26.25 kΩ from DEN to VDD
                            input in1:17a1e341cc3c95fa
```

<!-- berc:generated-end -->
