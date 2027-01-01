# `USB-14` USB hub straps or VBUS detect not per the datasheet

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, CFG-2, CFG-5 |

**Missing:** `[part.usb_hub]` data for hubs other than USB2512B, USB2513B and USB2514B; a fault flag of a power switch that is active high at an active-low overcurrent input.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data. **Folds in:** [`HS-4`](../hs/hs-4.md), [`LOGIC-8`](../logic/logic-8.md).

<!-- berc:facts-end -->

**Looks at.** USB hubs with part data: the VBUS detect input, the mode and strap pins, and what the upstream lines and the lines of each port go to.

**What it catches.**

| Fault | Severity |
|---|---|
| VBUS detect is not connected | error |
| A mode pin has no resistor and nothing else on its net, or a strap pin while the hub reads its straps | error |
| VBUS detect is held high from the hub's own supply, although the host is behind a USB connector | warning |
| The straps mark a port as non-removable that goes to a USB connector | warning |
| The straps mark a port as removable that goes to an MCU, SoC, FPGA or hub on the board | suggestion |
| Pull-ups on both data lines turn a port off that goes to a USB connector or a device | error |
| The straps say self-powered, but the hub and the VBUS of its ports have only the VBUS of the host | warning |
| The straps say bus-powered, but the supply comes from a battery or a supply jack | warning |
| A port's strap offers charging behind a power switch that gives less than the 1.5 A it needs | warning |
| An unused port has a pull-up on one data line only | warning |
| The port power output of the hub is active high, but the enable of the port's power switch is active low | error |

**Why it matters.** Hubs read their straps once at reset and then behave accordingly. A pin with no pull inside and none outside reads at random, and the hub may wait for a controller or an EEPROM that is not there. With VBUS detect tied high, the hub signals a connection without a host, and the host can no longer reset it by switching VBUS. Wrong non-removable straps give the host a false description of the ports, which also counts in USB compliance tests.

The host plans its power by what the hub reports. A self-powered hub may give 500 mA at each port and a bus-powered one 100 mA. A hub with the wrong strap overloads the host's port, or its devices are refused although the supply could feed them.

**Example.** A self-powered USB2514B has its upstream port on a Type-C receptacle, and VBUS_DET goes to 3.3 V through 10 kΩ. The datasheet asks for a 2:1 divider from the upstream VBUS on a detachable hub.

**How to check.** Take the strap table and the pin rules from the hub's datasheet and compare them with the nets. better_erc knows the USB2512B, USB2513B and USB2514B; other hubs need a `[part.usb_hub]` table, see [The part database](../../part-database.md#usb-hubs). VBUS detect on the hub's supply is right if the host is soldered to the same board, and also if that supply is made from the upstream VBUS alone. The non-removable straps are judged only while the hub reads its straps, that is, without SMBus or EEPROM configuration.

- The power mode is compared with the supply only while the hub reads its straps. The supply is followed back through regulators and power switches. Another connector, a diode or a switch on the way leaves it unjudged.
- A pull-up turns a port off if it is on both data lines and is 2 kΩ or more: a device's own pull-up is 1.5 kΩ, on one line.
- A port with nothing but resistors on its data lines is unused. Only pull-ups on both lines turn it off, so one alone leaves it on.
- The level that turns a power switch on comes from the circuit in its part data. Two versions of a switch often differ in that level alone, and the pin has the same name in both. If the pin name states the level, [`LOGIC-8`](../logic/logic-8.md) compares it.
- A lone pull-up also makes the pair unequal ([`HS-4`](../hs/hs-4.md)), and a wrong switch is also a clash of levels (`LOGIC-8`). Each such fault is one finding here.
- The current of a power switch is the lower of its rating and the limit set by its resistor, both from the part data. A switch without either is not judged.

A hub that waits for a controller is `BOOT-8`.

**Fix.** Wire each strap per the datasheet for the intended mode, and VBUS detect from the upstream VBUS through the datasheet's divider. Soldered devices belong on the first ports, because the straps count from port 1.

**References.** USB251xB datasheet DS00001692E, table 3-2 (VBUS_DET, NON_REM[1:0], PRT_DIS, BC_EN), §3.3 (active levels), §3.3.1, §4.1 (1.5 A), table 5-1 and §5.1.7 (100 mA and 500 mA); USB2514B hardware design checklist DS00004541A, §5.1 and §8.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-14` reports on it.

### `usb-14_hub_port_power`

<div class="berc-sheet" markdown>
![The test schematic usb-14_hub_port_power](../../assets/schematics/usb-14_hub_port_power.svg#only-light){ width="1623" }
![The test schematic usb-14_hub_port_power](../../assets/schematics/usb-14_hub_port_power-dark.svg#only-dark){ width="1623" }
</div>

```text
  error      USB-14 #zm9    U2 drives U2.12 (PRTPWR1/BC_EN1) high to turn a port on, but U5.3 (EN) turns its switch on with a low level: the port has power only while the hub wants it off (also LOGIC-8)
                            part U2
                            related: pin U2.12, pin U5.3
                            U2 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            U5.3 turns the switch on = when low (partdb builtin:diodes/ap22652.toml AP22652)
                            fix: the version of the switch with an active-high enable
  warning    USB-14 #g4e    U1.10 (USBDM_DN1/PRT_DIS_M1) of U1 has a pull-up on an unused port, but U1.11 (USBDP_DN1/PRT_DIS_P1) has none: U1 turns a port off only when both lines are high, so the port stays on and may report a device that is not there (also HS-4)
                            part U1
                            related: pin U1.10, pin U1.11
                            U1 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: the same pull-up at both data lines of the port
