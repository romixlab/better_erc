# `BOOT-12` Boot flash keeps its mode through a processor reset

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The flash memory on the boot chip select or the flash port of a processor, by the part data; its reset pin and what drives it; whether anything on the board switches its supply; its size; whether the processor's boot ROM first ends the continuous read of the memory.

**What it catches.** A boot flash that only a power cycle of the whole board resets: it has no reset pin, or one that is open or only pulled up, and its supply is always on.

**Why it matters.** A reset button, a watchdog or a software reset starts the processor again, and not the flash. If the firmware had it in 4-byte address mode, in continuous read or in quad command mode, the flash takes the ROM's first read command for something else, and the processor finds nothing to start from. The board works on the bench, where every start is a power-up, and hangs in the field after the first watchdog reset.

**Example.** A SoC board that boots from QSPI after power-on, and in most cases not after a warm reset, because the 32 MB flash is still in 4-byte mode. The next revision resets the flash at each reboot.

**How to check.** Find out what each reset of the processor does to the flash. A reset pin counts when another chip, a connector or a switch is on its net. `HOLD#`, `RESET#` and IO3 on one pin do not count, because the pin is a data line in quad mode. A memory above 16 MB on the boot chip select is a warning: 3-byte addresses do not reach all of it, and many drivers switch it to 4-byte mode. Up to 16 MB it is a suggestion. So is every memory on a flash port, because the processor may start from an eMMC or an SD card instead. Up to 16 MB nothing is reported where the part data says that the ROM ends continuous read first, as on the RP2040 and the RP2350. Firmware that reads with the 4-byte commands of the memory and leaves the address mode alone is right without a reset: state it with `firmware = "keeps_start_mode"` under `[checks."BOOT-12"]` in the project file.

**Fix.** A package with a dedicated reset pin, such as SOIC-16 in place of WSON-8, driven by the processor's reset output or its reset line. Otherwise a load switch in the supply of the flash that each reset turns off, with time to discharge.

**References.** RocketBoards, Booting from QSPI on the Altera SoC development board (4-byte mode after a warm reset); Raspberry Pi RP-008373-DS-4, section 5.4.8.7 (resetting the RP2350 does not reset attached QSPI devices); Texas Instruments SPRAD21J, section 7.3.3.3; Winbond W25Q256JV, sections 6.1.4 and 6.1.5.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
