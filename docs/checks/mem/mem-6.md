# `MEM-6` eMMC VCCQ on another voltage than the host IO bank, or RST_n without a pull-up

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Rail voltages, host SD/MMC bank supply, eMMC pins.

**What it catches.** An eMMC whose VCCQ (IO supply) differs from the supply of the host pins it talks to (1.8 V VCCQ against a 3.3 V host bank, or the reverse), and an eMMC RST_n pin left floating.

**Why it matters.** The eMMC's IO cells run from VCCQ. A 3.3 V host driving a 1.8 V VCCQ part pushes current through its input clamp diodes into VCCQ and stresses the inputs; a 1.8 V host reading a 3.3 V part sees highs far above its own rail. Neither works reliably. RST_n is ignored while the `RST_n_FUNCTION` field is 0 (the default), but that field is write-once: once a bootloader enables it (`mmc rst-function`), a floating RST_n becomes a live reset input forever, and a board that worked for years starts resetting its storage at random.

**Example.** An STM32H743 with an 8 GB eMMC on SDMMC1: the eMMC's VCCQ comes from the board's +1V8 rail for HS200, while the MCU's VDDMMC pin (the separate supply of the SDMMC pads) is left tied to VDD = 3.3 V. The host drives 3.3 V into 1.8 V IOs.

**How to check.** Find the eMMC by pin function (VCCQ, VCC, CMD, DAT, RST_n); take the VCCQ rail voltage (`NET-5`); find the host pins on CMD/CLK/DAT and the supply of their IO bank (`NET-7`); compare. RST_n must reach a pull-up to VCCQ or a host GPIO with a defined reset level.

**Fix.** Feed the host's SD/MMC bank from the eMMC's VCCQ rail (or VCCQ from the host bank's rail); 10 kΩ pull-up from RST_n to VCCQ, or drive it from a host reset output.

**References.** JESD84-B51 (VCCQ, RST_n); AN5200 §1.1 (VDDMMC as independent supply of the SD I/Os); U-Boot mmc (`RST_n_FUNCTION`, "a write-once field", default disabled).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
