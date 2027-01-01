# `BOOT-13` Reset button or watchdog resets only the processor

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The reset input and the watchdog output of a processor, and the reset inputs of the power manager on the same reset line with which it switches the supplies off and on again, all by the part data (`restart`); the push buttons on these nets.

**What it catches.** A reset button on the processor's reset input and none on the power manager's, and a watchdog output that leads to the reset input of the processor itself, or nowhere.

**Why it matters.** Only the processor starts again. An SD card stays at 1.8 V signalling, the boot flash in its 4-byte mode, and a DRAM or a hung peripheral in whatever state it had, so the ROM does not find what it expects. The button is pressed and the watchdog fires just when something hangs, and then the board stays dead until somebody takes the power away.

**Example.** An i.MX 93 with the button on POR_B. NXP wants the button on PMIC_RST_B of the PCA9451A, and WDOG_ANY wired to the power manager or to a reset IC.

**How to check.** Compare the board with the hardware design guide of the processor. better_erc judges only processors and power managers whose part data names these pins, at present the i.MX 93 with the PCA9451A, and only a pair that shares the reset line. A button on the power manager's input too makes the one on the processor right. A watchdog output that leads to another chip is not judged: it may be a GPIO on this board, or go through a reset IC.

**Fix.** The button on the power manager's reset input. The watchdog output on the power manager's watchdog input, or on a reset IC that acts on it.

**References.** NXP IMX93HDG rev. 1, table 6 items 1 and 3; NXP PCA9451A rev. 2.1, section 7.4 (WDOG_B, PMIC_RST_B, cold reset).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
