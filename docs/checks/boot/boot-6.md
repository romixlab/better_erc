# `BOOT-6` ROM bootloader out of reach when the firmware is dead

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-10, NET-12, NET-13 |

**Missing:** a part on the way with only some of its supplies, the throws of a switch without part data, MCUs without `rom_interface` data.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data. **Folds in:** [`LOGIC-5`](../logic/logic-5.md).

<!-- berc:facts-end -->

**Looks at.** The interfaces that the ROM bootloader of an MCU listens on (part data, for the families that have it), the connectors, test points, other controllers and transceivers that each one reaches, and the enable, output enable, select, standby and reset pins, the configuration straps and the supplies of the parts on the way.

**What it catches.** An MCU whose ROM bootloader has no way out of the board while the firmware does not run. Each interface that is wired to a connector goes through a part that only this firmware wakes or configures: a USB hub held in reset or strapped to wait for its configuration, or a switch or translator with its outputs off, on another throw, or without its supply.

**Why it matters.** The ROM runs with the board in its reset defaults. Any part between the controller and the outside that needs configuration, a GPIO level or a released reset stays in its default, and the ROM talks into nothing (`LOGIC-5`).

**Example.** An STM32G0B1's USB goes through a USB2514B hub, strapped for SMBus configuration (USB251xB Table 5-1) and held in reset by a pull-down after every MCU reset. The ROM's USB DFU runs and never reaches the host. A ULPI PHY on the pins of the ROM's USB interface has the same shape: it must stay in reset for the built-in bootloader to work.

**How to check.** From each bootloader interface, better_erc follows all lines together through series parts, switches, translators and USB hubs. A part on the way does not work if a pull holds its enable or reset at the off level and only pins of the same MCU can change that, if its straps make it wait for a controller and the MCU is the only one on the bus, or if a pull holds the regulator or load switch of its only supply off in the same way. A switch does not pass a line if a pull on its select pin leads to another throw; the levels come from the switch's part data. One interface that gets out is enough. An interface that reaches nothing is taken as not used, and so is a transceiver that is in standby until the firmware wakes it, which is the safe default (`SER-15`). On linked boards the way goes on to the parts of the other board, and the mated connector itself is no way out. Not covered: a part that has only some of its supplies, and a switch without part data.

**Fix.** A path that works with the controller in reset: a default-on mux position, a strap that makes the hub work alone, or a separate connector for the ROM's interface.

**References.** AN2606 §4.3, §50.1; USB251xB §5.3.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-6` reports on it.

### `boot-6_blocked_bootloader`

<div class="berc-sheet" markdown>
![The test schematic boot-6_blocked_bootloader](../../assets/schematics/boot-6_blocked_bootloader.svg#only-light){ width="2961" }
![The test schematic boot-6_blocked_bootloader](../../assets/schematics/boot-6_blocked_bootloader-dark.svg#only-dark){ width="2961" }
</div>

```text
  error      BOOT-6 #tsm    no host reaches the ROM bootloader of U1 while its firmware does not run: its only way out is USB through U6, and R1 holds U6.26 (RESET_N) low until U1.1 (PC13) drives it
                            part U1
                            related: part R1, part U6, pin U1.1, pin U1.33, pin U1.34, pin U6.26
                            U1 ROM bootloader listens on = USB (datasheet AN2606 table 112 p. 272)
                            fix: a path that works with the controller in reset: a pull that keeps the part on, straps for its built-in configuration, or a connector of its own for the bootloader
  error      BOOT-6 #ndf    no host reaches the ROM bootloader of U2 while its firmware does not run: its only way out is USB through U7, and R2 holds U7.6 (~{OE}) high until U2.1 (PC13) drives it
                            part U2
                            related: part R2, part U7, pin U2.1, pin U2.33, pin U2.34, pin U7.6
                            U2 ROM bootloader listens on = USB (datasheet AN2606 table 112 p. 272)
                            fix: a path that works with the controller in reset: a pull that keeps the part on, straps for its built-in configuration, or a connector of its own for the bootloader
```

### `boot-6_switch_defaults`

<div class="berc-sheet" markdown>
![The test schematic boot-6_switch_defaults](../../assets/schematics/boot-6_switch_defaults.svg#only-light){ width="1830" }
![The test schematic boot-6_switch_defaults](../../assets/schematics/boot-6_switch_defaults-dark.svg#only-dark){ width="1830" }
</div>

```text
  error      BOOT-6 #wsd    no host reaches the ROM bootloader of U1 while its firmware does not run: its only way out is USB through U2, and R1 holds U2.9 (S) low until U1.1 (PC13) drives it, which selects another throw
                            part U1
                            related: part R1, part U2, pin U1.1, pin U1.33, pin U1.34, pin U2.9
                            U1 ROM bootloader listens on = USB (datasheet AN2606 table 112 p. 272)
                            fix: a path that works with the controller in reset: a pull that keeps the part on, straps for its built-in configuration, or a connector of its own for the bootloader
  error      BOOT-6 #5hk    no host reaches the ROM bootloader of U5 while its firmware does not run: its only way out is USB through U6, and U6 has no supply until U5.1 (PC13) turns on U7
                            part U5
                            related: part U6, part U7, pin U5.1, pin U5.33, pin U5.34, pin U7.3
                            U5 ROM bootloader listens on = USB (datasheet AN2606 table 112 p. 272)
                            fix: a path that works with the controller in reset: a pull that keeps the part on, straps for its built-in configuration, or a connector of its own for the bootloader
```

<!-- berc:generated-end -->
