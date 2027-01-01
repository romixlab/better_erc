# `DBG-25` Debug or serial line driven by two hosts

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `NET-7` |

**Missing:** an MCU as the on-board probe; two connectors with a probe each; a second bridge on the same lines.

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The nets of the SWD or JTAG clock and data pins and of the UART inputs of each MCU, SoC and FPGA, over up to two series parts; the USB bridges (USB to UART, USB to JTAG) and the fitted connectors whose pins are on these nets.

**What it catches.** A USB bridge and a debug connector wired straight to the same SWD or JTAG lines, or a USB-UART bridge and a serial connector on the same UART input.

**Why it matters.** Both hosts have push-pull outputs. With the on-board bridge powered and a probe plugged in, one drives high while the other drives low: the probe does not connect, or connects and loses the target at random, and the two outputs carry each other's short-circuit current. The UART output of a bridge idles high and drives the line whenever the bridge has power, also while no program uses it.

**Example.** An FPGA board with an FT2232 for programming over USB, and a 10-pin JTAG header for the lab on the same four lines. With the USB cable in, the lab's probe reads a wrong IDCODE.

**How to check.** Report a bridge and a connector that share the net of the clock line and the net of the data line of one debug port; for a UART, report (as a suggestion) a connector on the net the bridge sends on, if the connector carries the other direction too. A resistor, 0 Ω link, jumper, buffer or switch between the bridge and the connector puts them on two nets, so one of them can be cut off or overridden: nothing is reported. Test points are not a second host. Bridges are known by their part number or by a description such as "USB to UART". An MCU used as an on-board probe is not judged, because its firmware decides whether the pins drive.

**Fix.** A buffer or a switch that the probe's presence selects (the connector's detect or VTref pin), a jumper or 0 Ω resistor in each line between bridge and connector, or a resistor of some 1 kΩ behind the bridge's UART output, so that an adapter on the connector wins.

**References.** Avnet, AUBoard-15P errata V1.3 (JTAG header and USB bridge share the JTAG lines and must not be used together, a selectable buffer is missing).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-25` reports on it.

### `dbg-25_two_hosts`

```text
  warning    DBG-25 #2kz    U2.5 (ADBUS0) and U2.8 (ADBUS3) and the connector J1 are on the same debug lines of U1, with nothing to cut one of them off: a probe on the connector and the USB bridge drive against each other
                            part J1, part U2, pin U2.5, pin U2.8
                            related: net /TCK_1, net /TMS_1, part U1
                            fix: a buffer or switch that the probe's presence selects, or a jumper or 0 Ω resistor in each line between the bridge and the connector
  suggestion DBG-25 #xcr    U4.5 (TXD) and the connector J2 drive the same serial line /RX_3 into U3, with nothing to cut one of them off: a serial adapter on the connector works against the USB bridge
                            part J2, part U4, pin U4.5
                            related: net /RX_3, net /TX_3, part U3
                            fix: a jumper, a 0 Ω resistor or a resistor of some 1 kΩ between the bridge's output and the connector, so that the adapter wins or the bridge can be cut off
```

DBG-25 also fires on the test schematics of other checks: `dbg-28_shared_debug_lines`.

<!-- berc:generated-end -->
