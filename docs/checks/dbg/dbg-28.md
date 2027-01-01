# `DBG-28` Capacitor on a programming or debug line

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The SWD or JTAG clock and data lines of each MCU, SoC and FPGA that a connector or test points take out, the programming pins of a PIC (PGEC and PGED, ICSPCLK and ICSPDAT), on both sides of a series resistor; the reset pins whose part data states where the capacitor belongs.

**What it catches.** Capacitors to ground or to a supply on SWCLK, SWDIO, TCK, TMS, TDI, TDO, PGEC or PGED, and a capacitor straight on a reset pin that the programmer has to move fast, such as MCLR of a PIC.

**Why it matters.** A programmer clocks at some MHz. 1 nF with the 100 Ω of a programmer's output takes 100 ns for one time constant: the edges do not reach the levels, or ring through the threshold twice, and the connection works at low speed only, or with one programmer and not with another. On MCLR the programmer needs fast edges too; a capacitor straight on the pin keeps it from connecting.

**Example.** A filter capacitor of 100 nF on MCLR copied from a reset circuit, without the series resistor. The programmer does not find the part on any board.

**How to check.** Add up the capacitors from the line to any supply or ground, and report more than the setting `capacitance_max` (100 pF, a limit of this check and not of a maker). Capacitors without a readable value are left out. TDI and TDO count only where one connector carries the whole JTAG port. Lines that no connector and no test point takes out are not programming lines on this board, and neither are the PGEC and PGED of a PIC on a connector without its MCLR. A capacitor on a line of several parts is one finding. A reset pin is judged only where the part data says that the capacitor belongs behind a resistor, and is then an error. `IO-19` judges a reset input that is too slow for its datasheet, and `CLK-6` and `CLK-7` report a missing capacitor.

**Fix.** Remove the capacitor. Against ringing use 22 to 100 Ω in series (`DBG-2`), against discharges an ESD array of a few pF. Put 470 Ω to 1 kΩ between MCLR and its capacitor, with the programming header on the side of the pin.

**References.** Microchip DS70005439B, sections 9 and 10 (capacitors and analog multiplexers on MCLR and the programming lines).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
