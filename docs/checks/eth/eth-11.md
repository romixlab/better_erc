# `ETH-11` RGMII / RMII lines without series resistors

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** MAC interface pins (outputs), series parts.

**What it catches.** RMII, MII or RGMII outputs (clocks and data, both directions) connected straight from driver to receiver where the PHY's reference design puts a series resistor at the source.

**Why it matters.** These are fast CMOS edges on traces of several centimetres; without source termination they ring and overshoot, which costs timing margin on the clock and radiates. TI recommends 50 Ω series termination on all MII outputs, including the clocks and the receive data. PHYs with integrated output termination do not need them, hence a suggestion, not a warning.

**Example.** An STM32H7 RMII bus to a LAN8742A routed over 8 cm with no series parts: the 50 MHz REF_CLK and the data lines ring well past the 3.3 V rail on every edge, and their harmonics show up in the emissions scan; 22-33 Ω at each driver, close to the pin, damps both.

**How to check.** Identify the interface's output pins on both sides (`NET-7`) and look for a resistor in series close to the driver; skip PHYs known to terminate internally.

**Fix.** 22-50 Ω series resistors at each output (the PHY's reference design value), placed at the driver; 0 Ω footprints if unsure.

**References.** SNLA079 §5.1 (50 Ω series termination on MII outputs), §5.2 (trace length); Johnson & Graham, *High-Speed Digital Design* (Prentice Hall, 1993), chapter 6 (terminations).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
