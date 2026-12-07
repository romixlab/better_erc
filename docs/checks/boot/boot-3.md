# `BOOT-3` Strapping pin pulled to a mode the design does not want

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-12, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Strap decode per part, the wanted mode.

**What it catches.** A strap with a defined level that selects the wrong mode: STM32 BOOT0 pulled high (boots the ROM), ESP32 GPIO12 (MTDI) high (selects 1.8 V for VDD_SDIO), a PHY address strap giving two PHYs one address.

**Why it matters.** Wrong modes may not show in the lab: an ESP32 module with 3.3 V flash and GPIO12 pulled high starts its flash at 1.8 V and fails intermittently or not at all (ESP32 §3.2). A pull-up added for another function on a strap pin changes the boot mode silently.

**Example.** A 10 kΩ pull-up on ESP32 GPIO12, added because the pin was used as an SD card data line (SDIO wants pull-ups): MTDI = 1 at reset selects the internal 1.8 V LDO for VDD_SDIO, and a 3.3 V flash browns out.

**How to check.** Decode each strap's latched value from its pulls (part data, `NET-12`) and compare with the mode the project wants (`CFG-2`), defaulting to "boot from flash, normal voltages".

**Fix.** Flip the pull, move the other function off the strap, or burn the eFuse/option byte that overrides the pin (ESP32 `EFUSE_SDIO_FORCE`, ESP32 §3.2).

**References.** ESP32 §3.1-3.2; esptool Boot Mode Selection; AN5096 Table 3.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
