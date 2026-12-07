# `BOOT-4` Boot pin wired but ignored by the factory option bytes or fuses

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-12, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Per-family boot selection rules.

**What it catches.** A boot button, jumper or header pin on a part whose factory configuration ignores the pin, so it only works after a programming step that sets an option byte or fuse.

**Why it matters.** On the STM32G0 the BOOT0 signal comes from the pin only when `nBOOT_SEL` = 0 (RM0444 §3.7.8, AN5096 Table 3); ST ships the boot option configured through the option bytes and says to use the pin only after reprogramming that byte (AN5096 §6.1.3). If production programming does not set it, the boot button does nothing.

**Example.** B153A's boot button (Q204 → BOOT0 on PA14) did nothing on the first boards: `FLASH_OPTR` read 0xFFFFFEAA (`nBOOT_SEL` = 1, pin ignored). Production programming now has to set it, and with the pin in use, SWCLK held high at reset also enters the ROM (B153 rev B change list).

**How to check.** A per-family rule (`NET-12` part data): parts whose boot pin depends on an option byte, fuse or OTP bit, with a boot control wired; report it with the setting that enables it, for the bring-up notes and the programmer report (`CFG-2`).

**Fix.** Say so in the bring-up notes and the production programming script; or drop the pin and use a software entry into the ROM.

**References.** AN5096 §3 Table 3, §6.1.3; RM0444 §3.7.8; AN2606 Table 2 (pattern 11).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
