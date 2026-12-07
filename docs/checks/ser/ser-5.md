# `SER-5` Not the whole bus is present

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-12 |

<!-- berc:facts-end -->

**Looks at.** Bus definitions per interface, pin roles.

**What it catches.** An interface with one of its lines missing across the board, or two of its lines merged into one net: an SPI bus with SCK and MOSI but no MISO path, a UART with only TX, CANH and CANL on the same net, QSPI with IO2 and IO3 missing.

**Why it matters.** A missing line is often a deleted wire or a mismatched label (`SPI_MISO` vs `SPI1_MISO`) that leaves both halves as one-pin nets; a merged pair is a duplicated label. Either way the interface cannot work, and the netlist looks tidy because every pin is still connected to something.

**Example.** A flash on QSPI where the IO2/IO3 labels were renamed `WP`/`HOLD` on the memory sheet: the controller's `QSPI_IO2`/`QSPI_IO3` end on one-pin nets and quad reads return garbage; single-SPI mode works, so the mistake survives the first bring-up.

**How to check.** For each interface found from pin roles (`NET-7`, `NET-12`), list the lines it needs (SPI: SCK, MOSI, MISO, CS; QSPI: plus IO2, IO3; UART: TX, RX; CAN: TX, RX or H, L) and check each exists as a separate net reaching the other side. Two roles of one bus on a single net is a short.

**Fix.** Rename the label, add the missing wire; if a line is really unused (write-only SPI display), mark the pin no-connect so the intent is visible.

**References.** Wikipedia, Serial Peripheral Interface "Operation".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
