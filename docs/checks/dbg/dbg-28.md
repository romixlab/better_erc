# `DBG-28` Capacitor on a programming or debug line

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | easy, depends on `NET-7` |

**Missing:** an analog switch or a diode in the line; a PIC whose part data does not say where the capacitor of MCLR belongs.

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The SWD or JTAG clock and data lines of each MCU, SoC and FPGA that a connector or test points take out, the programming pins of a PIC (PGEC and PGED, ICSPCLK and ICSPDAT), on both sides of a series resistor; the reset pins whose part data states where the capacitor belongs.

**What it catches.** Capacitors to ground or to a supply on SWCLK, SWDIO, TCK, TMS, TDI, TDO, PGEC or PGED, and a capacitor straight on a reset pin that the programmer has to move fast, such as MCLR of a PIC.

**Why it matters.** A programmer clocks at some MHz. 1 nF with the 100 Ω of a programmer's output takes 100 ns for one time constant: the edges do not reach the levels, or ring through the threshold twice, and the connection works at low speed only, or with one programmer and not with another. On MCLR the programmer needs fast edges too; a capacitor straight on the pin keeps it from connecting.

**Example.** A filter capacitor of 100 nF on MCLR copied from a reset circuit, without the series resistor. The programmer does not find the part on any board.

**How to check.** Add up the capacitors from the line to any supply or ground, and report more than the setting `capacitance_max` (100 pF, a limit of this check and not of a maker). Capacitors without a readable value are left out. TDI and TDO count only where one connector carries the whole JTAG port. Lines that no connector and no test point takes out are not programming lines on this board, and neither are the PGEC and PGED of a PIC on a connector without its MCLR. A capacitor on a line of several parts is one finding. A reset pin is judged only where the part data says that the capacitor belongs behind a resistor, and is then an error. `IO-19` judges a reset input that is too slow for its datasheet, and `CLK-6` and `CLK-7` report a missing capacitor.

**Fix.** Remove the capacitor. Against ringing use 22 to 100 Ω in series (`DBG-2`), against discharges an ESD array of a few pF. Put 470 Ω to 1 kΩ between MCLR and its capacitor, with the programming header on the side of the pin.

**References.** Microchip DS70005439B, sections 9 and 10 (capacitors and analog multiplexers on MCLR and the programming lines).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DBG-28"]`, or for one run with `--set DBG-28.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DBG-28.capacitance_max` | 0.0000000001 F | the largest capacitance to a supply or ground that a programming or debug line may have in parts |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-28` reports on it.

### `dbg-28_debug_line_capacitors`

```text
  error      DBG-28 #04b    C5 (100 nF) straight on U3.5 (~{MCLR}): the programmer cannot move the pin fast enough to connect
                            pin U3.5
                            related: net /MCLR_3, part C5
                            capacitor on the reset pin = behind a series resistor (DS70005439B section 9 p. 26, p. 31, 470 Ω to 1 kΩ in between) (partdb builtin:microchip/pic32.toml PIC32MM, PIC32MX, PIC32MK, PIC32MZ)
                            fix: 470 Ω to 1 kΩ between the pin, with the programming header on its side, and the capacitor with the button or supervisor
                            input in1:c39c2a0351f3a6d5
  warning    DBG-28 #94e    C1 (1 nF) on the programming line U1.4 (PA14/SWCLK): it rounds the edges of the programmer, which then connects only slowly or not at all
                            pin U1.4
                            related: net /SWCLK_1, part C1
                            capacitance a debug line may have = 100 pF (derived DBG-28 default)
                            fix: no capacitor on the line: 22 to 100 Ω in series against ringing, an ESD array of a few pF against discharges
                            input in1:7ec002e7ae952957
  warning    DBG-28 #ajq    C3 (10 nF) on the programming line U3.3 (PGED1/RB0): it rounds the edges of the programmer, which then connects only slowly or not at all
                            pin U3.3
                            related: net /PGED_3, net /PGED_3H, part C3
                            capacitance a debug line may have = 100 pF (derived DBG-28 default)
                            fix: no capacitor on the line: 22 to 100 Ω in series against ringing, an ESD array of a few pF against discharges
                            input in1:5aaa81be9f42179e
```

### `dbg-28_shared_debug_lines`

<div class="berc-sheet" markdown>
![The test schematic dbg-28_shared_debug_lines](../../assets/schematics/dbg-28_shared_debug_lines.svg#only-light){ width="1499" }
![The test schematic dbg-28_shared_debug_lines](../../assets/schematics/dbg-28_shared_debug_lines-dark.svg#only-dark){ width="1499" }
</div>

```text
  warning    DBG-28 #kj7    C1 (1 nF) on the programming line U1.3 (TCK) and U2.3 (TCK): it rounds the edges of the programmer, which then connects only slowly or not at all
                            pin U1.3, pin U2.3
                            related: net /TCK_1, part C1
                            capacitance a debug line may have = 100 pF (derived DBG-28 default)
                            fix: no capacitor on the line: 22 to 100 Ω in series against ringing, an ESD array of a few pF against discharges
                            input in1:7ec002e7ae952957
```

<!-- berc:generated-end -->
