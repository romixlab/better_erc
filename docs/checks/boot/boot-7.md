# `BOOT-7` Boot memory on pins or a bus the ROM cannot boot from

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-12 |

<!-- berc:facts-end -->

**Looks at.** The ROM's boot pins and supported memories.

**What it catches.** A boot flash or card on a chip select, bus instance or pins the ROM does not scan, or a flash whose command set or mode the ROM's loader does not handle.

**Why it matters.** The ROM is fixed: it reads one bus, one chip select, a fixed command. The RP2350 bootrom probes with an 03h serial read at 24-bit addressing and needs 02h, 05h, 06h and 20h for programming; a flash left in a continuous-read XIP mode that does not answer the bootrom's exit sequence cannot be recovered after an internal reset (RP2350 HW §3.3). An SoC booting from SD looks at one SDIO instance only.

**Example.** A design moves the QSPI flash of an RP2350 to the secondary chip select (`XIP_CS1n` on GPIO0) to free QSPI_SS for a PSRAM: the RP2350 has no internal flash, the bootrom looks only behind QSPI_SS, and the board has nothing to boot (RP2350 HW §3.1-3.2).

**How to check.** The ROM's boot sources per family (`NET-12`): pins, instance, chip select, and the memory's command-set class from its part data; the memory found on the board must match one of them.

**Fix.** Put the boot memory where the ROM looks, or pick a memory the ROM supports.

**References.** RP2350 HW §3.1-3.3; the SoC's boot ROM chapter.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
