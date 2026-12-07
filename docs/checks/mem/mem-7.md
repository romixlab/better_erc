# `MEM-7` SD host IO voltage vs card mode

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Host bank supply and switching, wanted card mode.

**What it catches.** A design that wants UHS-I speeds (SDR50, DDR50, SDR104) from an SD card while the host's SD pins sit on a fixed 3.3 V supply with no voltage switch transceiver or switchable regulator.

**Why it matters.** Cards start at 3.3 V signalling; UHS-I modes run at 1.8 V, entered through a voltage switch command after which the host must change its IO voltage. A host whose SD pins cannot go to 1.8 V stays at High Speed (25 MB/s) no matter which card is inserted: not a failure, but a board that misses its throughput target, usually found after layout.

**Example.** An STM32H7R/S design that needs 50 MB/s logging: on that line the SDMMC IOs run from VDD (no separate VDDMMC), so AN5200 §1.2 recommends a voltage switch transceiver for UHS-I. Without one, the card stays at High Speed.

**How to check.** The supply of the host's SD bank (`NET-7`) and whether it is a fixed rail (`NET-5`) or comes from a regulator or transceiver with a select line; compare with the bus mode in the project file (`CFG-2`). Only a project that asks for UHS gets the warning.

**Fix.** A voltage switch transceiver between host and card, a host bank on a regulator that the controller switches to 1.8 V, or accept High Speed and write that down.

**References.** AN5200 §1.1 (Figure 4, voltage switch transceiver), §1.2 (H7R/S: transceiver recommended for UHS-I); Wikipedia, SD card "UHS-I", "High Speed"; SD PLS (signal voltage switch).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
