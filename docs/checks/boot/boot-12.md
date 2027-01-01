# `BOOT-12` Boot flash keeps its mode through a processor reset

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on `NET-7`, `NET-8`, `CFG-5` |

**Missing:** processors without a boot chip select or a flash port in the part data, FPGAs among them; eMMC and SD cards as the boot memory.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states, part data.

<!-- berc:facts-end -->

**Looks at.** The flash memory on the boot chip select or the flash port of a processor, by the part data; its reset pin and what drives it; whether anything on the board switches its supply; its size; whether the processor's boot ROM first ends the continuous read of the memory.

**What it catches.** A boot flash that only a power cycle of the whole board resets: it has no reset pin, or one that is open or only pulled up, and its supply is always on.

**Why it matters.** A reset button, a watchdog or a software reset starts the processor again, and not the flash. If the firmware had it in 4-byte address mode, in continuous read or in quad command mode, the flash takes the ROM's first read command for something else, and the processor finds nothing to start from. The board works on the bench, where every start is a power-up, and hangs in the field after the first watchdog reset.

**Example.** A SoC board that boots from QSPI after power-on, and in most cases not after a warm reset, because the 32 MB flash is still in 4-byte mode. The next revision resets the flash at each reboot.

**How to check.** Find out what each reset of the processor does to the flash. A reset pin counts when another chip, a connector or a switch is on its net. `HOLD#`, `RESET#` and IO3 on one pin do not count, because the pin is a data line in quad mode. A memory above 16 MB on the boot chip select is a warning: 3-byte addresses do not reach all of it, and many drivers switch it to 4-byte mode. Up to 16 MB it is a suggestion. So is every memory on a flash port, because the processor may start from an eMMC or an SD card instead. Up to 16 MB nothing is reported where the part data says that the ROM ends continuous read first, as on the RP2040 and the RP2350. Firmware that reads with the 4-byte commands of the memory and leaves the address mode alone is right without a reset: state it with `firmware = "keeps_start_mode"` under `[checks."BOOT-12"]` in the project file.

**Fix.** A package with a dedicated reset pin, such as SOIC-16 in place of WSON-8, driven by the processor's reset output or its reset line. Otherwise a load switch in the supply of the flash that each reset turns off, with time to discharge.

**References.** RocketBoards, Booting from QSPI on the Altera SoC development board (4-byte mode after a warm reset); Raspberry Pi RP-008373-DS-4, section 5.4.8.7 (resetting the RP2350 does not reset attached QSPI devices); Texas Instruments SPRAD21J, section 7.3.3.3; Winbond W25Q256JV, sections 6.1.4 and 6.1.5.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOOT-12"]`, or for one run with `--set BOOT-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOOT-12.firmware` | `unstated` | keeps_start_mode: the firmware reads the boot flash with commands that leave its start mode as it is, 3-byte addresses and no continuous read; unstated: it may use any mode |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-12` reports on it.

### `boot-12_flash_reset`

<div class="berc-sheet" markdown>
![The test schematic boot-12_flash_reset](../../assets/schematics/boot-12_flash_reset.svg#only-light){ width="1310" }
![The test schematic boot-12_flash_reset](../../assets/schematics/boot-12_flash_reset-dark.svg#only-dark){ width="1310" }
</div>

```text
  warning    BOOT-12 #nm6   U2, from which U1 starts, has no reset pin of its own, and nothing switches its supply: a reset of U1 alone leaves it in the mode that the firmware set, and with 4-byte addresses, which a memory above 16 MB needs the ROM may not read it
                            part U2
                            related: net /+3V3, pin U1.60
                            memory size = 32 MB (W25Q256JV-G section 2 p. 5) (partdb builtin:winbond/w25q256jv.toml W25Q256JV)
                            ROM ends continuous read = yes (RP-008373-DS-4 section 5.4.8.7 p. 355, table 462 p. 340) (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            fix: a flash in a package with a reset pin, driven by the processor's reset output or reset line; or a load switch in its supply that each reset turns off; else `firmware = "keeps_start_mode"` under `[checks."BOOT-12"]` in the project file
                            input in1:9932e9c5bbf5c50c
  warning    BOOT-12 #fmh   U4, from which U3 starts, has a reset pin that nothing drives, and nothing switches its supply: a reset of U3 alone leaves it in the mode that the firmware set, and with 4-byte addresses, which a memory above 16 MB needs the ROM may not read it
                            part U4
                            related: net /+3V3, pin U3.60, pin U4.3
                            memory size = 32 MB (W25Q256JV-G section 2 p. 5) (partdb builtin:winbond/w25q256jv.toml W25Q256JV)
                            ROM ends continuous read = yes (RP-008373-DS-4 section 5.4.8.7 p. 355, table 462 p. 340) (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            fix: a flash in a package with a reset pin, driven by the processor's reset output or reset line; or a load switch in its supply that each reset turns off; else `firmware = "keeps_start_mode"` under `[checks."BOOT-12"]` in the project file
                            input in1:9932e9c5bbf5c50c
  suggestion BOOT-12 #gks   U8, from which U7 can start, has no reset pin of its own, and nothing switches its supply: a reset of U7 alone leaves it in the mode that the firmware set, and with continuous read or quad commands the ROM may not read it
                            part U8
                            related: net /+3V3, pin U7.3
                            memory size = 16 MB (W25Q128JV-I section 2 p. 4) (partdb builtin:winbond/w25q128jv.toml W25Q128JV)
                            fix: a flash in a package with a reset pin, driven by the processor's reset output or reset line; or a load switch in its supply that each reset turns off; else `firmware = "keeps_start_mode"` under `[checks."BOOT-12"]` in the project file
                            input in1:b90f5db640dd5192
```

BOOT-12 also fires on the test schematics of other checks: `mem-13_octal_flash_strobe`.

<!-- berc:generated-end -->
