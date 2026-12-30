# `SER-21` USB-UART bridge RTS/DTR drives reset directly, or is unused

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-7 |

**Missing:** PNP transistors and P-channel MOSFETs between the lines and the MCU, FTDI bridges other than the FT2232H whose pin names lack RTS and DTR.

**Data it needs:** graph, part classes, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** USB-UART bridges by the names of their pins (USB data, TXD, RXD, RTS, DTR), the channels of an FT2232H that meet a UART of an MCU, the transistors between RTS, DTR and the MCU, what RTS and DTR reach through resistors and diodes, the UART of an MCU's ROM bootloader (part data), and the texts on the sheets.

**What it catches.** A bridge whose RTS or DTR sets the reset of an MCU with no transistor or capacitor in between, transistors there that cannot do their work, and a bridge on the UART of an MCU's ROM bootloader with RTS and DTR both open and no text on the sheets that mentions them or the bootloader. On linked boards the sheets of the bridge's own board count.

**Why it matters.** With auto-programming the flashing tool resets the chip into its bootloader by itself; without it someone presses two buttons for every flash. Wired naively it bites: some terminal programs and the Linux serial driver assert RTS and DTR when a port opens, holding the MCU in reset, which is why Espressif's circuit uses two transistors so that both asserted together do not reset. And the ROM bootloader drives its own UART pins, which matters when they double as something else (PA9 of the STM32G0B1 is USART1_TX in its ROM bootloader).

**Example.** An ESP32-C3 board with a CP2102N: DTR to GPIO9 (boot) and RTS to EN directly, no transistor pair; opening the port in a terminal with hardware flow control on holds the chip in reset, and the board "does not boot when the serial monitor is open".

**How to check.** better_erc lists these cases as candidates, and a reviewer decides which is intended. The bootloader's UART needs part data on the MCU. Of NPN transistors and N-channel MOSFETs between the lines and the MCU it reports four mistakes: an emitter at ground at the reset, so that the idle line holds the MCU in reset; a base and an emitter on the same line, so that the transistor never turns on; reset and boot pin switched by one line in the same way; and RTS and DTR exchanged at an Espressif chip, whose esptool resets by RTS. An FT2232H names its pins `ADBUS0` to `BDBUS7`: a channel counts as a UART where `xDBUS0` (TXD) and `xDBUS1` (RXD) meet the RX and TX of one MCU, and then `xDBUS2` is RTS# and `xDBUS4` DTR#. Not covered: PNP transistors, and other bridges whose pin names do not state RTS or DTR.

**Fix.** Either Espressif's two-transistor circuit (or the vendor's equivalent), or a note on the sheet that RTS/DTR are deliberately left unconnected and how to enter the bootloader by hand.

**References.** esptool boot mode, "Automatic Bootloader"; FT2232H datasheet FT_000061 §3.2; CP2102N §4.3.11 (Modem Control, DTR); AN2606 Table 112 (STM32G0B1 ROM bootloader pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-21` reports on it.

### `ser-21_modem_lines`

<div class="berc-sheet" markdown>
![The test schematic ser-21_modem_lines](../../assets/schematics/ser-21_modem_lines.svg#only-light){ width="2952" }
![The test schematic ser-21_modem_lines](../../assets/schematics/ser-21_modem_lines-dark.svg#only-dark){ width="2952" }
</div>

```text
  suggestion SER-21 #5dv    U1.7 (~{RTS}) sets the reset U2.3 (EN) of U2 without a transistor, and U1.8 (~{DTR}) the boot pin U2.25 (IO0): a terminal program or driver that asserts the line when it opens the port holds U2 in reset
                            part U1, part U2
                            related: pin U1.7, pin U1.8, pin U2.3, pin U2.25
                            fix: two transistors crossed between RTS and DTR, so that both asserted together do nothing, or a capacitor in series with a pull-up for a pulse
  suggestion SER-21 #n4d    U3 is on USART1, where the ROM bootloader of U4 listens, but U3.7 (~{RTS}) and U3.8 (~{DTR}) go nowhere and no note says why: a flashing tool cannot start the bootloader by itself
                            part U3, part U4
                            related: pin U3.7, pin U3.8, pin U4.29, pin U4.32
                            U4 ROM bootloader listens on = USART1 (datasheet AN2606 table 112 p. 270, TX push-pull with a pull-up)
                            fix: RTS and DTR to the reset and boot pins through the maker's transistor circuit, or a note on the sheet that they are left open and how to enter the bootloader by hand
```

### `ser-21_transistor_circuits`

<div class="berc-sheet" markdown>
![The test schematic ser-21_transistor_circuits](../../assets/schematics/ser-21_transistor_circuits.svg#only-light){ width="3719" }
![The test schematic ser-21_transistor_circuits](../../assets/schematics/ser-21_transistor_circuits-dark.svg#only-dark){ width="3719" }
</div>

```text
  suggestion SER-21 #0nm    Q1 pulls U2.3 (EN) of U2 low while U1.7 (~{RTS}) is high, the level it has with no program on the port: its emitter or source is at ground, so U2 is held in reset
                            part U1, part U2
                            related: part Q1, pin Q1.1, pin U1.7, pin U1.8, pin U2.3
                            fix: two NPN transistors: the one at the reset with its emitter on RTS and its base through a resistor on DTR, the one at the boot pin with its emitter on DTR and its base through a resistor on RTS
  suggestion SER-21 #aq9    Q3 and Q4 switch U4.3 (EN) and U4.25 (IO0) of U4 by U3.8 (~{DTR}) in the same way: no order of RTS and DTR lets U4 out of reset with its boot pin held
                            part U3, part U4
                            related: part Q3, part Q4, pin Q3.1, pin Q4.1, pin U3.7, pin U3.8, pin U4.3, pin U4.25
                            fix: two NPN transistors: the one at the reset with its emitter on RTS and its base through a resistor on DTR, the one at the boot pin with its emitter on DTR and its base through a resistor on RTS
  suggestion SER-21 #9gx    Q5 resets U6 by DTR and Q6 sets its boot pin U6.25 (IO0) by RTS: esptool resets by RTS and selects the bootloader by DTR, so it cannot start the bootloader of U6 by itself
                            part U5, part U6
                            related: part Q5, part Q6, pin Q5.1, pin Q6.1, pin U5.7, pin U5.8, pin U6.3, pin U6.25
                            fix: two NPN transistors: the one at the reset with its emitter on RTS and its base through a resistor on DTR, the one at the boot pin with its emitter on DTR and its base through a resistor on RTS
  suggestion SER-21 #53g    U7.18 (ADBUS2) sets the reset U8.3 (EN) of U8 without a transistor: a terminal program or driver that asserts the line when it opens the port holds U8 in reset
                            part U7, part U8
                            related: pin U7.18, pin U8.3
                            U7.18 (ADBUS2) of a UART = RTS# (datasheet FT_000061 Version 2.21 section 3.2 p. 9)
                            U7.21 (ADBUS4) of a UART = DTR# (datasheet FT_000061 Version 2.21 section 3.2 p. 9)
                            fix: two transistors crossed between RTS and DTR, so that both asserted together do nothing, or a capacitor in series with a pull-up for a pulse
```

<!-- berc:generated-end -->