```

### `usb-14_hub_power_modes`

<div class="berc-sheet" markdown>
![The test schematic usb-14_hub_power_modes](../../assets/schematics/usb-14_hub_power_modes.svg#only-light){ width="2753" }
![The test schematic usb-14_hub_power_modes](../../assets/schematics/usb-14_hub_power_modes-dark.svg#only-dark){ width="2753" }
</div>

```text
  error      USB-14 #zhr    pull-ups on both data lines turn port 1 of U6 off at reset (U6.1 (USBDM_DN1/PRT_DIS_M1) and U6.2 (USBDP_DN1/PRT_DIS_P1)), but it goes to J6: nothing connects there
                            part U6
                            related: part J6, pin U6.1, pin U6.2
                            U6 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: no pull-ups at the data lines of a port in use
  warning    USB-14 #zh9    U1.25 (HS_IND/CFG_SEL1) makes U1 report itself as self-powered, but the hub and its port J2 have no supply other than the host's at J1: the host allows 500 mA at each port, more than it gives to the hub
                            part U1
                            related: net /+3V3_1, part J1, part J2, pin U1.25
                            U1 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: the level at this pin that selects bus-powered operation, or a supply of the board's own
  warning    USB-14 #eap    U4.25 (HS_IND/CFG_SEL1) makes U4 report itself as bus-powered, but its supply /+3V3_4 comes from J4: the host gives each port 100 mA only and refuses devices that ask for more
                            part U4
                            related: net /+3V3_4, part J4, pin U4.25
                            U4 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: the level at this pin that selects self-powered operation
  warning    USB-14 #mev    U8.12 (PRTPWR1/BC_EN1) lets U8 offer charging at J9, where a device may take 1.5 A, but U9 gives 0.93 A at most: the port turns off when a phone starts to charge
                            part U8
                            related: part J9, part U9, pin U8.12
                            U8 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            U9 highest current = 0.93 A (partdb builtin:diodes/ap22652.toml AP22653)
                            fix: a power switch and a limit for the charging current, or the strap left low
                            input in1:ff3e6f0cc252a033
```

### `usb-14_hub_straps`

<div class="berc-sheet" markdown>
![The test schematic usb-14_hub_straps](../../assets/schematics/usb-14_hub_straps.svg#only-light){ width="2521" }
![The test schematic usb-14_hub_straps](../../assets/schematics/usb-14_hub_straps-dark.svg#only-dark){ width="2521" }
</div>

```text
  error      USB-14 #8wp    nothing holds U2.22 (SDA/SMBDATA/NON_REM1) and U2.25 (HS_IND/CFG_SEL1) of U2, which reads its configuration there at reset and has no pull inside: it may start in any mode
                            part U2
                            related: pin U2.22, pin U2.25
                            U2 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: a resistor to the supply or to ground at each pin, for the configuration the board needs
  error      USB-14 #ss8    U4.27 (VBUS_DET) is not connected: U4 watches the host's VBUS there and may never connect to the host
                            part U4
                            related: pin U4.27
                            U4 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: the upstream connector's VBUS through the divider of the datasheet
  warning    USB-14 #8kn    U1.27 (VBUS_DET) is held high from U1's own supply +3V3, but the host is behind J1: the hub signals a connection with no host there, and does not see the host switch VBUS off
                            part U1
                            related: net +3V3, part J1, pin U1.27
                            U1 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: the upstream connector's VBUS through the divider of the datasheet
  warning    USB-14 #h5m    U3.22 (SDA/SMBDATA/NON_REM1) and U3.28 (SUSP_IND/LOCAL_PWR/NON_REM0) mark the first 1 ports of U3 as soldered devices, but port 1 goes to J3: the host is told that nothing can be unplugged there
                            part U3
                            related: part J3, pin U3.22, pin U3.28
                            U3 configuration = DS00001692E section 3.3 and table 3-2 p. 12-14, table 5-1 p. 19; DS00004541A section 8.0 p. 11 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: straps that count the ports with soldered devices, which have to be the first ones
                            input in1:f3a7c92462600ced
```

USB-14 also fires on the test schematics of other checks: `logic-8_port_power`.

<!-- berc:generated-end -->
