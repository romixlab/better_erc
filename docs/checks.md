# The check catalogue

This page lists every check better_erc has or plans, by category: one line per check with its ID, severity and title. Use it to see what better_erc looks for, or to find the check behind an ID in a report. Each line links to the check's own page, which explains what it catches, why it matters, an example, the fix and references.

## How to read a line

A line looks like this:

- <a class="berc-done"></a>⚠️ `I2C-9` I2C pull-up outside the recommended range ≈ I2C-8 · impl: easy (NET-4, IMP-6) · 📖

Read it from left to right:

1. **Status.** The line's bullet tells how far better_erc implements the check. A check counts as done only when a test schematic proves it, because a check without one can break unnoticed:

    | Bullet | Status | Meaning |
    |---|---|---|
    | <span class="berc-dot berc-done">●</span> green, filled | done | better_erc runs the check, and a test schematic shows what it finds |
    | <span class="berc-dot berc-in-progress">◐</span> yellow, half | in progress | the code exists but lacks part of the check, or has no test schematic yet; the check's page says what is missing |
    | <span class="berc-dot berc-planned">○</span> red, hollow | planned | better_erc has no code for the check yet |

2. **Severity.** What a finding of this check means for the board:

    | Mark | Severity | Meaning |
    |---|---|---|
    | 🛑 | error | the board will not work or gets damaged |
    | ⚠️ | warning | a risk or a thin margin, depending on the design |
    | 💡 | suggestion | debug aids, tidiness, conventions |
    | ℹ️ | info | worth knowing, not a fix to make |

3. **ID.** The category and a number. An ID is never renumbered or reused, so a waiver, a baseline or a CI rule that names it stays valid.
4. **Title.** The one thing the check finds wrong, in at most 60 characters; the details are on the check's page. A `≈` after it names a check that overlaps; better_erc reports one finding where both would fire.
5. **Tier.** How hard the check is to implement without an LLM, with the [FEATURES.md](https://github.com/romixlab/better_erc/blob/main/FEATURES.md) items it depends on in parentheses:

    | Tier | What the check needs |
    |---|---|
    | `easy` | the netlist alone: connectivity, pin types, part classes and values |
    | `mid` | part data built or read first (pin roles, MPN decoding, thresholds, packages), or a project setting |
    | `hard` | analysis better_erc does not have yet: power states, signals through FETs and translators, per-family datasheet rules, layout geometry |
    | `judgement` | not a rule: a person or an LLM reads intent or a datasheet's prose, and better_erc lists candidates |

6. **📖** opens the check's page.

`berc checks list --project PATH` shows which of these checks run on a design. A planned check, or one whose data a design lacks, is listed as not run in the report; the [review checklist](review-checklist.md) covers it by hand.

## How far the catalogue is implemented

The catalogue lists the checks better_erc plans, not only the ones it has, so the counts below show how much of it runs today. The checks arrive tier by tier: each tier has the release that plans to finish it as its goal. The Done column is the share of a row's checks that are done.

<!-- berc:status (written by `just book` from the check registry, the test schematics and features/) -->

Of the 711 checks in the catalogue, better_erc runs 689. By status: 458 done, 231 in progress and 22 planned.

| Tier | Goal | <span class="berc-dot berc-done">●</span> done | <span class="berc-dot berc-in-progress">◐</span> in progress | <span class="berc-dot berc-planned">○</span> planned | Total | Done |
|---|---|---|---|---|---|---|
| `easy` | v0.5 | 152 | 7 | 1 | 160 | 95 % |
| `mid` | v0.6 | 280 | 145 | 5 | 430 | 65 % |
| `hard` | v0.7 | 22 | 60 | 16 | 98 | 22 % |
| `judgement` | v0.7 | 4 | 19 | 0 | 23 | 17 % |
| all | | 458 | 231 | 22 | 711 | 64 % |

| Category | <span class="berc-dot berc-done">●</span> done | <span class="berc-dot berc-in-progress">◐</span> in progress | <span class="berc-dot berc-planned">○</span> planned | Total | Done |
|---|---|---|---|---|---|
| [PIN - Power input and output protection](checks/pin/index.md) | 13 | 6 | 0 | 19 | 68 % |
| [RAIL - Rails and regulators](checks/rail/index.md) | 21 | 6 | 0 | 27 | 77 % |
| [DEC - Decoupling and datasheet passives](checks/dec/index.md) | 13 | 1 | 0 | 14 | 92 % |
| [SEQ - Sequencing, enables, inrush, discharge](checks/seq/index.md) | 9 | 5 | 0 | 14 | 64 % |
| [GND - Grounds and isolation](checks/gnd/index.md) | 5 | 2 | 0 | 7 | 71 % |
| [DRV - MOSFETs, switches and drivers](checks/drv/index.md) | 21 | 5 | 0 | 26 | 80 % |
| [BAT - Batteries and chargers](checks/bat/index.md) | 7 | 1 | 0 | 8 | 87 % |
| [SHORT - Shorts and net collisions](checks/short/index.md) | 9 | 3 | 0 | 12 | 75 % |
| [WIRE - Connectivity hygiene](checks/wire/index.md) | 19 | 0 | 0 | 19 | 100 % |
| [BKF - Backfeed between power domains](checks/bkf/index.md) | 5 | 7 | 0 | 12 | 41 % |
| [LEAK - Leakage and low power](checks/leak/index.md) | 5 | 2 | 0 | 7 | 71 % |
| [LVL - Logic levels and IO banks](checks/lvl/index.md) | 12 | 4 | 0 | 16 | 75 % |
| [IO - Default states and pulls](checks/io/index.md) | 20 | 1 | 0 | 21 | 95 % |
| [LOGIC - Pin logic and fan-out](checks/logic/index.md) | 5 | 3 | 0 | 8 | 62 % |
| [MUX - Pin functions](checks/mux/index.md) | 5 | 4 | 0 | 9 | 55 % |
| [BOOT - Boot modes and strapping pins](checks/boot/index.md) | 1 | 12 | 0 | 13 | 7 % |
| [CLK - Clocks and reset](checks/clk/index.md) | 18 | 4 | 0 | 22 | 81 % |
| [I2C - I2C](checks/i2c/index.md) | 17 | 5 | 0 | 22 | 77 % |
| [SER - UART, SPI, CAN, RS-485, LVDS and whole-bus checks](checks/ser/index.md) | 19 | 6 | 0 | 25 | 76 % |
| [ETH - Ethernet](checks/eth/index.md) | 6 | 8 | 0 | 14 | 42 % |
| [MEM - Memory (DDR, eMMC, SD, flash)](checks/mem/index.md) | 7 | 6 | 0 | 13 | 53 % |
| [HS - High speed](checks/hs/index.md) | 7 | 10 | 0 | 17 | 41 % |
| [RF - RF](checks/rf/index.md) | 5 | 4 | 0 | 9 | 55 % |
| [USB - USB and Type-C](checks/usb/index.md) | 18 | 2 | 0 | 20 | 90 % |
| [CONN - Connector protection and pinout](checks/conn/index.md) | 18 | 3 | 0 | 21 | 85 % |
| [ANA - Analog and sensing](checks/ana/index.md) | 17 | 10 | 0 | 27 | 62 % |
| [RATE - Ratings and derating](checks/rate/index.md) | 16 | 16 | 0 | 32 | 50 % |
| [PAS - Passive selection: technology vs where it sits](checks/pas/index.md) | 2 | 41 | 0 | 43 | 4 % |
| [ERR - Known errata](checks/err/index.md) | 0 | 1 | 0 | 1 | 0 % |
| [DBG - Debug access, indicators, rework options](checks/dbg/index.md) | 19 | 9 | 0 | 28 | 67 % |
| [TEST - Test points and testability](checks/test/index.md) | 11 | 0 | 0 | 11 | 100 % |
| [BOM - BOM hygiene](checks/bom/index.md) | 19 | 5 | 0 | 24 | 79 % |
| [NAME - Naming and conventions](checks/name/index.md) | 11 | 2 | 0 | 13 | 84 % |
| [DRAW - Drawing style](checks/draw/index.md) | 53 | 5 | 0 | 58 | 91 % |
| [LIB - Library, symbols and footprints](checks/lib/index.md) | 19 | 12 | 1 | 32 | 59 % |
| [LAY - Layout, placement and fabrication](checks/lay/index.md) | 6 | 20 | 21 | 47 | 12 % |

<!-- berc:status-end -->

## Adding a check to the catalogue

- One check names one concern, so a finding, a waiver, a test schematic and the code each map to one ID. An entry that grows several concerns is split: the old ID keeps its first concern, the others get new numbers, and a `<!-- split ... -->` comment on the old entry names them.
- A new check takes the next free number of its category.
- A mistake that a review missed and assembly or bring-up found becomes a new check, so the list grows from real failures.
- [Developing better_erc](development.md#adding-a-check) covers the code, the page and the test schematic.

## Power

### 🛡️ PIN - Power input and output protection
- <a id="pin-1" class="berc-done"></a>⚠️ `PIN-1` No reverse polarity protection on a power input · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-1.md) <!-- CHK-59; split 21 Oct 2026: PIN-4, PIN-5, PIN-6 -->
- <a id="pin-2" class="berc-in-progress"></a>⚠️ `PIN-2` Fast-blow fuse where inrush is expected · impl: mid (NET-5, RPT-1) · [📖](checks/pin/pin-2.md) <!-- CHK-136; split 21 Oct 2026: PIN-7 -->
- <a id="pin-3" class="berc-done"></a>⚠️ `PIN-3` Connector power output without short or overload protection · impl: easy (NET-5) · [📖](checks/pin/pin-3.md) <!-- CHK-111 -->
- <a id="pin-4" class="berc-done"></a>⚠️ `PIN-4` No overcurrent protection on a power input · impl: easy (NET-5) · [📖](checks/pin/pin-4.md) <!-- from PIN-1 -->
- <a id="pin-5" class="berc-done"></a>⚠️ `PIN-5` No overvoltage protection on a power input · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-5.md) <!-- from PIN-1 -->
- <a id="pin-6" class="berc-done"></a>💡 `PIN-6` No input filter on a power input · impl: easy (NET-5) · [📖](checks/pin/pin-6.md) <!-- from PIN-1 -->
- <a id="pin-7" class="berc-in-progress"></a>⚠️ `PIN-7` Fuse rating does not fit the expected current · impl: hard (NET-8, RPT-2, CFG-2) · [📖](checks/pin/pin-7.md) <!-- from PIN-2 -->
- <a id="pin-8" class="berc-done"></a>🛑 `PIN-8` TVS standoff voltage below the input's operating maximum · impl: mid (NET-5, CFG-2) · [📖](checks/pin/pin-8.md) <!-- 21 Oct 2026 -->
- <a id="pin-9" class="berc-done"></a>⚠️ `PIN-9` TVS clamps above the absolute maximum of what it protects · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-9.md) <!-- 21 Oct 2026 -->
- <a id="pin-10" class="berc-in-progress"></a>⚠️ `PIN-10` Polyfuse holds less than the load, or drops an accurate rail · impl: mid (CFG-2, RPT-2) · [📖](checks/pin/pin-10.md) <!-- 21 Oct 2026 -->
- <a id="pin-11" class="berc-in-progress"></a>⚠️ `PIN-11` Fuse or polyfuse rated above the connector, cable or trace · impl: mid (CFG-2) · [📖](checks/pin/pin-11.md) <!-- 21 Oct 2026 -->
- <a id="pin-12" class="berc-done"></a>🛑 `PIN-12` Two power sources on one net without ORing · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-12.md) <!-- 21 Oct 2026 -->
- <a id="pin-13" class="berc-done"></a>💡 `PIN-13` Series diode as reverse protection on an input over 1 A · impl: mid (CFG-2, RPT-2) · [📖](checks/pin/pin-13.md) <!-- 21 Oct 2026 -->
- <a id="pin-14" class="berc-done"></a>⚠️ `PIN-14` No bulk capacitance on a cable-fed or hot-plugged input · impl: mid (CFG-2, RPT-1) · [📖](checks/pin/pin-14.md) <!-- 21 Oct 2026 -->
- <a id="pin-15" class="berc-done"></a>⚠️ `PIN-15` Fuse voltage rating below the supply voltage · impl: mid (NET-5, CFG-2) · [📖](checks/pin/pin-15.md) <!-- 21 Oct 2026 -->
- <a id="pin-16" class="berc-in-progress"></a>⚠️ `PIN-16` No undervoltage lockout on an input whose source can sag · impl: mid (CFG-2, NET-7) · [📖](checks/pin/pin-16.md) <!-- 21 Oct 2026 -->
- <a id="pin-17" class="berc-done"></a>🛑 `PIN-17` PMOS reverse-polarity switch with a wrong gate voltage ≈ DRV-10 · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-17.md) <!-- 21 Oct 2026 -->
- <a id="pin-18" class="berc-in-progress"></a>🛑 `PIN-18` Supply too low for a function that is used · impl: mid (NET-7, CFG-2) · [📖](checks/pin/pin-18.md) <!-- 1 Jan 2027 -->
- <a id="pin-19" class="berc-done"></a>⚠️ `PIN-19` Joined pins of one part on different nets · impl: mid (NET-5, NET-7) · [📖](checks/pin/pin-19.md) <!-- 1 Jan 2027 -->

### 🔋 RAIL - Rails and regulators
- <a id="rail-1" class="berc-done"></a>🛑 `RAIL-1` Power input pin not powered · impl: easy (NET-5) · [📖](checks/rail/rail-1.md) <!-- CHK-69 -->
- <a id="rail-2" class="berc-done"></a>🛑 `RAIL-2` Feedback divider gives another voltage than the net states ≈ RAIL-3 · impl: mid (NET-5, NET-7, RPT-6) · [📖](checks/rail/rail-2.md) <!-- CHK-87 -->
- <a id="rail-3" class="berc-done"></a>⚠️ `RAIL-3` Net name states a wrong voltage · impl: mid (NET-5, RPT-6) · [📖](checks/rail/rail-3.md) <!-- CHK-142 -->
- <a id="rail-4" class="berc-in-progress"></a>🛑 `RAIL-4` Fixed-output regulator gives another voltage than stated ≈ RAIL-3 · impl: mid (NET-5, NET-7) · [📖](checks/rail/rail-4.md) <!-- 21 Oct 2026 -->
- <a id="rail-5" class="berc-done"></a>🛑 `RAIL-5` Power net with loads but no source ≈ RAIL-1 · impl: easy (NET-5) · [📖](checks/rail/rail-5.md) <!-- 21 Oct 2026 -->
- <a id="rail-6" class="berc-in-progress"></a>⚠️ `RAIL-6` Current-limit resistor does not give the stated limit · impl: hard (NET-7, CFG-2) · [📖](checks/rail/rail-6.md) <!-- 21 Oct 2026 -->
- <a id="rail-7" class="berc-done"></a>⚠️ `RAIL-7` Feedback divider impedance outside the datasheet range · impl: mid (NET-7, RPT-6) · [📖](checks/rail/rail-7.md) <!-- 21 Oct 2026 -->
- <a id="rail-8" class="berc-done"></a>⚠️ `RAIL-8` LDO output capacitor outside what its stability needs · impl: mid (NET-7, RPT-1) · [📖](checks/rail/rail-8.md) <!-- 21 Oct 2026 -->
- <a id="rail-9" class="berc-done"></a>🛑 `RAIL-9` LDO headroom below its dropout at load · impl: mid (NET-5, NET-7, CFG-2, RPT-5) · [📖](checks/rail/rail-9.md) <!-- 21 Oct 2026 -->
- <a id="rail-10" class="berc-done"></a>🛑 `RAIL-10` Bootstrap capacitor of a regulator missing or off value · impl: mid (NET-7) · [📖](checks/rail/rail-10.md) <!-- 21 Oct 2026 -->
- <a id="rail-11" class="berc-done"></a>⚠️ `RAIL-11` Feedback divider senses the wrong node · impl: mid (NET-5, NET-7) · [📖](checks/rail/rail-11.md) <!-- 21 Oct 2026 -->
- <a id="rail-12" class="berc-done"></a>⚠️ `RAIL-12` Conversion ratio out of reach at the switching frequency · impl: mid (NET-7, CFG-2) · [📖](checks/rail/rail-12.md) <!-- 21 Oct 2026 -->
- <a id="rail-13" class="berc-in-progress"></a>⚠️ `RAIL-13` Boost converter passes its input through when disabled · impl: hard (NET-6, NET-7, NET-8) · [📖](checks/rail/rail-13.md) <!-- 21 Oct 2026 -->
- <a id="rail-14" class="berc-in-progress"></a>⚠️ `RAIL-14` PGOOD output without a pull-up to a rail that is up · impl: mid (NET-7, NET-8) · [📖](checks/rail/rail-14.md) <!-- 21 Oct 2026 -->
- <a id="rail-15" class="berc-done"></a>🛑 `RAIL-15` Enable pin above its maximum or below its high threshold · impl: mid (NET-5, NET-7) · [📖](checks/rail/rail-15.md) <!-- 21 Oct 2026 -->
- <a id="rail-16" class="berc-done"></a>🛑 `RAIL-16` Soft-start, compensation or timing pin without its parts ≈ GND-5 · impl: mid (NET-7) · [📖](checks/rail/rail-16.md) <!-- 21 Oct 2026 -->
- <a id="rail-17" class="berc-done"></a>🛑 `RAIL-17` Regulator configuration pin floating · impl: mid (NET-7) · [📖](checks/rail/rail-17.md) <!-- 21 Oct 2026 -->
- <a id="rail-18" class="berc-done"></a>🛑 `RAIL-18` Two regulator outputs tied together · impl: easy (NET-5) · [📖](checks/rail/rail-18.md) <!-- 21 Oct 2026 -->
- <a id="rail-19" class="berc-done"></a>💡 `RAIL-19` Analog supply on the digital rail without a filter · impl: easy (NET-5) · [📖](checks/rail/rail-19.md) <!-- 21 Oct 2026 -->
- <a id="rail-20" class="berc-done"></a>⚠️ `RAIL-20` Reference input without decoupling, or from a noisy rail · impl: mid (NET-5, NET-7, RPT-1) · [📖](checks/rail/rail-20.md) <!-- 21 Oct 2026 -->
- <a id="rail-21" class="berc-in-progress"></a>⚠️ `RAIL-21` Regulator output capacitance outside its range when derated · impl: mid (NET-7, RPT-1) · [📖](checks/rail/rail-21.md) <!-- 21 Oct 2026 -->
- <a id="rail-22" class="berc-done"></a>⚠️ `RAIL-22` Inductor value outside the datasheet range · impl: mid (NET-7, RPT-3) · [📖](checks/rail/rail-22.md) <!-- 21 Oct 2026 -->
- <a id="rail-23" class="berc-in-progress"></a>⚠️ `RAIL-23` Regulator symbol shared by siblings of different voltage ≈ RAIL-2, RAIL-4 · impl: mid (NET-5, NET-7, RPT-6) · [📖](checks/rail/rail-23.md) <!-- 21 Oct 2026 -->
- <a id="rail-24" class="berc-done"></a>🛑 `RAIL-24` Regulator EN pin floating without an internal pull · impl: mid (NET-7, NET-9) · [📖](checks/rail/rail-24.md) <!-- 21 Oct 2026 -->
- <a id="rail-25" class="berc-done"></a>⚠️ `RAIL-25` Input range below the regulator's minimum Vin or UVLO ≈ RATE-12 · impl: mid (NET-5, NET-7, CFG-2) · [📖](checks/rail/rail-25.md) <!-- 21 Oct 2026 -->
- <a id="rail-26" class="berc-done"></a>⚠️ `RAIL-26` Asynchronous converter without a Schottky rectifier · impl: mid (NET-6, NET-7) · [📖](checks/rail/rail-26.md) <!-- 21 Oct 2026 -->
- <a id="rail-27" class="berc-done"></a>⚠️ `RAIL-27` Power selector without a default state · impl: mid (NET-5, NET-7) · [📖](checks/rail/rail-27.md) <!-- 1 Jan 2027 -->

### 🧱 DEC - Decoupling and datasheet passives
- <a id="dec-1" class="berc-done"></a>⚠️ `DEC-1` No decoupling capacitor on a power net · impl: easy (NET-5) · [📖](checks/dec/dec-1.md) <!-- CHK-26 -->
- <a id="dec-2" class="berc-done"></a>💡 `DEC-2` Decoupling values differ from the recommended ones · impl: mid (NET-7, RPT-1) · [📖](checks/dec/dec-2.md) <!-- CHK-184 -->
- <a id="dec-3" class="berc-done"></a>🛑 `DEC-3` STM32 VCAP pin without its 2.2 µF ceramic capacitor ≈ GND-5 · impl: mid (NET-7) · [📖](checks/dec/dec-3.md) <!-- CHK-196 -->
- <a id="dec-4" class="berc-done"></a>💡 `DEC-4` Ferrite bead in series with a supply · impl: easy (NET-5) · [📖](checks/dec/dec-4.md) <!-- CHK-82 -->
- <a id="dec-5" class="berc-done"></a>🛑 `DEC-5` Datasheet filter or bypass capacitor missing or off value ≈ GND-5 · impl: mid (NET-7) · [📖](checks/dec/dec-5.md) <!-- 21 Oct 2026 -->
- <a id="dec-6" class="berc-in-progress"></a>⚠️ `DEC-6` Bulk capacitance on a rail below what it needs · impl: mid (RPT-1, NET-5, CFG-2) · [📖](checks/dec/dec-6.md) <!-- 21 Oct 2026 -->
- <a id="dec-7" class="berc-done"></a>⚠️ `DEC-7` Fewer decoupling capacitors than power pins · impl: easy (NET-5) · [📖](checks/dec/dec-7.md) <!-- 21 Oct 2026 -->
- <a id="dec-8" class="berc-done"></a>⚠️ `DEC-8` Decoupling only on the source side of a filter or resistor ≈ DEC-1 · impl: easy (NET-5) · [📖](checks/dec/dec-8.md) <!-- 21 Oct 2026 -->
- <a id="dec-9" class="berc-done"></a>⚠️ `DEC-9` Ferrite bead in series with a high-current rail · impl: mid (CFG-2, RPT-2) · [📖](checks/dec/dec-9.md) <!-- 21 Oct 2026 -->
- <a id="dec-10" class="berc-done"></a>🛑 `DEC-10` Bypass capacitor on the IC's power pin but not on the rail · impl: easy (netlist) · [📖](checks/dec/dec-10.md) <!-- 21 Oct 2026 -->
- <a id="dec-11" class="berc-done"></a>💡 `DEC-11` Parallel ceramic capacitors a decade apart · impl: easy (IMP-6, NET-5) · [📖](checks/dec/dec-11.md) <!-- 21 Oct 2026 -->
- <a id="dec-12" class="berc-done"></a>🛑 `DEC-12` Polarized capacitor connected the wrong way round · impl: easy (NET-5) · [📖](checks/dec/dec-12.md) <!-- 21 Oct 2026 -->
- <a id="dec-13" class="berc-done"></a>⚠️ `DEC-13` Datasheet bias or set resistor missing, off or too loose ≈ DEC-5 · impl: mid (NET-7) · [📖](checks/dec/dec-13.md) <!-- 21 Oct 2026 -->
- <a id="dec-14" class="berc-done"></a>🛑 `DEC-14` Capacitor bank whose common node has no ground · impl: easy (NET-5) · [📖](checks/dec/dec-14.md) <!-- 1 Jan 2027 -->

### ⏯️ SEQ - Sequencing, enables, inrush, discharge
- <a id="seq-1" class="berc-in-progress"></a>⚠️ `SEQ-1` Power sequence that causes faults at power on or off · impl: judgement (NET-8) · [📖](checks/seq/seq-1.md) <!-- CHK-135 -->
- <a id="seq-2" class="berc-done"></a>🛑 `SEQ-2` Regulator enabled by its own output never starts · impl: mid (NET-7, NET-5) · [📖](checks/seq/seq-2.md) <!-- CHK-199 -->
- <a id="seq-3" class="berc-done"></a>⚠️ `SEQ-3` SD card supply without inrush limiting ≈ SEQ-6 · impl: mid (NET-7, NET-5) · [📖](checks/seq/seq-3.md) <!-- CHK-76 -->
- <a id="seq-4" class="berc-in-progress"></a>⚠️ `SEQ-4` Soft start too fast for its load, or too slow for its MOSFET · impl: hard (NET-10, CFG-2) · [📖](checks/seq/seq-4.md) <!-- CHK-131 -->
- <a id="seq-5" class="berc-done"></a>⚠️ `SEQ-5` High-voltage net without a discharge resistor · impl: easy (NET-5) · [📖](checks/seq/seq-5.md) <!-- CHK-137 -->
- <a id="seq-6" class="berc-in-progress"></a>⚠️ `SEQ-6` Power switch turning hard on into a capacitive load · impl: hard (NET-10, CFG-2) · [📖](checks/seq/seq-6.md) <!-- 21 Oct 2026 -->
- <a id="seq-7" class="berc-in-progress"></a>⚠️ `SEQ-7` Supply order of a multi-rail part not enforced · impl: hard (NET-8, NET-7) · [📖](checks/seq/seq-7.md) <!-- 21 Oct 2026 -->
- <a id="seq-8" class="berc-done"></a>⚠️ `SEQ-8` Reset of a multi-rail part released by an RC alone · impl: mid (NET-7) · [📖](checks/seq/seq-8.md) <!-- 21 Oct 2026 -->
- <a id="seq-9" class="berc-in-progress"></a>💡 `SEQ-9` Rail not discharged at power-off for a part that needs it · impl: judgement (NET-8) · [📖](checks/seq/seq-9.md) <!-- 21 Oct 2026 -->
- <a id="seq-10" class="berc-done"></a>💡 `SEQ-10` Switch that no listed state changes · impl: hard (NET-29) · [📖](checks/seq/seq-10.md) <!-- 24 Dec 2026 -->
- <a id="seq-11" class="berc-done"></a>⚠️ `SEQ-11` Supervisor threshold wrong for its rail or load · impl: mid (NET-7, CFG-2) · [📖](checks/seq/seq-11.md) <!-- 1 Jan 2027 -->
- <a id="seq-12" class="berc-done"></a>⚠️ `SEQ-12` Supervisor or watchdog output that resets nothing · impl: mid (NET-7) · [📖](checks/seq/seq-12.md) <!-- 1 Jan 2027 -->
- <a id="seq-13" class="berc-done"></a>🛑 `SEQ-13` Supplies of one part at levels that do not go together · impl: mid (NET-7, CFG-2) · [📖](checks/seq/seq-13.md) <!-- 1 Jan 2027 -->
- <a id="seq-14" class="berc-done"></a>⚠️ `SEQ-14` Supply ramp outside what the part allows · impl: mid (NET-7, NET-8, CFG-2) · [📖](checks/seq/seq-14.md) <!-- 1 Jan 2027 -->

### 🌐 GND - Grounds and isolation
- <a id="gnd-1" class="berc-done"></a>⚠️ `GND-1` Split grounds without an isolated circuit · impl: mid (NET-5, NET-7) · [📖](checks/gnd/gnd-1.md) <!-- CHK-60 -->
- <a id="gnd-2" class="berc-in-progress"></a>💡 `GND-2` No Y capacitor between isolated grounds · impl: mid (NET-5, NET-7) · [📖](checks/gnd/gnd-2.md) <!-- CHK-92 -->
- <a id="gnd-3" class="berc-done"></a>⚠️ `GND-3` Analog and digital ground joined more than once, or never · impl: easy (NET-5) · [📖](checks/gnd/gnd-3.md) <!-- 21 Oct 2026 -->
- <a id="gnd-4" class="berc-done"></a>🛑 `GND-4` Net crossing an isolation barrier · impl: mid (NET-7, NET-5) · [📖](checks/gnd/gnd-4.md) <!-- 21 Oct 2026 -->
- <a id="gnd-5" class="berc-done"></a>🛑 `GND-5` Non-isolated part or structure spanning the barrier · impl: mid (NET-7, NET-5) · [📖](checks/gnd/gnd-5.md) <!-- 21 Oct 2026 -->
- <a id="gnd-6" class="berc-in-progress"></a>💡 `GND-6` Isolation rating below the voltage across the barrier · impl: mid (CFG-2, NET-7) · [📖](checks/gnd/gnd-6.md) <!-- 21 Oct 2026 -->
- <a id="gnd-7" class="berc-done"></a>⚠️ `GND-7` Connector shield or case not bonded to the right ground ≈ USB-4 · impl: easy (NET-5) · [📖](checks/gnd/gnd-7.md) <!-- 21 Oct 2026 -->

### 🎚️ DRV - MOSFETs, switches and drivers
- <a id="drv-1" class="berc-done"></a>🛑 `DRV-1` MOSFET gate threshold too high for its drive level · impl: mid (NET-7, NET-5) · [📖](checks/drv/drv-1.md) <!-- CHK-30 -->
- <a id="drv-2" class="berc-done"></a>🛑 `DRV-2` High-side MOSFET driven incorrectly · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-2.md) <!-- CHK-126 -->
- <a id="drv-3" class="berc-done"></a>⚠️ `DRV-3` PWM from an MCU or SoC pin drives a transistor directly · impl: mid (NET-7, NET-12) · [📖](checks/drv/drv-3.md) <!-- CHK-61 -->
- <a id="drv-4" class="berc-in-progress"></a>⚠️ `DRV-4` Too many gates for one driver's charge pump · impl: mid (NET-7, CFG-5) · [📖](checks/drv/drv-4.md) <!-- CHK-132 -->
- <a id="drv-5" class="berc-done"></a>⚠️ `DRV-5` MOSFET inverter without a gate resistor · impl: easy (netlist) · [📖](checks/drv/drv-5.md) <!-- CHK-215 -->

    Glitches possible on turn off, Miller capacitance, rM

- <a id="drv-6" class="berc-done"></a>🛑 `DRV-6` MOSFET pair not back to back · impl: easy (netlist (FET pin names, channel type from the symbol)) · [📖](checks/drv/drv-6.md) <!-- CHK-178 -->
- <a id="drv-7" class="berc-done"></a>⚠️ `DRV-7` No snubber on a half-bridge output · impl: easy (NET-6) · [📖](checks/drv/drv-7.md) <!-- CHK-127 -->
- <a id="drv-8" class="berc-in-progress"></a>🛑 `DRV-8` Open-loop flyback without a minimum load · impl: mid (NET-5, CFG-5) · [📖](checks/drv/drv-8.md) <!-- CHK-140 -->
- <a id="drv-9" class="berc-done"></a>🛑 `DRV-9` Relay without a flyback diode · impl: easy (netlist) · [📖](checks/drv/drv-9.md) <!-- CHK-103 -->
- <a id="drv-10" class="berc-done"></a>🛑 `DRV-10` Gate drive beyond Vgs(max) · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-10.md) <!-- 21 Oct 2026 -->
- <a id="drv-11" class="berc-done"></a>🛑 `DRV-11` MOSFET body diode conducts in the off state · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-11.md) <!-- 21 Oct 2026 -->
- <a id="drv-12" class="berc-done"></a>🛑 `DRV-12` BJT base driven from a logic pin without a base resistor · impl: easy (netlist) · [📖](checks/drv/drv-12.md) <!-- 21 Oct 2026 -->
- <a id="drv-13" class="berc-done"></a>⚠️ `DRV-13` Low-side switch under a load with ground-referenced signals · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-13.md) <!-- 21 Oct 2026 -->
- <a id="drv-14" class="berc-done"></a>⚠️ `DRV-14` Inductive load switched without a freewheel path ≈ DRV-9 · impl: easy (netlist (CFG-2 for loads behind connectors)) · [📖](checks/drv/drv-14.md) <!-- 21 Oct 2026 -->
- <a id="drv-15" class="berc-in-progress"></a>⚠️ `DRV-15` Half bridge driven without dead time · impl: hard (NET-6, NET-10, RPT-14) · [📖](checks/drv/drv-15.md) <!-- 21 Oct 2026 -->
- <a id="drv-16" class="berc-done"></a>🛑 `DRV-16` Gate driver bootstrap diode or capacitor missing · impl: mid (NET-7, CFG-5) · [📖](checks/drv/drv-16.md) <!-- 21 Oct 2026 -->
- <a id="drv-17" class="berc-done"></a>🛑 `DRV-17` LED without a series resistor or current limit · impl: easy (NET-5) · [📖](checks/drv/drv-17.md) <!-- 21 Oct 2026 -->
- <a id="drv-18" class="berc-done"></a>🛑 `DRV-18` LED forward voltage above its rail · impl: mid (NET-5, CFG-5) · [📖](checks/drv/drv-18.md) <!-- 21 Oct 2026 -->
- <a id="drv-19" class="berc-done"></a>💡 `DRV-19` No gate resistor between a gate driver and a MOSFET · impl: mid (NET-7) · [📖](checks/drv/drv-19.md) <!-- 21 Oct 2026 -->
- <a id="drv-20" class="berc-done"></a>⚠️ `DRV-20` Rds(on) only specified above the available gate voltage ≈ DRV-1 · impl: mid (NET-7, NET-5) · [📖](checks/drv/drv-20.md) <!-- 21 Oct 2026 -->
- <a id="drv-21" class="berc-in-progress"></a>⚠️ `DRV-21` MOSFET gate held near its threshold · impl: mid (NET-5, NET-7, CFG-5) · [📖](checks/drv/drv-21.md) <!-- 23 Dec 2026 -->
- <a id="drv-22" class="berc-done"></a>💡 `DRV-22` Parallel LEDs share one resistor ≈ DRV-17 · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-22.md) <!-- 1 Jan 2027 -->
- <a id="drv-23" class="berc-done"></a>💡 `DRV-23` Parallel MOSFETs without a gate resistor each ≈ DRV-19 · impl: mid (NET-5, NET-7) · [📖](checks/drv/drv-23.md) <!-- 1 Jan 2027 -->
- <a id="drv-24" class="berc-done"></a>⚠️ `DRV-24` Motor energy with no way out of the supply ≈ DRV-14 · impl: hard (NET-5, NET-7, CFG-2) · [📖](checks/drv/drv-24.md) <!-- 1 Jan 2027 -->
- <a id="drv-25" class="berc-in-progress"></a>⚠️ `DRV-25` Relay contact loaded beyond its rating · impl: mid (CFG-5, CFG-2, NET-5) · [📖](checks/drv/drv-25.md) <!-- 1 Jan 2027 -->
- <a id="drv-26" class="berc-done"></a>⚠️ `DRV-26` Changeover contact between a supply and ground · impl: easy (NET-5, CFG-5) · [📖](checks/drv/drv-26.md) <!-- 1 Jan 2027 -->

### 🔋 BAT - Batteries and chargers
- <a id="bat-1" class="berc-done"></a>🛑 `BAT-1` Rechargeable lithium cell without protection · impl: mid (NET-7, CFG-2) · [📖](checks/bat/bat-1.md) <!-- 21 Oct 2026 -->
- <a id="bat-2" class="berc-done"></a>⚠️ `BAT-2` Charger thermistor pin floating or tied wrong · impl: mid (NET-7) · [📖](checks/bat/bat-2.md) <!-- 21 Oct 2026 -->
- <a id="bat-3" class="berc-done"></a>⚠️ `BAT-3` Charger without power path, system load on the battery · impl: mid (NET-5, NET-7) · [📖](checks/bat/bat-3.md) <!-- 21 Oct 2026 -->
- <a id="bat-4" class="berc-done"></a>🛑 `BAT-4` Primary cell with a path that can charge it · impl: mid (NET-5, NET-10, CFG-2) · [📖](checks/bat/bat-4.md) <!-- 21 Oct 2026 -->
- <a id="bat-5" class="berc-done"></a>💡 `BAT-5` Battery connector polarity against the usual convention · impl: judgement (netlist) · [📖](checks/bat/bat-5.md) <!-- 21 Oct 2026 -->
- <a id="bat-6" class="berc-done"></a>⚠️ `BAT-6` Regulator on a battery without undervoltage lockout · impl: mid (NET-5, NET-7, CFG-2) · [📖](checks/bat/bat-6.md) <!-- 21 Oct 2026 -->
- <a id="bat-7" class="berc-in-progress"></a>💡 `BAT-7` Fuel gauge sense resistor in the wrong leg · impl: mid (NET-5, NET-7) · [📖](checks/bat/bat-7.md) <!-- 21 Oct 2026 -->
- <a id="bat-8" class="berc-done"></a>💡 `BAT-8` No way to restart a device with a fixed battery · impl: judgement (NET-5, NET-7) · [📖](checks/bat/bat-8.md) <!-- 1 Jan 2027 -->

## Shorts, leakage and wiring

### 💥 SHORT - Shorts and net collisions
- <a id="short-1" class="berc-done"></a>🛑 `SHORT-1` Net shorts out a part ≈ SHORT-2 · impl: easy (netlist) · [📖](checks/short/short-1.md) <!-- CHK-1 -->
- <a id="short-2" class="berc-done"></a>🛑 `SHORT-2` Accidental net name collision · impl: easy (netlist (NET-2 chains)) · [📖](checks/short/short-2.md) <!-- CHK-158 -->
- <a id="short-3" class="berc-done"></a>🛑 `SHORT-3` Mounted part shorts out another mounted part · impl: easy (netlist (DNP flags per variant)) · [📖](checks/short/short-3.md) <!-- CHK-152 -->
- <a id="short-4" class="berc-done"></a>🛑 `SHORT-4` Power to ground through low-value resistors · impl: easy (NET-5, IMP-6) · [📖](checks/short/short-4.md) <!-- CHK-5; split 21 Oct 2026: SHORT-9, SHORT-10 -->
- <a id="short-5" class="berc-in-progress"></a>🛑 `SHORT-5` Supply pin shorted to ground, or ground pin to a rail · impl: easy (NET-5) · [📖](checks/short/short-5.md) <!-- CHK-179 -->
- <a id="short-6" class="berc-in-progress"></a>🛑 `SHORT-6` Input shorted to ground or power without a resistor · impl: easy (netlist (NET-7 to tell configurable pins)) · [📖](checks/short/short-6.md) <!-- CHK-189 -->
- <a id="short-7" class="berc-done"></a>⚠️ `SHORT-7` IO pins shorted together · impl: easy (netlist) · [📖](checks/short/short-7.md) <!-- CHK-160 -->
- <a id="short-8" class="berc-in-progress"></a>⚠️ `SHORT-8` Direct connection to a battery or other high-energy net · impl: mid (NET-5, CFG-2) · [📖](checks/short/short-8.md) <!-- CHK-12 -->
- <a id="short-9" class="berc-done"></a>🛑 `SHORT-9` Power to ground through a forward-biased diode · impl: mid (NET-5, NET-7) · [📖](checks/short/short-9.md) <!-- from SHORT-4 -->
- <a id="short-10" class="berc-done"></a>🛑 `SHORT-10` Power to ground through a TVS or zener · impl: mid (NET-5, CFG-2) · [📖](checks/short/short-10.md) <!-- from SHORT-4 -->
- <a id="short-11" class="berc-done"></a>🛑 `SHORT-11` Two push-pull outputs on one net · impl: easy (netlist (NET-7 for pins whose type the symbol gets wrong)) · [📖](checks/short/short-11.md) <!-- 21 Oct 2026 -->
- <a id="short-12" class="berc-done"></a>🛑 `SHORT-12` Differential pair with P tied to N · impl: easy (netlist) · [📖](checks/short/short-12.md) <!-- 21 Oct 2026 -->

### 🧵 WIRE - Connectivity hygiene
- <a id="wire-1" class="berc-done"></a>⚠️ `WIRE-1` Net with a single pin · impl: easy (netlist) · [📖](checks/wire/wire-1.md) <!-- 21 Oct 2026 -->
- <a id="wire-2" class="berc-done"></a>🛑 `WIRE-2` Net names that differ only in case, separator or suffix · impl: easy (netlist) · [📖](checks/wire/wire-2.md) <!-- 21 Oct 2026 -->
- <a id="wire-3" class="berc-done"></a>⚠️ `WIRE-3` Label not attached to a wire or pin · impl: mid (TOOL-3) · [📖](checks/wire/wire-3.md) <!-- 21 Oct 2026 -->
- <a id="wire-4" class="berc-done"></a>🛑 `WIRE-4` Sheet pin without a label inside, or unconnected outside · impl: mid (TOOL-3) · [📖](checks/wire/wire-4.md) <!-- 21 Oct 2026 -->
- <a id="wire-5" class="berc-done"></a>🛑 `WIRE-5` Power symbol and a signal label with the same name · impl: mid (TOOL-3, NET-5) · [📖](checks/wire/wire-5.md) <!-- 21 Oct 2026 -->
- <a id="wire-6" class="berc-done"></a>⚠️ `WIRE-6` Global label used on one sheet only · impl: mid (TOOL-3) · [📖](checks/wire/wire-6.md) <!-- 21 Oct 2026 -->
- <a id="wire-7" class="berc-done"></a>🛑 `WIRE-7` No-connect flag on a pin that also has a wire · impl: mid (TOOL-3) · [📖](checks/wire/wire-7.md) <!-- 21 Oct 2026 -->
- <a id="wire-8" class="berc-done"></a>⚠️ `WIRE-8` Unconnected pin without a no-connect flag ≈ TEST-1 · impl: mid (TOOL-3) · [📖](checks/wire/wire-8.md) <!-- 21 Oct 2026 -->
- <a id="wire-9" class="berc-done"></a>🛑 `WIRE-9` No-connect flag on a pin that must be tied ≈ RAIL-1 · impl: mid (NET-7, TOOL-3) · [📖](checks/wire/wire-9.md) <!-- 21 Oct 2026 -->
- <a id="wire-10" class="berc-done"></a>⚠️ `WIRE-10` Hidden power pin connected by name · impl: mid (TOOL-3) · [📖](checks/wire/wire-10.md) <!-- 21 Oct 2026 -->
- <a id="wire-11" class="berc-done"></a>💡 `WIRE-11` Unnamed net with many pins or crossing sheets · impl: easy (netlist) · [📖](checks/wire/wire-11.md) <!-- 21 Oct 2026 -->
- <a id="wire-12" class="berc-done"></a>🛑 `WIRE-12` Same label text in different scopes · impl: mid (TOOL-3) · [📖](checks/wire/wire-12.md) <!-- 21 Oct 2026; KiCad sameLocalGlobalLabel -->
- <a id="wire-13" class="berc-done"></a>⚠️ `WIRE-13` Output pin whose net reaches no input · impl: easy (netlist (NET-10 to look through series resistors)) · [📖](checks/wire/wire-13.md) <!-- 21 Oct 2026 -->
- <a id="wire-14" class="berc-done"></a>🛑 `WIRE-14` Ground-named pin on a net that is not a ground · impl: easy (NET-5) · [📖](checks/wire/wire-14.md) <!-- 21 Oct 2026; KiCad groundPinNotGround -->
- <a id="wire-15" class="berc-done"></a>💡 `WIRE-15` Four-way junction or a label over several wires · impl: mid (TOOL-3) · [📖](checks/wire/wire-15.md) <!-- 21 Oct 2026 -->
- <a id="wire-16" class="berc-done"></a>🛑 `WIRE-16` Bus member, width or index mismatch · impl: mid (TOOL-3) · [📖](checks/wire/wire-16.md) <!-- 21 Oct 2026 -->
- <a id="wire-17" class="berc-done"></a>💡 `WIRE-17` ERC or DRC rule silenced in the project file · impl: mid (TOOL-3) · [📖](checks/wire/wire-17.md) <!-- 21 Oct 2026 -->
- <a id="wire-18" class="berc-done"></a>⚠️ `WIRE-18` Wire joining two different net names · impl: mid (NET-26) · [📖](checks/wire/wire-18.md) <!-- 30 Nov 2026 -->
- <a id="wire-19" class="berc-done"></a>🛑 `WIRE-19` KiCad's own ERC or DRC has open errors · impl: mid (TOOL-3) · [📖](checks/wire/wire-19.md) <!-- 1 Jan 2027 -->

### ↩️ BKF - Backfeed between power domains
- <a id="bkf-1" class="berc-in-progress"></a>🛑 `BKF-1` Rail back-powered through an IO pin · impl: hard (NET-8, NET-7) · [📖](checks/bkf/bkf-1.md) <!-- CHK-2 -->
- <a id="bkf-2" class="berc-in-progress"></a>🛑 `BKF-2` Line between two power domains feeds the one that is off ≈ BKF-1 · impl: hard (NET-8, NET-7) · [📖](checks/bkf/bkf-2.md) <!-- CHK-3 -->
- <a id="bkf-3" class="berc-in-progress"></a>🛑 `BKF-3` Backfeed through a MOSFET body diode in a translator · impl: hard (NET-8, NET-4, NET-10) · [📖](checks/bkf/bkf-3.md) <!-- CHK-4 -->
- <a id="bkf-4" class="berc-in-progress"></a>🛑 `BKF-4` Backfeed through the MOSFETs of a DC-DC converter · impl: hard (NET-8, NET-5) · [📖](checks/bkf/bkf-4.md) <!-- CHK-123 -->
- <a id="bkf-5" class="berc-in-progress"></a>⚠️ `BKF-5` Backfeed through an LDO · impl: hard (NET-8, NET-5) · [📖](checks/bkf/bkf-5.md) <!-- CHK-124 -->
- <a id="bkf-6" class="berc-in-progress"></a>⚠️ `BKF-6` Backfeed through a structure inside an IC · impl: hard (NET-33, NET-34) · [📖](checks/bkf/bkf-6.md) <!-- CHK-125 -->
- <a id="bkf-7" class="berc-done"></a>⚠️ `BKF-7` Part powered through its IO or I2C lines · impl: hard (NET-8, NET-10) · [📖](checks/bkf/bkf-7.md) <!-- CHK-177 -->
- <a id="bkf-8" class="berc-done"></a>⚠️ `BKF-8` I2C device on a rail that can be off · impl: hard (NET-8, NET-4) · [📖](checks/bkf/bkf-8.md) <!-- CHK-19 -->
- <a id="bkf-9" class="berc-done"></a>🛑 `BKF-9` Connector pin can feed an unpowered board · impl: hard (NET-10, NET-7, CFG-2) · [📖](checks/bkf/bkf-9.md) <!-- 21 Oct 2026 -->
- <a id="bkf-10" class="berc-done"></a>⚠️ `BKF-10` Level shifter pull-ups feed an unpowered target · impl: mid (NET-4, NET-7, CFG-2) · [📖](checks/bkf/bkf-10.md) <!-- 21 Oct 2026 -->
- <a id="bkf-11" class="berc-done"></a>⚠️ `BKF-11` USB VBUS joined to a system rail without a switch · impl: mid (NET-5, CFG-2) · [📖](checks/bkf/bkf-11.md) <!-- 21 Oct 2026 -->
- <a id="bkf-12" class="berc-in-progress"></a>⚠️ `BKF-12` Pull-up from a switched rail onto a bus that stays on ≈ BKF-7 · impl: hard (NET-8) · [📖](checks/bkf/bkf-12.md) <!-- 21 Oct 2026 -->

### 🪫 LEAK - Leakage and low power
- <a id="leak-1" class="berc-done"></a>⚠️ `LEAK-1` Resistor divider straight on a power rail · impl: easy (NET-5, IMP-6) · [📖](checks/leak/leak-1.md) <!-- CHK-44; split 21 Oct 2026: LEAK-4 -->
- <a id="leak-2" class="berc-done"></a>💡 `LEAK-2` Pin that cannot be high in some power states ≈ BKF-1, ≈ BKF-2 · impl: hard (NET-8, NET-7) · [📖](checks/leak/leak-2.md) <!-- CHK-147 -->
- <a id="leak-3" class="berc-in-progress"></a>💡 `LEAK-3` Unconnected pin that floats as an input after reset · impl: mid (NET-7) · [📖](checks/leak/leak-3.md) <!-- CHK-143 -->
- <a id="leak-4" class="berc-done"></a>⚠️ `LEAK-4` Divider or pull through a normally closed switch · impl: mid (NET-5, NET-7) · [📖](checks/leak/leak-4.md) <!-- from LEAK-1 -->
- <a id="leak-5" class="berc-done"></a>💡 `LEAK-5` Indicator LED permanently on a battery rail · impl: mid (NET-5, CFG-2) · [📖](checks/leak/leak-5.md) <!-- 21 Oct 2026 -->
- <a id="leak-6" class="berc-in-progress"></a>💡 `LEAK-6` Pull-up on a line held low in sleep · impl: hard (NET-8, NET-7) · [📖](checks/leak/leak-6.md) <!-- 21 Oct 2026 -->
- <a id="leak-7" class="berc-done"></a>💡 `LEAK-7` Battery measurement divider always connected ≈ LEAK-1 · impl: mid (NET-5, CFG-2) · [📖](checks/leak/leak-7.md) <!-- 21 Oct 2026 -->

## Logic and IO

### 📶 LVL - Logic levels and IO banks
- <a id="lvl-1" class="berc-done"></a>🛑 `LVL-1` Pull-up or divider to another voltage level · impl: mid (NET-5, NET-7, IMP-10) · [📖](checks/lvl/lvl-1.md) <!-- CHK-9 -->
- <a id="lvl-2" class="berc-done"></a>🛑 `LVL-2` Output level misses the input's thresholds · impl: mid (NET-5, NET-7) · [📖](checks/lvl/lvl-2.md) <!-- CHK-67 -->
- <a id="lvl-3" class="berc-in-progress"></a>💡 `LVL-3` I2C translator that the thresholds may make unnecessary · impl: mid (NET-4, NET-7) · [📖](checks/lvl/lvl-3.md) <!-- CHK-24 -->
- <a id="lvl-4" class="berc-done"></a>🛑 `LVL-4` I2C translator pull-up to the wrong voltage · impl: easy (NET-4, NET-5) · [📖](checks/lvl/lvl-4.md) <!-- CHK-161; split 21 Oct 2026: LVL-9 -->
- <a id="lvl-5" class="berc-in-progress"></a>⚠️ `LVL-5` Bidirectional level shifter on unidirectional signals · impl: mid (NET-7, NET-12) · [📖](checks/lvl/lvl-5.md) <!-- CHK-206 -->
- <a id="lvl-6" class="berc-in-progress"></a>💡 `LVL-6` Better suited IO bank free for the net's voltage · impl: hard (NET-7, NET-12, IMP-10) · [📖](checks/lvl/lvl-6.md) <!-- CHK-156 -->

    For example on SPLD +3V3 side used, but +1V8 is the same side were net goes

- <a id="lvl-7" class="berc-done"></a>⚠️ `LVL-7` Part with several power rails and no banks defined · impl: easy (NET-5) · [📖](checks/lvl/lvl-7.md) <!-- CHK-186 -->
- <a id="lvl-8" class="berc-in-progress"></a>🛑 `LVL-8` Signal not referenced to GND · impl: mid (NET-5, NET-7) · [📖](checks/lvl/lvl-8.md) <!-- CHK-213 -->
- <a id="lvl-9" class="berc-done"></a>🛑 `LVL-9` Discrete translator with a wrong gate reference · impl: easy (NET-4, NET-5) · [📖](checks/lvl/lvl-9.md) <!-- from LVL-4 -->
- <a id="lvl-10" class="berc-done"></a>🛑 `LVL-10` Output above the absolute maximum of the input it drives · impl: mid (NET-5, NET-7) · [📖](checks/lvl/lvl-10.md) <!-- 21 Oct 2026 -->
- <a id="lvl-11" class="berc-done"></a>⚠️ `LVL-11` Auto-direction shifter drives push-pull signals into a load · impl: mid (NET-7, NET-10) · [📖](checks/lvl/lvl-11.md) <!-- 21 Oct 2026 -->
- <a id="lvl-12" class="berc-done"></a>🛑 `LVL-12` Level shifter direction pin floating or set wrong · impl: mid (NET-7, NET-12) · [📖](checks/lvl/lvl-12.md) <!-- 21 Oct 2026 -->
- <a id="lvl-13" class="berc-done"></a>⚠️ `LVL-13` Level shifter output enable floating or active too early · impl: mid (NET-7, NET-8) · [📖](checks/lvl/lvl-13.md) <!-- 21 Oct 2026 -->
- <a id="lvl-14" class="berc-done"></a>🛑 `LVL-14` Isolator or transceiver channel against the signal direction · impl: mid (NET-7, NET-12) · [📖](checks/lvl/lvl-14.md) <!-- 21 Oct 2026 -->
- <a id="lvl-15" class="berc-done"></a>⚠️ `LVL-15` Single-MOSFET shifter on a fast push-pull line · impl: mid (NET-10, NET-12) · [📖](checks/lvl/lvl-15.md) <!-- 21 Oct 2026 -->
- <a id="lvl-16" class="berc-done"></a>⚠️ `LVL-16` Isolator whose default output is unsafe ≈ LVL-14, IO-3 · impl: mid (NET-5, CFG-5) · [📖](checks/lvl/lvl-16.md) <!-- 1 Jan 2027 -->

### 🎛️ IO - Default states and pulls
- <a id="io-1" class="berc-done"></a>⚠️ `IO-1` Input pin without a drive source ≈ IO-2 · impl: easy (IMP-1, NET-10) · [📖](checks/io/io-1.md) <!-- CHK-14; split 21 Oct 2026: IO-10 -->
- <a id="io-2" class="berc-done"></a>⚠️ `IO-2` IO drives an input without a pull-up or pull-down · impl: mid (NET-7, NET-9) · [📖](checks/io/io-2.md) <!-- CHK-201 -->
- <a id="io-3" class="berc-done"></a>🛑 `IO-3` Enable driven by a GPIO without a pull · impl: mid (NET-7, NET-9) · [📖](checks/io/io-3.md) <!-- CHK-62; split 21 Oct 2026: IO-11 -->
- <a id="io-4" class="berc-done"></a>⚠️ `IO-4` Fault under an assumed default state of an IO pin ≈ IO-5 · impl: hard (NET-8, NET-9, NET-10) · [📖](checks/io/io-4.md) <!-- CHK-168 -->
- <a id="io-5" class="berc-done"></a>⚠️ `IO-5` Fault under the known default state of an IO pin · impl: hard (NET-9, NET-10, CFG-2) · [📖](checks/io/io-5.md) <!-- CHK-167 -->
- <a id="io-6" class="berc-done"></a>⚠️ `IO-6` High-impedance net that acts as a touch button ≈ IO-1 · impl: easy (IMP-1, NET-10) · [📖](checks/io/io-6.md) <!-- CHK-130 -->
- <a id="io-7" class="berc-done"></a>🛑 `IO-7` Button and pull resistor on the same side ≈ IO-8 · impl: easy (NET-5) · [📖](checks/io/io-7.md) <!-- CHK-175 -->
- <a id="io-8" class="berc-done"></a>💡 `IO-8` Pull-up or pull-down missing where one is needed · impl: easy (NET-5, RPT-13) · [📖](checks/io/io-8.md) <!-- CHK-145 -->
- <a id="io-9" class="berc-in-progress"></a>🛑 `IO-9` Pull on a control input that the ROM bootloader overrides ≈ IO-3, IO-4 · impl: hard (NET-10, NET-12, CFG-2) · [📖](checks/io/io-9.md)
- <a id="io-10" class="berc-done"></a>⚠️ `IO-10` Input driven only from a connector ≈ IO-6 · impl: easy (IMP-1, NET-10) · [📖](checks/io/io-10.md) <!-- from IO-1 -->
- <a id="io-11" class="berc-done"></a>🛑 `IO-11` MOSFET gate without a pull · impl: easy (IMP-1) · [📖](checks/io/io-11.md) <!-- from IO-3 -->
- <a id="io-12" class="berc-done"></a>🛑 `IO-12` Output enable without a pull to its disabled state · impl: mid (NET-7, NET-9) · [📖](checks/io/io-12.md) <!-- 21 Oct 2026 -->
- <a id="io-13" class="berc-done"></a>⚠️ `IO-13` Peripheral reset asserted whenever its controller resets ≈ LOGIC-5 · impl: mid (NET-7, NET-9) · [📖](checks/io/io-13.md) <!-- 21 Oct 2026 -->
- <a id="io-14" class="berc-done"></a>🛑 `IO-14` Configuration, mode or address strap floating · impl: mid (NET-7, CFG-5) · [📖](checks/io/io-14.md) <!-- 21 Oct 2026 -->
- <a id="io-15" class="berc-done"></a>🛑 `IO-15` Open-drain interrupt or fault output without a pull-up · impl: easy (IMP-1, NET-7) · [📖](checks/io/io-15.md) <!-- 21 Oct 2026 -->
- <a id="io-16" class="berc-done"></a>🛑 `IO-16` Pull-up and pull-down both on one net · impl: easy (NET-5) · [📖](checks/io/io-16.md) <!-- 21 Oct 2026 -->
- <a id="io-17" class="berc-done"></a>⚠️ `IO-17` Pull resistor too weak for leakage or too strong to drive · impl: mid (NET-7) · [📖](checks/io/io-17.md) <!-- 21 Oct 2026 -->
- <a id="io-18" class="berc-done"></a>💡 `IO-18` Button without a debounce capacitor · impl: mid (CFG-2, RPT-13) · [📖](checks/io/io-18.md) <!-- 21 Oct 2026 -->
- <a id="io-19" class="berc-done"></a>⚠️ `IO-19` Slow edge into an input with a rise-time limit ≈ IO-18 · impl: mid (NET-7, CFG-5) · [📖](checks/io/io-19.md) <!-- 1 Jan 2027 -->
- <a id="io-20" class="berc-done"></a>⚠️ `IO-20` Bus-hold input against a weak pull ≈ IO-17 · impl: mid (NET-7, CFG-5) · [📖](checks/io/io-20.md) <!-- 1 Jan 2027 -->
- <a id="io-21" class="berc-done"></a>🛑 `IO-21` Four-pin push button wired across its joined legs ≈ SHORT-1 · impl: mid (NET-5, CFG-5) · [📖](checks/io/io-21.md) <!-- 1 Jan 2027 -->

### 🧩 LOGIC - Pin logic and fan-out
- <a id="logic-1" class="berc-in-progress"></a>🛑 `LOGIC-1` GPIO connections that contradict each other · impl: judgement (NET-10, RPT-14) · [📖](checks/logic/logic-1.md) <!-- CHK-222 -->
- <a id="logic-2" class="berc-done"></a>⚠️ `LOGIC-2` IO shared by two MCUs or SoCs ≈ SHORT-7 · impl: mid (NET-7, NET-9) · [📖](checks/logic/logic-2.md) <!-- CHK-174 -->
- <a id="logic-3" class="berc-done"></a>💡 `LOGIC-3` High fan-out signal without a buffer · impl: easy (IMP-1) · [📖](checks/logic/logic-3.md) <!-- CHK-83 -->
- <a id="logic-4" class="berc-in-progress"></a>⚠️ `LOGIC-4` Total IO current of an IC or bank too high · impl: hard (NET-7, NET-8, IMP-10) · [📖](checks/logic/logic-4.md) <!-- CHK-112 -->
- <a id="logic-5" class="berc-in-progress"></a>🛑 `LOGIC-5` Dependency loop in bring-up, update or recovery ≈ SEQ-2 · impl: judgement (NET-8, NET-10, NET-12) · [📖](checks/logic/logic-5.md)
- <a id="logic-6" class="berc-done"></a>🛑 `LOGIC-6` Current through one pin above its maximum ≈ LOGIC-4 · impl: mid (NET-7) · [📖](checks/logic/logic-6.md) <!-- 21 Oct 2026 -->
- <a id="logic-7" class="berc-done"></a>🛑 `LOGIC-7` Open-drain output alone on a net without a pull-up · impl: easy (IMP-1, NET-7) · [📖](checks/logic/logic-7.md) <!-- 21 Oct 2026 -->
- <a id="logic-8" class="berc-done"></a>⚠️ `LOGIC-8` Active-low signal wired to an active-high pin or reverse · impl: easy (IMP-1) · [📖](checks/logic/logic-8.md) <!-- 21 Oct 2026 -->

### 🔀 MUX - Pin functions
- <a id="mux-1" class="berc-done"></a>🛑 `MUX-1` Bus signal on a pin named for another signal · impl: easy (IMP-1) · [📖](checks/mux/mux-1.md) <!-- CHK-159 -->
- <a id="mux-2" class="berc-done"></a>🛑 `MUX-2` Pin lacks the alternate function its net needs · impl: mid (NET-12, IMP-9) · [📖](checks/mux/mux-2.md) <!-- CHK-108 -->

    - Load alternate modes CSV for SoCs

    [https://github.com/embassy-rs/stm32-data/blob/d828c292da3dfb6679e7b126db5b1c4408dc6ec6/stm32-data-gen/src/gpio_af.rs#L48](https://github.com/embassy-rs/stm32-data/blob/d828c292da3dfb6679e7b126db5b1c4408dc6ec6/stm32-data-gen/src/gpio_af.rs#L48)

- <a id="mux-3" class="berc-in-progress"></a>💡 `MUX-3` GreenPAK with unused pins · impl: judgement (netlist) · [📖](checks/mux/mux-3.md) <!-- CHK-198 -->
- <a id="mux-4" class="berc-in-progress"></a>🛑 `MUX-4` GPIO on a reset, boot or other reset-time pin · impl: mid (NET-12, IMP-9) · [📖](checks/mux/mux-4.md) <!-- 21 Oct 2026 -->
- <a id="mux-5" class="berc-done"></a>🛑 `MUX-5` Debug pins reused as GPIO ≈ DBG-1 · impl: mid (NET-12) · [📖](checks/mux/mux-5.md) <!-- 21 Oct 2026 -->
- <a id="mux-6" class="berc-done"></a>🛑 `MUX-6` Analog signal on a pin without an analog function · impl: mid (NET-7, NET-12) · [📖](checks/mux/mux-6.md) <!-- 21 Oct 2026 -->
- <a id="mux-7" class="berc-in-progress"></a>🛑 `MUX-7` Signal on two pins, or a shared peripheral used twice · impl: mid (NET-12, CFG-2) · [📖](checks/mux/mux-7.md) <!-- 21 Oct 2026 -->
- <a id="mux-8" class="berc-done"></a>🛑 `MUX-8` 5 V net on a pin that is not 5 V tolerant ≈ LVL-10 · impl: mid (NET-5, NET-12) · [📖](checks/mux/mux-8.md) <!-- 21 Oct 2026 -->
- <a id="mux-9" class="berc-in-progress"></a>🛑 `MUX-9` Pin of the module's flash, or an input-only pin, as an IO ≈ IO-1 · impl: mid (NET-7, NET-10, CFG-5) · [📖](checks/mux/mux-9.md) <!-- 1 Jan 2027 -->

### 🥾 BOOT - Boot modes and strapping pins
- <a id="boot-1" class="berc-in-progress"></a>🛑 `BOOT-1` Boot or strapping pin without a defined level at reset · impl: mid (NET-7, NET-9, NET-12) · [📖](checks/boot/boot-1.md) <!-- 21 Oct 2026 -->
- <a id="boot-2" class="berc-in-progress"></a>🛑 `BOOT-2` Strapping pin that another device may drive at reset · impl: hard (NET-8, NET-9, NET-10) · [📖](checks/boot/boot-2.md) <!-- 21 Oct 2026 -->
- <a id="boot-3" class="berc-in-progress"></a>🛑 `BOOT-3` Strapping pin pulled to an unwanted mode · impl: mid (NET-12, CFG-2) · [📖](checks/boot/boot-3.md) <!-- 21 Oct 2026 -->
- <a id="boot-4" class="berc-in-progress"></a>⚠️ `BOOT-4` Boot pin ignored by the factory option bytes or fuses · impl: mid (NET-12, CFG-2) · [📖](checks/boot/boot-4.md) <!-- 21 Oct 2026 -->
- <a id="boot-5" class="berc-in-progress"></a>💡 `BOOT-5` No way to force the ROM bootloader · impl: mid (NET-12) · [📖](checks/boot/boot-5.md) <!-- 21 Oct 2026 -->
- <a id="boot-6" class="berc-in-progress"></a>🛑 `BOOT-6` ROM bootloader out of reach when the firmware is dead ≈ LOGIC-5 · impl: hard (NET-8, NET-10, NET-12, NET-13) · [📖](checks/boot/boot-6.md) <!-- 21 Oct 2026 -->
- <a id="boot-7" class="berc-in-progress"></a>🛑 `BOOT-7` Boot memory where the ROM cannot boot from · impl: mid (NET-12) · [📖](checks/boot/boot-7.md) <!-- 21 Oct 2026 -->
- <a id="boot-8" class="berc-done"></a>⚠️ `BOOT-8` Part strapped to wait for configuration by a controller · impl: mid (NET-7, CFG-5) · [📖](checks/boot/boot-8.md) <!-- 21 Oct 2026 -->
- <a id="boot-9" class="berc-in-progress"></a>⚠️ `BOOT-9` Strapping pin shared with a signal, no series resistor · impl: mid (NET-12, IMP-1) · [📖](checks/boot/boot-9.md) <!-- 21 Oct 2026 -->
- <a id="boot-10" class="berc-in-progress"></a>🛑 `BOOT-10` FPGA configuration pin floating or without its pull · impl: mid (NET-7, IMP-10) · [📖](checks/boot/boot-10.md) <!-- 21 Oct 2026 -->
- <a id="boot-11" class="berc-in-progress"></a>⚠️ `BOOT-11` Strapping pin settles only after the reset releases · impl: mid (NET-7, NET-12, CFG-5) · [📖](checks/boot/boot-11.md) <!-- 23 Dec 2026 -->
- <a id="boot-12" class="berc-in-progress"></a>⚠️ `BOOT-12` Boot flash keeps its mode through a processor reset · impl: hard (`NET-7`, `NET-8`, `CFG-5`) · [📖](checks/boot/boot-12.md) <!-- 1 Jan 2027 -->
- <a id="boot-13" class="berc-in-progress"></a>⚠️ `BOOT-13` Reset button or watchdog resets only the processor · impl: mid (`NET-7`, `CFG-5`) · [📖](checks/boot/boot-13.md) <!-- 1 Jan 2027 -->

### ⏱️ CLK - Clocks and reset
- <a id="clk-1" class="berc-done"></a>🛑 `CLK-1` MCU with CAN or USB and no crystal · impl: mid (NET-12) · [📖](checks/clk/clk-1.md) <!-- CHK-100 -->
- <a id="clk-2" class="berc-done"></a>⚠️ `CLK-2` HS crystal capacitor not high-frequency rated · impl: mid (netlist (MPN field)) · [📖](checks/clk/clk-2.md) <!-- CHK-79 -->
- <a id="clk-3" class="berc-done"></a>⚠️ `CLK-3` Crystal NC pin not on ground · impl: easy (IMP-1) · [📖](checks/clk/clk-3.md) <!-- CHK-33 -->
- <a id="clk-4" class="berc-done"></a>⚠️ `CLK-4` Crystal pin used as IO · impl: mid (NET-12) · [📖](checks/clk/clk-4.md) <!-- CHK-173 -->
- <a id="clk-5" class="berc-done"></a>⚠️ `CLK-5` No pull-up on a reset input · impl: easy (IMP-1, NET-7) · [📖](checks/clk/clk-5.md) <!-- CHK-70; split 21 Oct 2026: CLK-7 -->
- <a id="clk-6" class="berc-done"></a>💡 `CLK-6` Reset button without a capacitor · impl: easy (IMP-1, RPT-13) · [📖](checks/clk/clk-6.md) <!-- CHK-133 -->
- <a id="clk-7" class="berc-done"></a>⚠️ `CLK-7` No capacitor on a reset input ≈ CLK-6 · impl: easy (IMP-1) · [📖](checks/clk/clk-7.md) <!-- from CLK-5 -->
- <a id="clk-8" class="berc-done"></a>⚠️ `CLK-8` Crystal load capacitors do not match the crystal's CL · impl: mid (NET-7) · [📖](checks/clk/clk-8.md) <!-- 21 Oct 2026 -->
- <a id="clk-9" class="berc-in-progress"></a>⚠️ `CLK-9` Crystal ESR or drive level wrong for the oscillator · impl: mid (NET-7) · [📖](checks/clk/clk-9.md) <!-- 21 Oct 2026 -->
- <a id="clk-10" class="berc-done"></a>🛑 `CLK-10` Crystal frequency outside the oscillator's range · impl: mid (NET-7) · [📖](checks/clk/clk-10.md) <!-- 21 Oct 2026 -->
- <a id="clk-11" class="berc-done"></a>⚠️ `CLK-11` 32.768 kHz crystal beyond the low-power oscillator's drive · impl: mid (NET-7) · [📖](checks/clk/clk-11.md) <!-- 21 Oct 2026 -->
- <a id="clk-12" class="berc-done"></a>⚠️ `CLK-12` Oscillator into a crystal pin without bypass or attenuation · impl: mid (NET-7, CFG-2) · [📖](checks/clk/clk-12.md) <!-- 21 Oct 2026 -->
- <a id="clk-13" class="berc-done"></a>🛑 `CLK-13` Oscillator or clock buffer enable pin floating · impl: mid (NET-7) · [📖](checks/clk/clk-13.md) <!-- 21 Oct 2026 -->
- <a id="clk-14" class="berc-done"></a>⚠️ `CLK-14` Reset input driven by a push-pull output · impl: easy (IMP-1, NET-7) · [📖](checks/clk/clk-14.md) <!-- 21 Oct 2026 -->
- <a id="clk-15" class="berc-done"></a>⚠️ `CLK-15` One reset net shared by the MCU and its peripherals ≈ IO-13 · impl: easy (IMP-1) · [📖](checks/clk/clk-15.md) <!-- 21 Oct 2026 -->
- <a id="clk-16" class="berc-done"></a>⚠️ `CLK-16` RTC without a backup source or a 32 kHz crystal · impl: mid (NET-12, CFG-2) · [📖](checks/clk/clk-16.md) <!-- 21 Oct 2026 -->
- <a id="clk-17" class="berc-done"></a>💡 `CLK-17` External watchdog that debugging cannot disable · impl: mid (NET-7) · [📖](checks/clk/clk-17.md) <!-- 21 Oct 2026 -->
- <a id="clk-18" class="berc-done"></a>💡 `CLK-18` Clock fanned out without a buffer or series termination · impl: easy (IMP-1, NET-12) · [📖](checks/clk/clk-18.md) <!-- 21 Oct 2026 -->
- <a id="clk-19" class="berc-in-progress"></a>⚠️ `CLK-19` Crystal tolerance too loose for its interface · impl: mid (NET-12, CFG-2) · [📖](checks/clk/clk-19.md) <!-- 21 Oct 2026 -->
- <a id="clk-20" class="berc-done"></a>⚠️ `CLK-20` Crystal line led to a connector · impl: easy (IMP-1, NET-7) · [📖](checks/clk/clk-20.md) <!-- 1 Jan 2027 -->
- <a id="clk-21" class="berc-in-progress"></a>🛑 `CLK-21` FPGA clock on a pin that is not clock capable · impl: mid (NET-7, NET-10, CFG-5) · [📖](checks/clk/clk-21.md) <!-- 1 Jan 2027 -->
- <a id="clk-22" class="berc-in-progress"></a>⚠️ `CLK-22` Spread-spectrum clock into a part that forbids it · impl: mid (NET-7, CFG-5) · [📖](checks/clk/clk-22.md) <!-- 1 Jan 2027 -->

## Interfaces

### 🚌 I2C - I2C
- <a id="i2c-1" class="berc-done"></a>🛑 `I2C-1` No pull-ups on an I2C bus · impl: easy (NET-4, NET-5) · [📖](checks/i2c/i2c-1.md) <!-- CHK-20; split 21 Oct 2026: I2C-9, I2C-10 -->
- <a id="i2c-2" class="berc-done"></a>⚠️ `I2C-2` More than one pair of pull-ups on an I2C bus · impl: easy (NET-4) · [📖](checks/i2c/i2c-2.md) <!-- CHK-107 -->
- <a id="i2c-3" class="berc-done"></a>🛑 `I2C-3` I2C pull-up from two series resistors to nowhere · impl: easy (NET-4, NET-10) · [📖](checks/i2c/i2c-3.md) <!-- CHK-162 -->
- <a id="i2c-4" class="berc-done"></a>🛑 `I2C-4` I2C pull-up to a net that is not a rail · impl: easy (NET-4, NET-5) · [📖](checks/i2c/i2c-4.md) <!-- CHK-163 -->
- <a id="i2c-5" class="berc-in-progress"></a>🛑 `I2C-5` I2C address collision · impl: mid (NET-11) · [📖](checks/i2c/i2c-5.md) <!-- CHK-15 -->
- <a id="i2c-6" class="berc-done"></a>💡 `I2C-6` I2C on a connector that suggests a cable · impl: mid (NET-4, LIB-2) · [📖](checks/i2c/i2c-6.md) <!-- CHK-99 -->
- <a id="i2c-7" class="berc-done"></a>⚠️ `I2C-7` Series resistor on an I2C line too high · impl: easy (NET-4, NET-10) · [📖](checks/i2c/i2c-7.md) <!-- new 5 Oct 2026, found in code -->
- <a id="i2c-8" class="berc-done"></a>⚠️ `I2C-8` I2C pull-up too weak for the bus speed · impl: mid (NET-4, CFG-2) · [📖](checks/i2c/i2c-8.md) <!-- new 10 Oct 2026 -->
- <a id="i2c-9" class="berc-done"></a>⚠️ `I2C-9` I2C pull-up outside the recommended range ≈ I2C-8 · impl: easy (NET-4, IMP-6) · [📖](checks/i2c/i2c-9.md) <!-- from I2C-1 -->
- <a id="i2c-10" class="berc-done"></a>⚠️ `I2C-10` SCL and SDA pull-ups of different value · impl: easy (NET-4) · [📖](checks/i2c/i2c-10.md) <!-- from I2C-1 -->
- <a id="i2c-11" class="berc-done"></a>🛑 `I2C-11` Unpowered I2C device holds the bus low ≈ BKF-8 · impl: hard (NET-7, NET-8) · [📖](checks/i2c/i2c-11.md) <!-- 21 Oct 2026 -->
- <a id="i2c-12" class="berc-in-progress"></a>⚠️ `I2C-12` SMBus device on an I2C bus · impl: mid (CFG-5, CFG-2) · [📖](checks/i2c/i2c-12.md) <!-- 21 Oct 2026 -->
- <a id="i2c-13" class="berc-done"></a>🛑 `I2C-13` I2C static-offset buffers in series, or facing a low VIL · impl: mid (CFG-5) · [📖](checks/i2c/i2c-13.md) <!-- 21 Oct 2026 -->
- <a id="i2c-14" class="berc-done"></a>⚠️ `I2C-14` Push-pull auto-direction shifter on I2C ≈ LVL-11 · impl: mid (CFG-5) · [📖](checks/i2c/i2c-14.md) <!-- 21 Oct 2026 -->
- <a id="i2c-15" class="berc-done"></a>⚠️ `I2C-15` I2C mux channels that can join colliding devices · impl: mid (NET-11, CFG-5) · [📖](checks/i2c/i2c-15.md) <!-- 21 Oct 2026 -->
- <a id="i2c-16" class="berc-done"></a>⚠️ `I2C-16` I2C device at a reserved address · impl: mid (NET-11) · [📖](checks/i2c/i2c-16.md) <!-- 21 Oct 2026 -->
- <a id="i2c-17" class="berc-done"></a>🛑 `I2C-17` I2C address strap floating · impl: mid (NET-7) · [📖](checks/i2c/i2c-17.md) <!-- 21 Oct 2026 -->
- <a id="i2c-18" class="berc-done"></a>🛑 `I2C-18` I2C bus segment without its own pull-ups ≈ I2C-1 · impl: easy (NET-4) · [📖](checks/i2c/i2c-18.md) <!-- 21 Oct 2026 -->
- <a id="i2c-19" class="berc-in-progress"></a>⚠️ `I2C-19` I2C segment pull-ups to a rail that can be off ≈ BKF-12 · impl: hard (NET-4, NET-8) · [📖](checks/i2c/i2c-19.md) <!-- 21 Oct 2026 -->
- <a id="i2c-20" class="berc-in-progress"></a>💡 `I2C-20` Clock-stretching I2C device on a master that cannot stretch · impl: judgement (CFG-5) · [📖](checks/i2c/i2c-20.md) <!-- 21 Oct 2026 -->
- <a id="i2c-21" class="berc-done"></a>⚠️ `I2C-21` I2C bus capacitance over 400 pF ≈ I2C-8 · impl: mid (NET-4, CFG-2) · [📖](checks/i2c/i2c-21.md) <!-- 21 Oct 2026 -->
- <a id="i2c-22" class="berc-in-progress"></a>💡 `I2C-22` Several masters on one I2C bus · impl: mid (NET-7, CFG-5) · [📖](checks/i2c/i2c-22.md) <!-- 21 Oct 2026 -->

### 🔁 SER - UART, SPI, CAN, RS-485, LVDS and whole-bus checks
- <a id="ser-1" class="berc-done"></a>🛑 `SER-1` USART TX connected to TX ≈ MUX-1 · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-1.md) <!-- CHK-115; split 21 Oct 2026: SER-7, SER-8 -->
- <a id="ser-2" class="berc-done"></a>🛑 `SER-2` SPI CS line grounded · impl: mid (NET-7) · [📖](checks/ser/ser-2.md) <!-- CHK-27 -->
- <a id="ser-3" class="berc-done"></a>⚠️ `SER-3` CAN or RS-485 terminator switched by a MOSFET or SSR · impl: mid (NET-7, NET-10) · [📖](checks/ser/ser-3.md) <!-- CHK-122 -->
- <a id="ser-4" class="berc-in-progress"></a>🛑 `SER-4` LVDS without a terminator · impl: mid (NET-7, IMP-10) · [📖](checks/ser/ser-4.md) <!-- CHK-138 -->
- <a id="ser-5" class="berc-done"></a>🛑 `SER-5` Serial bus with a line missing or two lines shorted ≈ SER-6 · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-5.md) <!-- CHK-166 -->
- <a id="ser-6" class="berc-done"></a>🛑 `SER-6` Device not connected to the whole bus · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-6.md) <!-- CHK-164 -->
- <a id="ser-7" class="berc-done"></a>🛑 `SER-7` CAN TX and RX crossed between MCU and transceiver · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-7.md) <!-- from SER-1 -->
- <a id="ser-8" class="berc-done"></a>🛑 `SER-8` UART flow control paired wrong · impl: mid (NET-7, NET-12) · [📖](checks/ser/ser-8.md) <!-- from SER-1 -->
- <a id="ser-9" class="berc-done"></a>🛑 `SER-9` RS-485 termination wrong for the node's place · impl: mid (NET-7, CFG-2) · [📖](checks/ser/ser-9.md) <!-- 21 Oct 2026 -->
- <a id="ser-10" class="berc-done"></a>⚠️ `SER-10` RS-485 without fail-safe biasing · impl: mid (NET-7) · [📖](checks/ser/ser-10.md) <!-- 21 Oct 2026 -->
- <a id="ser-11" class="berc-done"></a>🛑 `SER-11` RS-485 driver enable without a pull to receive · impl: mid (NET-7, NET-9) · [📖](checks/ser/ser-11.md) <!-- 21 Oct 2026 -->
- <a id="ser-12" class="berc-in-progress"></a>🛑 `SER-12` RS-485 A/B or CAN H/L swapped at the connector · impl: mid (NET-7, CFG-2) · [📖](checks/ser/ser-12.md) <!-- 21 Oct 2026 -->
- <a id="ser-13" class="berc-done"></a>⚠️ `SER-13` CAN termination wrong for the node's place · impl: mid (NET-7, CFG-2) · [📖](checks/ser/ser-13.md) <!-- 21 Oct 2026 -->
- <a id="ser-14" class="berc-done"></a>⚠️ `SER-14` CAN split termination without the centre capacitor · impl: easy (netlist) · [📖](checks/ser/ser-14.md) <!-- 21 Oct 2026 -->
- <a id="ser-15" class="berc-done"></a>🛑 `SER-15` CAN transceiver STB, S or EN pin floating · impl: mid (NET-7, NET-9) · [📖](checks/ser/ser-15.md) <!-- 21 Oct 2026 -->
- <a id="ser-16" class="berc-done"></a>⚠️ `SER-16` CAN FD data rate above the transceiver's class · impl: mid (CFG-2) · [📖](checks/ser/ser-16.md) <!-- 21 Oct 2026 -->
- <a id="ser-17" class="berc-done"></a>🛑 `SER-17` Transceiver VIO on another rail than the MCU pins · impl: mid (NET-5, NET-7) · [📖](checks/ser/ser-17.md) <!-- 21 Oct 2026 -->
- <a id="ser-18" class="berc-in-progress"></a>🛑 `SER-18` SPI chip select shared, or MISO that does not tri-state · impl: mid (NET-7) · [📖](checks/ser/ser-18.md) <!-- 21 Oct 2026 -->
- <a id="ser-19" class="berc-done"></a>⚠️ `SER-19` SPI slave CS without a pull-up · impl: mid (NET-7, NET-9) · [📖](checks/ser/ser-19.md) <!-- 21 Oct 2026 -->
- <a id="ser-20" class="berc-done"></a>🛑 `SER-20` RS-232 levels straight into MCU pins · impl: mid (NET-7, NET-10) · [📖](checks/ser/ser-20.md) <!-- 21 Oct 2026 -->
- <a id="ser-21" class="berc-in-progress"></a>💡 `SER-21` USB-UART bridge RTS/DTR drives reset directly, or is unused · impl: judgement (NET-7) · [📖](checks/ser/ser-21.md) <!-- 21 Oct 2026 -->
- <a id="ser-22" class="berc-in-progress"></a>💡 `SER-22` 1-Wire with parasitic power and only a weak pull-up · impl: mid (NET-7, NET-10) · [📖](checks/ser/ser-22.md) <!-- 21 Oct 2026 -->
- <a id="ser-23" class="berc-in-progress"></a>⚠️ `SER-23` RS-485 or CAN node without a proper ground reference ≈ CONN-4 · impl: hard (NET-5) · [📖](checks/ser/ser-23.md) <!-- 21 Oct 2026 -->
- <a id="ser-24" class="berc-done"></a>⚠️ `SER-24` RS-485 unit-load budget exceeded · impl: mid (NET-7, CFG-2) · [📖](checks/ser/ser-24.md) <!-- 21 Oct 2026 -->
- <a id="ser-25" class="berc-done"></a>ℹ️ `SER-25` CAN or RS-485 termination absent without power · impl: mid (NET-7, NET-10) · [📖](checks/ser/ser-25.md) <!-- 23 Dec 2026 -->

### 🌐 ETH - Ethernet
- <a id="eth-1" class="berc-done"></a>🛑 `ETH-1` Magnetics centre taps terminated for the wrong PHY type · impl: mid (NET-7, NET-5) · [📖](checks/eth/eth-1.md) <!-- 21 Oct 2026 -->
- <a id="eth-2" class="berc-in-progress"></a>⚠️ `ETH-2` RGMII delay missing or doubled · impl: hard (NET-7, CFG-2) · [📖](checks/eth/eth-2.md) <!-- 21 Oct 2026 -->
- <a id="eth-3" class="berc-done"></a>🛑 `ETH-3` MDIO without a pull-up · impl: easy (NET-5) · [📖](checks/eth/eth-3.md) <!-- 21 Oct 2026 -->
- <a id="eth-4" class="berc-done"></a>⚠️ `ETH-4` PHY address strap unset, duplicate or 0 · impl: mid (NET-7) · [📖](checks/eth/eth-4.md) <!-- 21 Oct 2026 -->
- <a id="eth-5" class="berc-in-progress"></a>💡 `ETH-5` Ethernet pairs without a proper Bob Smith termination · impl: mid (NET-7, NET-5) · [📖](checks/eth/eth-5.md) <!-- 21 Oct 2026 -->
- <a id="eth-6" class="berc-done"></a>🛑 `ETH-6` RMII REF_CLK direction wrong · impl: mid (NET-7, NET-12) · [📖](checks/eth/eth-6.md) <!-- 21 Oct 2026 -->
- <a id="eth-7" class="berc-done"></a>🛑 `ETH-7` PHY LED pulls its strap pin to the wrong level · impl: mid (NET-7) · [📖](checks/eth/eth-7.md) <!-- 21 Oct 2026 -->
- <a id="eth-8" class="berc-in-progress"></a>⚠️ `ETH-8` MDI pair polarity or order wrong at the jack · impl: hard (NET-10, NET-7) · [📖](checks/eth/eth-8.md) <!-- 21 Oct 2026 -->
- <a id="eth-9" class="berc-done"></a>⚠️ `ETH-9` PHY crystal tolerance above ±50 ppm · impl: mid (CFG-5, NET-7) · [📖](checks/eth/eth-9.md) <!-- 21 Oct 2026 -->
- <a id="eth-10" class="berc-in-progress"></a>🛑 `ETH-10` PoE device without isolation or a classification resistor · impl: hard (NET-5, NET-7) · [📖](checks/eth/eth-10.md) <!-- 21 Oct 2026 -->
- <a id="eth-11" class="berc-in-progress"></a>💡 `ETH-11` RGMII / RMII lines without series resistors · impl: mid (NET-7) · [📖](checks/eth/eth-11.md) <!-- 21 Oct 2026 -->
- <a id="eth-12" class="berc-in-progress"></a>⚠️ `ETH-12` PHY reset released early, or without a pull ≈ SEQ-8 · impl: hard (NET-8, NET-10) · [📖](checks/eth/eth-12.md) <!-- 21 Oct 2026 -->
- <a id="eth-13" class="berc-in-progress"></a>⚠️ `ETH-13` Ethernet magnetics not rated for the design · impl: mid (CFG-5) · [📖](checks/eth/eth-13.md) <!-- 21 Oct 2026 -->
- <a id="eth-14" class="berc-in-progress"></a>⚠️ `ETH-14` PHY multi-level strap divider computed wrong · impl: mid (NET-7, IMP-6) · [📖](checks/eth/eth-14.md) <!-- 21 Oct 2026 -->

### 💾 MEM - Memory (DDR, eMMC, SD, flash)
- <a id="mem-1" class="berc-done"></a>⚠️ `MEM-1` SD or eMMC CMD or DAT line without a pull-up · impl: easy (netlist, NET-5) · [📖](checks/mem/mem-1.md) <!-- CHK-31; split 21 Oct 2026: MEM-3 -->
- <a id="mem-2" class="berc-in-progress"></a>🛑 `MEM-2` DDR pins swapped across bytes, or wired wrong · impl: hard (NET-7, NET-10) · [📖](checks/mem/mem-2.md) <!-- CHK-40 -->
- <a id="mem-3" class="berc-done"></a>⚠️ `MEM-3` Pull-up on SD or eMMC CLK, or none on CD or WP · impl: easy (netlist, NET-5) · [📖](checks/mem/mem-3.md) <!-- from MEM-1 -->
- <a id="mem-4" class="berc-done"></a>🛑 `MEM-4` SPI flash WP#, HOLD# or RESET# floating · impl: mid (NET-7) · [📖](checks/mem/mem-4.md) <!-- 21 Oct 2026 -->
- <a id="mem-5" class="berc-in-progress"></a>⚠️ `MEM-5` SD card detect wired to the wrong pins · impl: mid (NET-7) · [📖](checks/mem/mem-5.md) <!-- 21 Oct 2026 -->
- <a id="mem-6" class="berc-in-progress"></a>🛑 `MEM-6` eMMC VCCQ off the host's voltage, or RST_n not pulled up · impl: mid (NET-5, NET-7) · [📖](checks/mem/mem-6.md) <!-- 21 Oct 2026 -->
- <a id="mem-7" class="berc-done"></a>⚠️ `MEM-7` SD host IO voltage does not allow the card mode · impl: mid (NET-5, NET-7, CFG-2) · [📖](checks/mem/mem-7.md) <!-- 21 Oct 2026 -->
- <a id="mem-8" class="berc-done"></a>🛑 `MEM-8` DDR ZQ pin without its 240 Ω to VSS · impl: easy (netlist, IMP-6) · [📖](checks/mem/mem-8.md) <!-- 21 Oct 2026 -->
- <a id="mem-9" class="berc-in-progress"></a>🛑 `MEM-9` DDR VREF not at VDD/2, or VTT termination missing · impl: mid (NET-5, RPT-6) · [📖](checks/mem/mem-9.md) <!-- 21 Oct 2026 -->
- <a id="mem-10" class="berc-done"></a>⚠️ `MEM-10` DDR RESET_n or CKE without a defined level at power-up · impl: easy (netlist, NET-5) · [📖](checks/mem/mem-10.md) <!-- 21 Oct 2026 -->
- <a id="mem-11" class="berc-done"></a>⚠️ `MEM-11` EEPROM or flash write-protect pin floating · impl: mid (NET-7) · [📖](checks/mem/mem-11.md) <!-- 21 Oct 2026 -->
- <a id="mem-12" class="berc-in-progress"></a>💡 `MEM-12` SD card power not switchable ≈ SEQ-3 · impl: hard (NET-5, NET-10) · [📖](checks/mem/mem-12.md) <!-- 21 Oct 2026 -->
- <a id="mem-13" class="berc-in-progress"></a>⚠️ `MEM-13` Strobe or loopback line of an octal flash not wired · impl: mid (`NET-7`, `NET-12`, `CFG-5`) · [📖](checks/mem/mem-13.md) <!-- 1 Jan 2027 -->

### ⚡ HS - High speed
- <a id="hs-1" class="berc-in-progress"></a>🛑 `HS-1` PCIe, USB 3 or DP lane with wrong AC coupling capacitors · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-1.md) <!-- CHK-104 -->
- <a id="hs-2" class="berc-in-progress"></a>⚠️ `HS-2` Lane or bit swap that both ends must support · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-2.md) <!-- CHK-105 -->
- <a id="hs-3" class="berc-in-progress"></a>⚠️ `HS-3` Clocked bus with only some lines through a buffer · impl: hard (NET-10) · [📖](checks/hs/hs-3.md) <!-- CHK-43 -->
- <a id="hs-4" class="berc-done"></a>⚠️ `HS-4` Differential pair asymmetry · impl: easy (netlist) · [📖](checks/hs/hs-4.md) <!-- CHK-190 -->
- <a id="hs-5" class="berc-done"></a>⚠️ `HS-5` USB D+/D- series resistors missing or not wanted · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-5.md) <!-- CHK-110; split 21 Oct 2026: HS-6 -->
- <a id="hs-6" class="berc-done"></a>⚠️ `HS-6` USB D+ pull-up doubled or missing · impl: mid (NET-7, IMP-9) · [📖](checks/hs/hs-6.md) <!-- from HS-5 -->
- <a id="hs-7" class="berc-done"></a>🛑 `HS-7` USB D+ and D- swapped · impl: easy (netlist) · [📖](checks/hs/hs-7.md) <!-- 21 Oct 2026 -->
- <a id="hs-8" class="berc-in-progress"></a>⚠️ `HS-8` Protection capacitance too high for the data rate · impl: mid (NET-7, CFG-2) · [📖](checks/hs/hs-8.md) <!-- 21 Oct 2026 -->
- <a id="hs-9" class="berc-done"></a>💡 `HS-9` Common-mode choke on USB 3 or PCIe lanes · impl: easy (netlist) · [📖](checks/hs/hs-9.md) <!-- 21 Oct 2026 -->
- <a id="hs-10" class="berc-done"></a>🛑 `HS-10` Differential pair polarity swapped · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-10.md) <!-- 21 Oct 2026 -->
- <a id="hs-11" class="berc-in-progress"></a>🛑 `HS-11` PCIe sideband signals missing or unpulled · impl: mid (NET-7, NET-5) · [📖](checks/hs/hs-11.md) <!-- 21 Oct 2026 -->
- <a id="hs-12" class="berc-in-progress"></a>🛑 `HS-12` TX and RX not crossed between host and device · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-12.md) <!-- 21 Oct 2026 -->
- <a id="hs-13" class="berc-done"></a>🛑 `HS-13` HDMI +5V, DDC or HPD wired wrong · impl: mid (NET-7, NET-5, NET-10) · [📖](checks/hs/hs-13.md) <!-- 21 Oct 2026 -->
- <a id="hs-14" class="berc-in-progress"></a>🛑 `HS-14` DisplayPort AUX, HPD or DP_PWR wired wrong · impl: mid (NET-7, NET-10) · [📖](checks/hs/hs-14.md) <!-- 21 Oct 2026 -->
- <a id="hs-15" class="berc-in-progress"></a>🛑 `HS-15` Series part on a MIPI DSI or CSI lane · impl: easy (netlist) · [📖](checks/hs/hs-15.md) <!-- 21 Oct 2026 -->
- <a id="hs-16" class="berc-in-progress"></a>🛑 `HS-16` Reference clock termination wrong for the receiver ≈ IO-1 · impl: hard (NET-7, NET-10) · [📖](checks/hs/hs-16.md) <!-- 21 Oct 2026 -->
- <a id="hs-17" class="berc-in-progress"></a>⚠️ `HS-17` ESD array supplied below its lines · impl: mid (NET-5, NET-7, NET-10) · [📖](checks/hs/hs-17.md) <!-- 1 Jan 2027 -->

### 📡 RF - RF
- <a id="rf-1" class="berc-done"></a>⚠️ `RF-1` RF port without a tuning network · impl: mid (NET-7) · [📖](checks/rf/rf-1.md) <!-- CHK-72 -->
- <a id="rf-2" class="berc-done"></a>⚠️ `RF-2` RF net to a connector without a PI network · impl: mid (NET-7) · [📖](checks/rf/rf-2.md) <!-- CHK-180 -->
- <a id="rf-3" class="berc-in-progress"></a>💡 `RF-3` No DC block capacitor between RF parts · impl: mid (NET-7) · [📖](checks/rf/rf-3.md) <!-- CHK-80 -->
- <a id="rf-4" class="berc-done"></a>💡 `RF-4` No inline RF test connector · impl: mid (NET-7) · [📖](checks/rf/rf-4.md) <!-- CHK-81 -->
- <a id="rf-5" class="berc-done"></a>🛑 `RF-5` RF switch, LNA or PA control pin floating · impl: mid (NET-7, NET-9) · [📖](checks/rf/rf-5.md) <!-- 21 Oct 2026 -->
- <a id="rf-6" class="berc-done"></a>⚠️ `RF-6` Crystal or TCXO tolerance too loose for the radio ≈ CLK-19 · impl: mid (CFG-5) · [📖](checks/rf/rf-6.md) <!-- 21 Oct 2026 -->
- <a id="rf-7" class="berc-in-progress"></a>🛑 `RF-7` RF pin wired on a module that has its own antenna · impl: mid (CFG-5) · [📖](checks/rf/rf-7.md) <!-- 21 Oct 2026 -->
- <a id="rf-8" class="berc-in-progress"></a>🛑 `RF-8` DC present on an RF port that cannot take it ≈ RF-3 · impl: hard (NET-7, NET-10) · [📖](checks/rf/rf-8.md) <!-- 21 Oct 2026 -->
- <a id="rf-9" class="berc-in-progress"></a>⚠️ `RF-9` Radio with nothing on its RF port · impl: mid (NET-7, NET-10) · [📖](checks/rf/rf-9.md) <!-- 21 Oct 2026 -->

## Connectors

### 🔌 USB - USB and Type-C
- <a id="usb-1" class="berc-done"></a>🛑 `USB-1` Type-C port without 5.1k CC resistors · impl: easy (NET-5, IMP-6) · [📖](checks/usb/usb-1.md) <!-- CHK-86 -->
- <a id="usb-2" class="berc-done"></a>⚠️ `USB-2` No overvoltage protection on Type-C CC or SBU · impl: mid (NET-7, NET-10) · [📖](checks/usb/usb-2.md) <!-- CHK-55 -->
- <a id="usb-3" class="berc-done"></a>⚠️ `USB-3` Exposed Type-C SBU with too strong a pull-down · impl: mid (NET-7, IMP-6) · [📖](checks/usb/usb-3.md) <!-- CHK-13 -->
- <a id="usb-4" class="berc-done"></a>⚠️ `USB-4` USB shield not connected, or reaching no ground · impl: easy (netlist) · [📖](checks/usb/usb-4.md) <!-- CHK-38 -->
- <a id="usb-5" class="berc-done"></a>⚠️ `USB-5` USB device with more than 10 µF on VBUS · impl: mid (NET-5, NET-10, IMP-6) · [📖](checks/usb/usb-5.md) <!-- CHK-46; split 21 Oct 2026: USB-6 -->
- <a id="usb-6" class="berc-done"></a>⚠️ `USB-6` USB host port with less than 120 µF bulk on VBUS · impl: mid (NET-5, CFG-2, IMP-6) · [📖](checks/usb/usb-6.md) <!-- from USB-5 -->
- <a id="usb-7" class="berc-done"></a>🛑 `USB-7` More than one Rd or Rp on a CC line · impl: mid (NET-7, NET-12, IMP-6) · [📖](checks/usb/usb-7.md) <!-- 21 Oct 2026 -->
- <a id="usb-8" class="berc-done"></a>🛑 `USB-8` CC resistor against the port role · impl: mid (NET-5, CFG-2, IMP-6) · [📖](checks/usb/usb-8.md) <!-- 21 Oct 2026 -->
- <a id="usb-9" class="berc-done"></a>🛑 `USB-9` CC1 and CC2 tied together on a receptacle · impl: easy (netlist) · [📖](checks/usb/usb-9.md) <!-- 21 Oct 2026 -->
- <a id="usb-10" class="berc-done"></a>🛑 `USB-10` Plug or captive cable with Rd on both CC pins · impl: easy (IMP-6) · [📖](checks/usb/usb-10.md) <!-- 21 Oct 2026 -->
- <a id="usb-11" class="berc-done"></a>🛑 `USB-11` Type-C USB 2.0 wired to one orientation only · impl: easy (netlist) · [📖](checks/usb/usb-11.md) <!-- 21 Oct 2026 -->
- <a id="usb-12" class="berc-done"></a>⚠️ `USB-12` Self-powered USB device without VBUS detection · impl: hard (NET-8, NET-12) · [📖](checks/usb/usb-12.md) <!-- 21 Oct 2026 -->
- <a id="usb-13" class="berc-done"></a>🛑 `USB-13` VBUS straight into a sense pin above its rating · impl: mid (NET-7, CFG-2, RPT-6) · [📖](checks/usb/usb-13.md) <!-- 21 Oct 2026 -->
- <a id="usb-14" class="berc-in-progress"></a>🛑 `USB-14` USB hub straps or VBUS detect not per the datasheet ≈ HS-4, LOGIC-8 · impl: hard (NET-7, CFG-2, CFG-5) · [📖](checks/usb/usb-14.md) <!-- 21 Oct 2026 -->
- <a id="usb-15" class="berc-done"></a>🛑 `USB-15` Type-C SuperSpeed pairs without an orientation mux · impl: mid (NET-7, NET-10) · [📖](checks/usb/usb-15.md) <!-- 21 Oct 2026 -->
- <a id="usb-16" class="berc-done"></a>🛑 `USB-16` Type-C receptacle with VBUS or GND pins unconnected · impl: easy (netlist) · [📖](checks/usb/usb-16.md) <!-- 21 Oct 2026 -->
- <a id="usb-17" class="berc-done"></a>💡 `USB-17` Micro-B or Mini-B ID pin wrong for the port's role · impl: mid (CFG-2, NET-12) · [📖](checks/usb/usb-17.md) <!-- 21 Oct 2026 -->
- <a id="usb-18" class="berc-in-progress"></a>⚠️ `USB-18` CC or SBU protection clamps in range or loads the line ≈ USB-2 · impl: mid (NET-7, IMP-6) · [📖](checks/usb/usb-18.md) <!-- 21 Oct 2026 -->
- <a id="usb-19" class="berc-done"></a>⚠️ `USB-19` Type-C receptacle without the pins the design needs · impl: mid (CFG-2, NET-7) · [📖](checks/usb/usb-19.md) <!-- 21 Oct 2026 -->
- <a id="usb-20" class="berc-done"></a>🛑 `USB-20` STM32 UCPD dead-battery pins wired against the port role ≈ USB-1, USB-8 · impl: mid (NET-5, NET-12) · [📖](checks/usb/usb-20.md) <!-- 7 Dec 2026 -->

### 🔗 CONN - Connector protection and pinout
- <a id="conn-1" class="berc-done"></a>⚠️ `CONN-1` No protection on a line to a connector · impl: mid (CFG-2, NET-2) · [📖](checks/conn/conn-1.md) <!-- CHK-58 -->
- <a id="conn-2" class="berc-done"></a>💡 `CONN-2` GPIO straight to a connector without series protection · impl: easy (netlist) · [📖](checks/conn/conn-2.md) <!-- CHK-73 -->
- <a id="conn-3" class="berc-done"></a>🛑 `CONN-3` Unipolar protector on a bipolar signal · impl: mid (CFG-2) · [📖](checks/conn/conn-3.md) <!-- CHK-65; split 21 Oct 2026: CONN-9 -->
- <a id="conn-4" class="berc-done"></a>⚠️ `CONN-4` Connector without a ground pin · impl: easy (NET-5) · [📖](checks/conn/conn-4.md) <!-- CHK-93; split 21 Oct 2026: CONN-10 -->
- <a id="conn-5" class="berc-in-progress"></a>⚠️ `CONN-5` High-speed pairs on a connector without a ground each · impl: mid (CFG-2, VIEW-10) · [📖](checks/conn/conn-5.md) <!-- CHK-94 -->
- <a id="conn-6" class="berc-done"></a>💡 `CONN-6` Spare connector pins that could carry power · impl: mid (CFG-2) · [📖](checks/conn/conn-6.md) <!-- CHK-121 -->
- <a id="conn-7" class="berc-in-progress"></a>💡 `CONN-7` Connector that shorts power when plugged in reversed · impl: mid (VIEW-11, CFG-2) · [📖](checks/conn/conn-7.md) <!-- CHK-96 -->
- <a id="conn-8" class="berc-done"></a>🛑 `CONN-8` MicroHDMI wired with the full-size HDMI pinout · impl: easy (netlist) · [📖](checks/conn/conn-8.md) <!-- CHK-102 -->
- <a id="conn-9" class="berc-done"></a>⚠️ `CONN-9` Bipolar protector on a unipolar signal · impl: mid (CFG-2) · [📖](checks/conn/conn-9.md) <!-- from CONN-3 -->
- <a id="conn-10" class="berc-done"></a>⚠️ `CONN-10` Many pins and few grounds on a connector · impl: easy (NET-5) · [📖](checks/conn/conn-10.md) <!-- from CONN-4 -->
- <a id="conn-11" class="berc-done"></a>⚠️ `CONN-11` Connector pin current rating below the current on that pin · impl: mid (CFG-2) · [📖](checks/conn/conn-11.md) <!-- 21 Oct 2026 -->
- <a id="conn-12" class="berc-done"></a>⚠️ `CONN-12` Connector voltage rating below the net it carries · impl: mid (NET-5, CFG-2) · [📖](checks/conn/conn-12.md) <!-- 21 Oct 2026 -->
- <a id="conn-13" class="berc-done"></a>🛑 `CONN-13` Mating pair pinout not mirrored · impl: hard (NET-13, VIEW-10) · [📖](checks/conn/conn-13.md) <!-- 21 Oct 2026 -->
- <a id="conn-14" class="berc-done"></a>🛑 `CONN-14` FPC or FFC contact side does not give the pin order · impl: hard (NET-13, VIEW-10) · [📖](checks/conn/conn-14.md) <!-- 21 Oct 2026 -->
- <a id="conn-15" class="berc-done"></a>⚠️ `CONN-15` Debug header pinout differs from its standard ≈ LIB-2 · impl: mid (CFG-2) · [📖](checks/conn/conn-15.md) <!-- 21 Oct 2026 -->
- <a id="conn-16" class="berc-done"></a>⚠️ `CONN-16` Connector shell or mounting pins left floating · impl: easy (netlist) · [📖](checks/conn/conn-16.md) <!-- 21 Oct 2026 -->
- <a id="conn-17" class="berc-done"></a>⚠️ `CONN-17` Two identical connectors with incompatible pinouts · impl: easy (NET-5) · [📖](checks/conn/conn-17.md) <!-- 21 Oct 2026 -->
- <a id="conn-18" class="berc-done"></a>💡 `CONN-18` Power and ground on adjacent pins · impl: mid (VIEW-11, NET-5) · [📖](checks/conn/conn-18.md) <!-- 21 Oct 2026 -->
- <a id="conn-19" class="berc-done"></a>⚠️ `CONN-19` High voltage and logic on adjacent pins · impl: mid (NET-5, VIEW-11) · [📖](checks/conn/conn-19.md) <!-- 21 Oct 2026 -->
- <a id="conn-20" class="berc-in-progress"></a>⚠️ `CONN-20` Exposed metal without an ESD path · impl: judgement (CFG-2) · [📖](checks/conn/conn-20.md) <!-- 21 Oct 2026 -->
- <a id="conn-21" class="berc-done"></a>⚠️ `CONN-21` Mating pair joins two different signals · impl: mid (NET-13) · [📖](checks/conn/conn-21.md) <!-- 23 Dec 2026 -->

## Analog, ratings and errata

### 📈 ANA - Analog and sensing
- <a id="ana-1" class="berc-done"></a>⚠️ `ANA-1` ADC input from a high-impedance source without a buffer · impl: mid (NET-7, NET-12, RPT-6) · [📖](checks/ana/ana-1.md) <!-- CHK-114 -->
- <a id="ana-2" class="berc-in-progress"></a>⚠️ `ANA-2` Sensitive pin next to a high-speed pin on a part · impl: mid (NET-7, NET-12) · [📖](checks/ana/ana-2.md) <!-- CHK-113 -->
- <a id="ana-3" class="berc-done"></a>💡 `ANA-3` Shunt lines to the amplifier without a filter · impl: easy (netlist) · [📖](checks/ana/ana-3.md) <!-- CHK-98 -->
- <a id="ana-4" class="berc-done"></a>💡 `ANA-4` Current sense resistor straight to ground or power · impl: easy (NET-5) · [📖](checks/ana/ana-4.md) <!-- CHK-128 -->
- <a id="ana-5" class="berc-done"></a>⚠️ `ANA-5` Reference or bias input fed from a divider · impl: mid (NET-7, RPT-6) · [📖](checks/ana/ana-5.md) <!-- 21 Oct 2026 -->
- <a id="ana-6" class="berc-in-progress"></a>🛑 `ANA-6` Signal outside the op-amp's input common-mode range · impl: hard (NET-7, NET-10, CFG-2, RPT-10) · [📖](checks/ana/ana-6.md) <!-- 21 Oct 2026 -->
- <a id="ana-7" class="berc-in-progress"></a>⚠️ `ANA-7` Op-amp output swing short of what the next stage needs · impl: hard (NET-7, NET-10, RPT-10) · [📖](checks/ana/ana-7.md) <!-- 21 Oct 2026 -->
- <a id="ana-8" class="berc-in-progress"></a>⚠️ `ANA-8` Op-amp input beyond its supply without series resistance · impl: mid (NET-5, CFG-2) · [📖](checks/ana/ana-8.md) <!-- 21 Oct 2026 -->
- <a id="ana-9" class="berc-done"></a>⚠️ `ANA-9` Op-amp on a capacitive load without an isolation resistor · impl: mid (NET-7) · [📖](checks/ana/ana-9.md) <!-- 21 Oct 2026 -->
- <a id="ana-10" class="berc-done"></a>🛑 `ANA-10` Op-amp without feedback, or with positive feedback · impl: easy (netlist) · [📖](checks/ana/ana-10.md) <!-- 21 Oct 2026 -->
- <a id="ana-11" class="berc-done"></a>⚠️ `ANA-11` Unused op-amp channel left floating · impl: easy (netlist) · [📖](checks/ana/ana-11.md) <!-- 21 Oct 2026 -->
- <a id="ana-12" class="berc-done"></a>💡 `ANA-12` Comparator on a slow or noisy signal without hysteresis · impl: easy (netlist) · [📖](checks/ana/ana-12.md) <!-- 21 Oct 2026 -->
- <a id="ana-13" class="berc-done"></a>🛑 `ANA-13` ADC input range exceeded without scaling ≈ LVL-10 · impl: mid (NET-5, NET-12, RPT-6, CFG-2) · [📖](checks/ana/ana-13.md) <!-- 21 Oct 2026 -->
- <a id="ana-14" class="berc-done"></a>🛑 `ANA-14` Current sense amplifier rated below its bus voltage · impl: mid (NET-5, NET-7) · [📖](checks/ana/ana-14.md) <!-- 21 Oct 2026 -->
- <a id="ana-15" class="berc-done"></a>⚠️ `ANA-15` Current sense gain saturates or wastes the ADC range · impl: mid (RPT-11, CFG-2) · [📖](checks/ana/ana-15.md) <!-- 21 Oct 2026 -->
- <a id="ana-16" class="berc-done"></a>⚠️ `ANA-16` Op-amp gain or filter resistor far out of range · impl: easy (netlist) · [📖](checks/ana/ana-16.md) <!-- 21 Oct 2026 -->
- <a id="ana-17" class="berc-done"></a>💡 `ANA-17` Sensor divider and ADC on different references · impl: mid (NET-5, NET-12, IMP-9) · [📖](checks/ana/ana-17.md) <!-- 21 Oct 2026 -->
- <a id="ana-18" class="berc-in-progress"></a>💡 `ANA-18` No anti-aliasing filter before an ADC · impl: judgement (NET-12) · [📖](checks/ana/ana-18.md) <!-- 21 Oct 2026 -->
- <a id="ana-19" class="berc-in-progress"></a>⚠️ `ANA-19` DAC output into a load it cannot drive · impl: mid (NET-12, IMP-9) · [📖](checks/ana/ana-19.md) <!-- 21 Oct 2026 -->
- <a id="ana-20" class="berc-done"></a>🛑 `ANA-20` Analog input above VDDA + 0.3 V ≈ LVL-10, ≈ ANA-13 · impl: mid (NET-5, NET-7, NET-12, CFG-2) · [📖](checks/ana/ana-20.md) <!-- 21 Oct 2026 -->
- <a id="ana-21" class="berc-done"></a>🛑 `ANA-21` AC-coupled input with no DC return path · impl: easy (netlist) · [📖](checks/ana/ana-21.md) <!-- 21 Oct 2026; ADI AN-937 -->
- <a id="ana-22" class="berc-done"></a>💡 `ANA-22` Mid-rail bias divider without a capacitor · impl: easy (NET-5) · [📖](checks/ana/ana-22.md) <!-- 21 Oct 2026 -->
- <a id="ana-23" class="berc-in-progress"></a>⚠️ `ANA-23` Shunt sensed through copper or not at Kelvin points ≈ ANA-4 · impl: hard (NET-10, TOOL-2) · [📖](checks/ana/ana-23.md) <!-- 21 Oct 2026 -->
- <a id="ana-24" class="berc-in-progress"></a>⚠️ `ANA-24` Weakest link wastes a precise part of its chain ≈ PAS-40, BOM-19 · impl: hard (NET-5, NET-10, NET-25, CFG-5, CFG-8) · [📖](checks/ana/ana-24.md) <!-- 23 Oct 2026 -->
- <a id="ana-25" class="berc-in-progress"></a>💡 `ANA-25` Over-specified part a chain cannot use ≈ PAS-41, BOM-19 · impl: hard (NET-5, NET-10, NET-25, CFG-5, CFG-8) · [📖](checks/ana/ana-25.md) <!-- 23 Oct 2026 -->
- <a id="ana-26" class="berc-in-progress"></a>🛑 `ANA-26` Signal beyond the supply of an analog switch or mux ≈ ANA-20, BKF-7 · impl: mid (NET-5, NET-10, CFG-2) · [📖](checks/ana/ana-26.md) <!-- 7 Dec 2026 -->
- <a id="ana-27" class="berc-done"></a>⚠️ `ANA-27` Two-way current read in one direction only ≈ ANA-15 · impl: mid (NET-5, NET-10, CFG-2) · [📖](checks/ana/ana-27.md) <!-- 1 Jan 2027 -->

### 🌡️ RATE - Ratings and derating
- <a id="rate-1" class="berc-done"></a>⚠️ `RATE-1` Capacitor voltage rating without margin · impl: mid (NET-5, CFG-2, CFG-9) · [📖](checks/rate/rate-1.md) <!-- CHK-29 -->
- <a id="rate-2" class="berc-done"></a>⚠️ `RATE-2` Resistor power above its rating · impl: mid (NET-5, CFG-2, CFG-9) · [📖](checks/rate/rate-2.md) <!-- CHK-6; split 21 Oct 2026: RATE-9 -->
- <a id="rate-3" class="berc-in-progress"></a>⚠️ `RATE-3` Shunt power above its rating · impl: mid (CFG-2, CFG-5) · [📖](checks/rate/rate-3.md) <!-- CHK-7 -->
- <a id="rate-4" class="berc-done"></a>⚠️ `RATE-4` MOSFET Vds above its rating · impl: mid (NET-5, CFG-5, LIB-3) · [📖](checks/rate/rate-4.md) <!-- CHK-217 -->
- <a id="rate-5" class="berc-in-progress"></a>⚠️ `RATE-5` MOSFET dissipation too high · impl: hard (CFG-2, CFG-5, RPT-4) · [📖](checks/rate/rate-5.md) <!-- CHK-8 -->
- <a id="rate-6" class="berc-in-progress"></a>⚠️ `RATE-6` Regulator current above its rating · impl: mid (RPT-2, CFG-2, CFG-5) · [📖](checks/rate/rate-6.md) <!-- CHK-16 -->
- <a id="rate-7" class="berc-in-progress"></a>⚠️ `RATE-7` LED too bright · impl: mid (NET-5, CFG-5) · [📖](checks/rate/rate-7.md) <!-- CHK-185; split 21 Oct 2026: RATE-10 -->
- <a id="rate-8" class="berc-in-progress"></a>⚠️ `RATE-8` Temperature ranges that do not fit together · impl: mid (CFG-5, CFG-2) · [📖](checks/rate/rate-8.md) <!-- CHK-47 -->
- <a id="rate-9" class="berc-done"></a>⚠️ `RATE-9` Resistor voltage above its rating · impl: mid (NET-5, CFG-2, CFG-9) · [📖](checks/rate/rate-9.md) <!-- from RATE-2 -->
- <a id="rate-10" class="berc-done"></a>⚠️ `RATE-10` LED current above its maximum forward current ≈ RATE-7 · impl: mid (NET-5, CFG-5) · [📖](checks/rate/rate-10.md) <!-- from RATE-7 -->
- <a id="rate-11" class="berc-done"></a>🛑 `RATE-11` Supply pin voltage outside the part's range · impl: mid (NET-5, NET-7, CFG-5) · [📖](checks/rate/rate-11.md) <!-- 21 Oct 2026 -->
- <a id="rate-12" class="berc-done"></a>🛑 `RATE-12` Regulator input above its maximum Vin · impl: mid (NET-5, CFG-2, CFG-5) · [📖](checks/rate/rate-12.md) <!-- 21 Oct 2026 -->
- <a id="rate-13" class="berc-done"></a>⚠️ `RATE-13` Diode current or reverse voltage above its rating · impl: mid (NET-5, CFG-2, CFG-5) · [📖](checks/rate/rate-13.md) <!-- 21 Oct 2026 -->
- <a id="rate-14" class="berc-done"></a>⚠️ `RATE-14` TVS clamps above the protected pin's maximum ≈ PIN-9 · impl: mid (NET-7, CFG-5) · [📖](checks/rate/rate-14.md) <!-- 21 Oct 2026 -->
- <a id="rate-15" class="berc-done"></a>🛑 `RATE-15` Inductor saturates below the converter's peak current · impl: mid (CFG-2, CFG-9, RPT-3) · [📖](checks/rate/rate-15.md) <!-- 21 Oct 2026 -->
- <a id="rate-16" class="berc-in-progress"></a>⚠️ `RATE-16` Ceramic capacitor DC-bias derating ignored · impl: mid (CFG-5, RPT-1) · [📖](checks/rate/rate-16.md) <!-- 21 Oct 2026 -->
- <a id="rate-17" class="berc-in-progress"></a>⚠️ `RATE-17` Electrolytic or tantalum without derating · impl: mid (NET-5, CFG-5) · [📖](checks/rate/rate-17.md) <!-- 21 Oct 2026 -->
- <a id="rate-18" class="berc-in-progress"></a>⚠️ `RATE-18` Relay, solenoid or motor beyond its driver or coil rating · impl: mid (CFG-5, CFG-2, NET-10) · [📖](checks/rate/rate-18.md) <!-- 21 Oct 2026 -->
- <a id="rate-19" class="berc-done"></a>⚠️ `RATE-19` Parts on a PD-capable VBUS rated below 22 V · impl: mid (NET-5, CFG-2, CFG-5) · [📖](checks/rate/rate-19.md) <!-- 21 Oct 2026 -->
- <a id="rate-20" class="berc-in-progress"></a>⚠️ `RATE-20` Bus termination resistors not rated for a bus fault · impl: mid (CFG-2, CFG-5) · [📖](checks/rate/rate-20.md) <!-- 21 Oct 2026 -->
- <a id="rate-21" class="berc-done"></a>⚠️ `RATE-21` Linear regulator dissipation too high for its package ≈ RATE-6 · impl: mid (RPT-2, CFG-2, CFG-5) · [📖](checks/rate/rate-21.md) <!-- 21 Oct 2026 -->
- <a id="rate-22" class="berc-done"></a>⚠️ `RATE-22` Zener power above its rating · impl: mid (NET-5, CFG-2, CFG-5) · [📖](checks/rate/rate-22.md) <!-- 21 Oct 2026 -->
- <a id="rate-23" class="berc-in-progress"></a>⚠️ `RATE-23` Optocoupler LED current too low for its CTR, or too high · impl: mid (NET-5, NET-7, CFG-5) · [📖](checks/rate/rate-23.md) <!-- 21 Oct 2026 -->
- <a id="rate-24" class="berc-done"></a>⚠️ `RATE-24` LED reverse voltage exceeded · impl: mid (NET-5, CFG-5) · [📖](checks/rate/rate-24.md) <!-- 21 Oct 2026 -->
- <a id="rate-25" class="berc-in-progress"></a>⚠️ `RATE-25` Capacitor ripple current above its rating · impl: mid (CFG-5, CFG-7, RPT-3) · [📖](checks/rate/rate-25.md) <!-- 23 Oct 2026 -->
- <a id="rate-26" class="berc-in-progress"></a>⚠️ `RATE-26` Electrolytic capacitor life below the product's life · impl: hard (CFG-2, CFG-5, CFG-7, RPT-3, RPT-26) · [📖](checks/rate/rate-26.md) <!-- 23 Oct 2026 -->
- <a id="rate-27" class="berc-in-progress"></a>⚠️ `RATE-27` Resistor pulse energy above its pulse rating ≈ PAS-19 · impl: mid (NET-23, CFG-5, CFG-7, RPT-26) · [📖](checks/rate/rate-27.md) <!-- 23 Oct 2026 -->
- <a id="rate-28" class="berc-in-progress"></a>⚠️ `RATE-28` Inductor RMS current above its thermal rating ≈ RATE-15 · impl: mid (CFG-2, CFG-5, CFG-7, RPT-3) · [📖](checks/rate/rate-28.md) <!-- 23 Oct 2026 -->
- <a id="rate-29" class="berc-in-progress"></a>⚠️ `RATE-29` Zero-ohm jumper above its current rating · impl: mid (NET-5, CFG-2, CFG-7, RPT-2) · [📖](checks/rate/rate-29.md) <!-- 23 Oct 2026 -->
- <a id="rate-30" class="berc-in-progress"></a>⚠️ `RATE-30` Film capacitor dV/dt rating below the circuit's slew ≈ PAS-12 · impl: mid (NET-23, CFG-5, CFG-7, RPT-3) · [📖](checks/rate/rate-30.md) <!-- 23 Oct 2026 -->
- <a id="rate-31" class="berc-done"></a>⚠️ `RATE-31` Capacitors in series without voltage balancing · impl: mid (NET-5, CFG-5, CFG-7) · [📖](checks/rate/rate-31.md) <!-- 23 Oct 2026 -->
- <a id="rate-32" class="berc-done"></a>⚠️ `RATE-32` Surge stages without an impedance between them ≈ PIN-9, RATE-14 · impl: mid (NET-10, CFG-5) · [📖](checks/rate/rate-32.md) <!-- 1 Jan 2027 -->

### 🧲 PAS - Passive selection: technology vs where it sits
- <a id="pas-1" class="berc-in-progress"></a>⚠️ `PAS-1` Passive does not meet the datasheet's selection for its pin ≈ DEC-5, ≈ RAIL-8 · impl: mid (CFG-5, CFG-6, NET-23) · [📖](checks/pas/pas-1.md) <!-- 23 Oct 2026 -->
- <a id="pas-2" class="berc-in-progress"></a>⚠️ `PAS-2` Capacitor leakage on a current-set or reference pin · impl: mid (NET-7, NET-23, NET-24, CFG-5, CFG-7, RPT-26) · [📖](checks/pas/pas-2.md) <!-- 23 Oct 2026; LT3045 SET -->
- <a id="pas-3" class="berc-in-progress"></a>🛑 `PAS-3` Capacitor leakage stalls a soft-start or timing pin · impl: mid (NET-7, NET-23, NET-24, CFG-5, RPT-26) · [📖](checks/pas/pas-3.md) <!-- 23 Oct 2026; ADP7118 SS -->
- <a id="pas-4" class="berc-in-progress"></a>⚠️ `PAS-4` Hold-up capacitor whose own leakage drains it · impl: mid (NET-7, NET-23, NET-24, CFG-2, RPT-26) · [📖](checks/pas/pas-4.md) <!-- 23 Oct 2026 -->
- <a id="pas-5" class="berc-in-progress"></a>⚠️ `PAS-5` Resistor above 1 MΩ in a precision divider or bias network ≈ ANA-5, ≈ IO-17 · impl: mid (NET-7, NET-23, CFG-2, RPT-6) · [📖](checks/pas/pas-5.md) <!-- 23 Oct 2026 -->
- <a id="pas-6" class="berc-in-progress"></a>⚠️ `PAS-6` Class 2 or 3 ceramic sets a frequency, time or corner ≈ CLK-2 · impl: mid (NET-7, NET-23, NET-24, CFG-7) · [📖](checks/pas/pas-6.md) <!-- 23 Oct 2026 -->
- <a id="pas-7" class="berc-in-progress"></a>⚠️ `PAS-7` Class 2 ceramic in an audio or precision signal path · impl: mid (NET-7, NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-7.md) <!-- 23 Oct 2026 -->
- <a id="pas-8" class="berc-in-progress"></a>⚠️ `PAS-8` Piezoelectric ceramic on a low-noise node that vibrates · impl: mid (NET-7, NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-8.md) <!-- 23 Oct 2026; LT3045 -->
- <a id="pas-9" class="berc-in-progress"></a>💡 `PAS-9` Ceramic or inductor that sings at audio frequencies · impl: mid (NET-7, NET-23, NET-24, CFG-2, CFG-5) · [📖](checks/pas/pas-9.md) <!-- 23 Oct 2026 -->
- <a id="pas-10" class="berc-in-progress"></a>⚠️ `PAS-10` Dielectric absorption in a sampling or reset capacitor · impl: mid (NET-7, NET-23, NET-24) · [📖](checks/pas/pas-10.md) <!-- 23 Oct 2026 -->
- <a id="pas-11" class="berc-in-progress"></a>💡 `PAS-11` Class 3 dielectric (Y5V, Z5U) where capacitance matters ≈ RATE-16 · impl: mid (NET-24, CFG-7) · [📖](checks/pas/pas-11.md) <!-- 23 Oct 2026 -->
- <a id="pas-12" class="berc-in-progress"></a>⚠️ `PAS-12` Class 2 ceramic or polyester film at high dV/dt or AC ≈ RATE-25, RATE-30 · impl: mid (NET-6, NET-23, NET-24) · [📖](checks/pas/pas-12.md) <!-- 23 Oct 2026 -->
- <a id="pas-13" class="berc-in-progress"></a>⚠️ `PAS-13` Output capacitor type wrong for the compensation ≈ RAIL-8 · impl: mid (NET-6, NET-7, NET-23, NET-24, CFG-5, CFG-6) · [📖](checks/pas/pas-13.md) <!-- 23 Oct 2026 -->
- <a id="pas-14" class="berc-in-progress"></a>⚠️ `PAS-14` Wet aluminium electrolytic in a cold environment · impl: mid (NET-23, NET-24, CFG-2, CFG-7) · [📖](checks/pas/pas-14.md) <!-- 23 Oct 2026 -->
- <a id="pas-15" class="berc-in-progress"></a>⚠️ `PAS-15` Polarized capacitor on a reversing or AC voltage ≈ DEC-12 · impl: mid (NET-5, NET-10, NET-24, CFG-2) · [📖](checks/pas/pas-15.md) <!-- 23 Oct 2026 -->
- <a id="pas-16" class="berc-in-progress"></a>⚠️ `PAS-16` Cable-fed input with only low-ESR ceramics ≈ PIN-14 · impl: mid (NET-5, NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-16.md) <!-- 23 Oct 2026; LT AN88 -->
- <a id="pas-17" class="berc-in-progress"></a>⚠️ `PAS-17` Large MLCC across a battery without flex-safe termination · impl: mid (NET-5, NET-23, NET-24, CFG-7) · [📖](checks/pas/pas-17.md) <!-- 23 Oct 2026 -->
- <a id="pas-18" class="berc-done"></a>⚠️ `PAS-18` Silver thick-film resistors in a sulfur environment · impl: mid (NET-24, CFG-2, CFG-7) · [📖](checks/pas/pas-18.md) <!-- 23 Oct 2026 -->
- <a id="pas-19" class="berc-in-progress"></a>⚠️ `PAS-19` Thin-film or small resistor where pulses or ESD arrive ≈ RATE-27 · impl: mid (NET-7, NET-23, NET-24, CFG-7) · [📖](checks/pas/pas-19.md) <!-- 23 Oct 2026 -->
- <a id="pas-20" class="berc-in-progress"></a>💡 `PAS-20` Consumer-grade passives on an automotive design · impl: mid (NET-24, CFG-2, CFG-7) · [📖](checks/pas/pas-20.md) <!-- 23 Oct 2026 -->
- <a id="pas-21" class="berc-in-progress"></a>🛑 `PAS-21` Mains or barrier capacitor without a safety rating ≈ GND-2, ≈ GND-6 · impl: mid (NET-5, NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-21.md) <!-- 23 Oct 2026 -->
- <a id="pas-22" class="berc-in-progress"></a>⚠️ `PAS-22` Precision resistor drifts beyond its role's budget ≈ BOM-16 · impl: mid (NET-7, NET-23, NET-24, CFG-2, RPT-26) · [📖](checks/pas/pas-22.md) <!-- 23 Oct 2026; LT3045 RSET -->
- <a id="pas-23" class="berc-in-progress"></a>⚠️ `PAS-23` Thick-film resistors in a high-voltage measuring divider ≈ RATE-9 · impl: mid (NET-5, NET-23, NET-24, RPT-6) · [📖](checks/pas/pas-23.md) <!-- 23 Oct 2026 -->
- <a id="pas-24" class="berc-in-progress"></a>⚠️ `PAS-24` Resistor current noise above its share of the budget ≈ ANA-24 · impl: mid (NET-5, NET-7, NET-23, NET-24, CFG-2, CFG-5, CFG-7, CFG-8) · [📖](checks/pas/pas-24.md) <!-- 23 Oct 2026; generic by noise index 3 Nov 2026 -->
- <a id="pas-25" class="berc-in-progress"></a>⚠️ `PAS-25` Current-sense shunt whose technology limits the accuracy ≈ ANA-4, ANA-23, RATE-3 · impl: mid (NET-23, NET-24, RPT-11) · [📖](checks/pas/pas-25.md) <!-- 23 Oct 2026 -->
- <a id="pas-26" class="berc-in-progress"></a>⚠️ `PAS-26` Wirewound resistor where its inductance matters · impl: mid (NET-7, NET-23, NET-24) · [📖](checks/pas/pas-26.md) <!-- 23 Oct 2026 -->
- <a id="pas-27" class="berc-done"></a>⚠️ `PAS-27` Resistor array with mixed potentials or roles · impl: mid (NET-5, NET-23, NET-24) · [📖](checks/pas/pas-27.md) <!-- 23 Oct 2026 -->
- <a id="pas-28" class="berc-in-progress"></a>⚠️ `PAS-28` NTC thermistor self-heating exceeds the accuracy · impl: mid (NET-5, NET-23, CFG-5, RPT-6) · [📖](checks/pas/pas-28.md) <!-- 23 Oct 2026 -->
- <a id="pas-29" class="berc-in-progress"></a>💡 `PAS-29` NTC inrush limiter without a bypass or time to cool · impl: mid (NET-5, NET-23) · [📖](checks/pas/pas-29.md) <!-- 23 Oct 2026 -->
- <a id="pas-30" class="berc-in-progress"></a>⚠️ `PAS-30` Ferrite-core inductor saturates below the current limit ≈ RATE-15 · impl: mid (NET-6, NET-7, NET-24, CFG-5) · [📖](checks/pas/pas-30.md) <!-- 23 Oct 2026 -->
- <a id="pas-31" class="berc-in-progress"></a>⚠️ `PAS-31` Inductor core loss too high at the switching frequency · impl: hard (NET-6, NET-24, CFG-5, RPT-3) · [📖](checks/pas/pas-31.md) <!-- 23 Oct 2026 -->
- <a id="pas-32" class="berc-in-progress"></a>⚠️ `PAS-32` Unshielded inductor near a magnetically sensitive circuit · impl: hard (NET-23, NET-24, TOOL-3) · [📖](checks/pas/pas-32.md) <!-- 23 Oct 2026 -->
- <a id="pas-33" class="berc-in-progress"></a>⚠️ `PAS-33` Inductor self-resonance below the frequencies it blocks · impl: mid (NET-23, NET-24, CFG-2) · [📖](checks/pas/pas-33.md) <!-- 23 Oct 2026 -->
- <a id="pas-34" class="berc-in-progress"></a>⚠️ `PAS-34` Ferrite bead where an inductance is needed ≈ DEC-4 · impl: mid (NET-6, NET-23, NET-24) · [📖](checks/pas/pas-34.md) <!-- 23 Oct 2026 -->
- <a id="pas-35" class="berc-in-progress"></a>⚠️ `PAS-35` Ferrite bead and low-ESR ceramics resonate undamped ≈ DEC-4, ≈ DEC-9 · impl: mid (NET-5, NET-23, NET-24, RPT-9) · [📖](checks/pas/pas-35.md) <!-- 23 Oct 2026; ADI AN-1368 -->
- <a id="pas-36" class="berc-in-progress"></a>⚠️ `PAS-36` Common-mode choke wrong for the interface it sits on ≈ HS-9 · impl: mid (NET-4, NET-23, NET-24) · [📖](checks/pas/pas-36.md) <!-- 23 Oct 2026 -->
- <a id="pas-37" class="berc-in-progress"></a>⚠️ `PAS-37` Coupled inductor and topology do not match · impl: mid (NET-6, NET-7, NET-24, CFG-5) · [📖](checks/pas/pas-37.md) <!-- 23 Oct 2026 -->
- <a id="pas-38" class="berc-in-progress"></a>⚠️ `PAS-38` Inductor DCR sensing without temperature compensation · impl: mid (NET-6, NET-7, NET-23, CFG-5) · [📖](checks/pas/pas-38.md) <!-- 23 Oct 2026 -->
- <a id="pas-39" class="berc-in-progress"></a>⚠️ `PAS-39` Iron-powder inductor run hot · impl: hard (NET-24, CFG-2, RPT-3) · [📖](checks/pas/pas-39.md) <!-- 23 Oct 2026 -->
- <a id="pas-40" class="berc-in-progress"></a>⚠️ `PAS-40` Precision circuit with general-grade passives ≈ PAS-22, BOM-16, ≈ BOM-19, ANA-24 · impl: mid (NET-7, NET-23, NET-24, CFG-5, RPT-26) · [📖](checks/pas/pas-40.md) <!-- 23 Oct 2026; precision from the parts -->
- <a id="pas-41" class="berc-in-progress"></a>💡 `PAS-41` Precision passives where the circuit does not need them ≈ BOM-19, ANA-25 · impl: mid (NET-7, NET-23, NET-24, CFG-5, RPT-26) · [📖](checks/pas/pas-41.md) <!-- 23 Oct 2026; precision from the parts -->
- <a id="pas-42" class="berc-in-progress"></a>⚠️ `PAS-42` Converter behind an undamped input filter ≈ PAS-35, PAS-16, PIN-6 · impl: mid (NET-5, NET-23, NET-24) · [📖](checks/pas/pas-42.md) <!-- 1 Jan 2027 -->
- <a id="pas-43" class="berc-in-progress"></a>⚠️ `PAS-43` Passive that no maker offers in its case size ≈ BOM-2, BOM-12 · impl: mid (NET-24, CFG-5) · [📖](checks/pas/pas-43.md) <!-- 1 Jan 2027 -->

### 📋 ERR - Known errata
- <a id="err-1" class="berc-in-progress"></a>⚠️ `ERR-1` Known hardware erratum touches this circuit · impl: mid (CFG-5, NET-7) · [📖](checks/err/err-1.md) <!-- 21 Oct 2026 -->

## Debug and test

### 🐞 DBG - Debug access, indicators, rework options
- <a id="dbg-1" class="berc-done"></a>🛑 `DBG-1` SWD/JTAG not connected · impl: easy (netlist (`NET-12` for symbols that name only the port pin)) · [📖](checks/dbg/dbg-1.md) <!-- CHK-48 -->
- <a id="dbg-2" class="berc-done"></a>💡 `DBG-2` No series resistors on a debug header · impl: easy (netlist) · [📖](checks/dbg/dbg-2.md) <!-- CHK-84 -->
- <a id="dbg-3" class="berc-done"></a>💡 `DBG-3` No LED on the board · impl: easy (netlist) · [📖](checks/dbg/dbg-3.md) <!-- CHK-85 -->
- <a id="dbg-4" class="berc-done"></a>💡 `DBG-4` No LED on a power rail · impl: easy (`NET-5`) · [📖](checks/dbg/dbg-4.md) <!-- CHK-56 -->
- <a id="dbg-5" class="berc-done"></a>💡 `DBG-5` No LED on an error flag that reaches no IO · impl: mid (`NET-7`) · [📖](checks/dbg/dbg-5.md) <!-- CHK-134 -->
- <a id="dbg-6" class="berc-in-progress"></a>💡 `DBG-6` Power rail not monitored by an ADC · impl: mid (`NET-5`, `NET-10`, `NET-12`) · [📖](checks/dbg/dbg-6.md) <!-- CHK-51 -->
- <a id="dbg-7" class="berc-done"></a>💡 `DBG-7` No unfitted pull-up or pull-down on an EN pin · impl: easy (netlist) · [📖](checks/dbg/dbg-7.md) <!-- CHK-17 -->
- <a id="dbg-8" class="berc-done"></a>💡 `DBG-8` No unfitted pull-up on an open-drain pin · impl: easy (netlist) · [📖](checks/dbg/dbg-8.md) <!-- CHK-42 -->
- <a id="dbg-9" class="berc-done"></a>💡 `DBG-9` No unfitted 0R bypass on a power switch · impl: mid (`NET-5`) · [📖](checks/dbg/dbg-9.md) <!-- CHK-37 -->
- <a id="dbg-10" class="berc-done"></a>💡 `DBG-10` Many loads on one power net without 0R links · impl: easy (`NET-5`) · [📖](checks/dbg/dbg-10.md) <!-- CHK-34 -->
- <a id="dbg-11" class="berc-done"></a>💡 `DBG-11` No 0R in series with UART or SPI lines · impl: easy (netlist (`NET-12` for pins named by port only)) · [📖](checks/dbg/dbg-11.md) <!-- CHK-45 -->
- <a id="dbg-12" class="berc-in-progress"></a>💡 `DBG-12` No 0R series resistor where one would help debugging · impl: judgement (netlist (candidates only)) · [📖](checks/dbg/dbg-12.md) <!-- CHK-10 -->
- <a id="dbg-13" class="berc-done"></a>💡 `DBG-13` No early power-fail signal on a board that writes storage · impl: mid (`NET-5`, `NET-7`) · [📖](checks/dbg/dbg-13.md) <!-- 21 Oct 2026 -->
- <a id="dbg-14" class="berc-done"></a>💡 `DBG-14` No UART console reachable on a header or test points · impl: easy (netlist (`NET-12` for pins named by port only)) · [📖](checks/dbg/dbg-14.md) <!-- 21 Oct 2026 -->
- <a id="dbg-15" class="berc-in-progress"></a>💡 `DBG-15` Board revision and variant not readable by firmware · impl: judgement (`NET-12` (candidates: ADC pins with a fixed divider, strap pins)) · [📖](checks/dbg/dbg-15.md) <!-- 21 Oct 2026 -->
- <a id="dbg-16" class="berc-done"></a>💡 `DBG-16` No LED that firmware drives ≈ DBG-3 · impl: easy (netlist (`NET-10` for LEDs driven through a transistor)) · [📖](checks/dbg/dbg-16.md) <!-- 21 Oct 2026 -->
- <a id="dbg-17" class="berc-done"></a>💡 `DBG-17` SWD header without NRST or SWO · impl: easy (netlist) · [📖](checks/dbg/dbg-17.md) <!-- 21 Oct 2026 -->
- <a id="dbg-18" class="berc-done"></a>💡 `DBG-18` I2C or SPI bus not reachable for a bus analyser · impl: easy (`NET-4`) · [📖](checks/dbg/dbg-18.md) <!-- 21 Oct 2026 -->
- <a id="dbg-19" class="berc-done"></a>⚠️ `DBG-19` Debug header VTref not straight on the target rail · impl: mid (`NET-5`, `NET-7`) · [📖](checks/dbg/dbg-19.md) <!-- 21 Oct 2026 -->
- <a id="dbg-20" class="berc-in-progress"></a>💡 `DBG-20` Bus peripherals not reset by an MCU-only reset · impl: hard (`NET-8`, `NET-10`) · [📖](checks/dbg/dbg-20.md) <!-- 21 Oct 2026 -->
- <a id="dbg-21" class="berc-in-progress"></a>⚠️ `DBG-21` JTAG pull missing on TCK, TMS, TDI or nTRST · impl: mid (`NET-7`) · [📖](checks/dbg/dbg-21.md) <!-- 21 Oct 2026 -->
- <a id="dbg-22" class="berc-done"></a>💡 `DBG-22` SWDIO without a pull-up or SWCLK without a pull-down ≈ DBG-2 · impl: mid (`NET-7`) · [📖](checks/dbg/dbg-22.md) <!-- 21 Oct 2026 -->
- <a id="dbg-23" class="berc-done"></a>💡 `DBG-23` Spare GPIOs not brought to pads or a header · impl: mid (`NET-7`, `NET-12`) · [📖](checks/dbg/dbg-23.md) <!-- 21 Oct 2026 -->
- <a id="dbg-24" class="berc-done"></a>💡 `DBG-24` No storage for reset cause and crash logs · impl: judgement (netlist (candidates: no FRAM/EEPROM, no backup supply)) · [📖](checks/dbg/dbg-24.md) <!-- 21 Oct 2026 -->
- <a id="dbg-25" class="berc-in-progress"></a>⚠️ `DBG-25` Debug or serial line driven by two hosts · impl: mid (`NET-7`) · [📖](checks/dbg/dbg-25.md) <!-- 1 Jan 2027 -->
- <a id="dbg-28" class="berc-in-progress"></a>⚠️ `DBG-28` Capacitor on a programming or debug line · impl: easy (`NET-7`) · [📖](checks/dbg/dbg-28.md) <!-- 1 Jan 2027 -->
- <a id="dbg-26" class="berc-in-progress"></a>🛑 `DBG-26` JTAG chain broken or across unlike IO voltages · impl: mid (`NET-7`, `NET-10`) · [📖](checks/dbg/dbg-26.md) <!-- 1 Jan 2027 -->
- <a id="dbg-27" class="berc-in-progress"></a>⚠️ `DBG-27` JTAG enable pin at the wrong level · impl: mid (`NET-7`, `CFG-5`) · [📖](checks/dbg/dbg-27.md) <!-- 1 Jan 2027 -->

### 🧪 TEST - Test points and testability
- <a id="test-1" class="berc-done"></a>💡 `TEST-1` Unconnected pin without a test point · impl: easy (netlist) · [📖](checks/test/test-1.md) <!-- CHK-11 -->
- <a id="test-2" class="berc-done"></a>💡 `TEST-2` Several test points on one net · impl: easy (netlist, `IMP-5`) · [📖](checks/test/test-2.md) <!-- CHK-153 -->
- <a id="test-3" class="berc-done"></a>💡 `TEST-3` Harness connector pin that the board cannot test itself · impl: hard (`NET-10`, `NET-12`, `CFG-2`) · [📖](checks/test/test-3.md) <!-- CHK-225 -->
- <a id="test-4" class="berc-done"></a>💡 `TEST-4` Power rail or ground without a test point · impl: easy (`NET-5`) · [📖](checks/test/test-4.md) <!-- 21 Oct 2026 -->
- <a id="test-5" class="berc-done"></a>💡 `TEST-5` Bring-up bus without test points · impl: easy (`NET-4` (`NET-12` for pins named by port only)) · [📖](checks/test/test-5.md) <!-- 21 Oct 2026 -->
- <a id="test-6" class="berc-done"></a>💡 `TEST-6` Clock, reset or enable net without a test point · impl: mid (`NET-7`) · [📖](checks/test/test-6.md) <!-- 21 Oct 2026 -->
- <a id="test-7" class="berc-done"></a>💡 `TEST-7` Test point too small or too close for its probe · impl: hard (a layout import (none yet), `CFG-2`) · [📖](checks/test/test-7.md) <!-- 21 Oct 2026 -->
- <a id="test-8" class="berc-done"></a>🛑 `TEST-8` Fixture needle lands on no pad · impl: mid (`NET-13`, layout) · [📖](checks/test/test-8.md) <!-- 7 Dec 2026 -->
- <a id="test-9" class="berc-done"></a>⚠️ `TEST-9` Fixture needle too close to its pad's edge or another pad · impl: mid (`NET-13`, layout) · [📖](checks/test/test-9.md) <!-- 7 Dec 2026 -->
- <a id="test-10" class="berc-done"></a>⚠️ `TEST-10` Two fixture needles on one pad · impl: mid (`NET-13`, layout) · [📖](checks/test/test-10.md) <!-- 7 Dec 2026 -->
- <a id="test-11" class="berc-done"></a>⚠️ `TEST-11` Fixture needle on a pad or hole without a net · impl: mid (`NET-13`, layout) · [📖](checks/test/test-11.md) <!-- 7 Dec 2026 -->

## Documentation and data

### 🧾 BOM - BOM hygiene
- <a id="bom-1" class="berc-done"></a>💡 `BOM-1` Resistor or capacitor values a step apart · impl: easy (`IMP-6`) · [📖](checks/bom/bom-1.md) <!-- CHK-23; split 21 Oct 2026: BOM-11 -->
- <a id="bom-2" class="berc-done"></a>💡 `BOM-2` Capacitor with an odd voltage, size or dielectric · impl: mid (`NET-5`, MPN decoding (no FEATURES id yet)) · [📖](checks/bom/bom-2.md) <!-- CHK-25 -->
- <a id="bom-3" class="berc-done"></a>💡 `BOM-3` Mixed part sizes or mounting types on one board · impl: easy (netlist) · [📖](checks/bom/bom-3.md) <!-- CHK-141 -->
- <a id="bom-4" class="berc-done"></a>💡 `BOM-4` Identical resistors that could be a resistor network · impl: easy (`IMP-6`) · [📖](checks/bom/bom-4.md) <!-- CHK-234 -->
- <a id="bom-5" class="berc-done"></a>🛑 `BOM-5` TODO or "calculate later" value left ≈ BOM-6 · impl: easy (IMP-6) · [📖](checks/bom/bom-5.md) <!-- CHK-230 -->
- <a id="bom-6" class="berc-done"></a>🛑 `BOM-6` "Calculate later" part mounted · impl: easy (IMP-6) · [📖](checks/bom/bom-6.md) <!-- CHK-155 -->
- <a id="bom-7" class="berc-done"></a>💡 `BOM-7` Spare or debug part still fitted for release · impl: judgement (netlist (candidates: debug headers, bypass 0 Ω, test LEDs)) · [📖](checks/bom/bom-7.md) <!-- CHK-224 -->
- <a id="bom-8" class="berc-done"></a>🛑 `BOM-8` LED polarity swapped · impl: easy (`NET-5`) · [📖](checks/bom/bom-8.md) <!-- CHK-200 -->
- <a id="bom-9" class="berc-done"></a>🛑 `BOM-9` Part without a value · impl: easy (netlist) · [📖](checks/bom/bom-9.md) <!-- new 5 Oct 2026, found in code -->
- <a id="bom-10" class="berc-done"></a>⚠️ `BOM-10` Value that does not parse or is not a standard one · impl: easy (IMP-6) · [📖](checks/bom/bom-10.md) <!-- new 5 Oct 2026, found in code -->
- <a id="bom-11" class="berc-done"></a>💡 `BOM-11` Same value in two packages · impl: easy (netlist) · [📖](checks/bom/bom-11.md) <!-- from BOM-1 -->
- <a id="bom-12" class="berc-done"></a>🛑 `BOM-12` Value field disagrees with the MPN · impl: mid (CFG-9, IMP-6) · [📖](checks/bom/bom-12.md) <!-- 21 Oct 2026 -->
- <a id="bom-13" class="berc-done"></a>⚠️ `BOM-13` DNP flag disagrees with the per-variant fields · impl: mid (`IMP-1` (variant data from the schematic), `IMP-8`) · [📖](checks/bom/bom-13.md) <!-- 21 Oct 2026 -->
- <a id="bom-14" class="berc-done"></a>⚠️ `BOM-14` Mounted part without an MPN · impl: easy (netlist) · [📖](checks/bom/bom-14.md) <!-- 21 Oct 2026 -->
- <a id="bom-15" class="berc-in-progress"></a>💡 `BOM-15` MPN obsolete, not for new designs, or single-source · impl: mid (a part lifecycle source (no FEATURES id yet)) · [📖](checks/bom/bom-15.md) <!-- 21 Oct 2026 -->
- <a id="bom-16" class="berc-in-progress"></a>💡 `BOM-16` Tolerance missing or loose on a part in a precision role · impl: mid (`NET-7`, `RPT-6`, MPN decoding) · [📖](checks/bom/bom-16.md) <!-- 21 Oct 2026 -->
- <a id="bom-17" class="berc-done"></a>🛑 `BOM-17` One MPN with two different values (a copy-paste part) · impl: easy (netlist) · [📖](checks/bom/bom-17.md) <!-- 21 Oct 2026 -->
- <a id="bom-18" class="berc-in-progress"></a>💡 `BOM-18` Part of the reference design left out without a reason · impl: judgement (part data (typical application circuits; no FEATURES id yet)) · [📖](checks/bom/bom-18.md) <!-- 21 Oct 2026 -->
- <a id="bom-19" class="berc-in-progress"></a>💡 `BOM-19` Odd one out within a circuit block ≈ BOM-3 (board-wide), PAS-40, PAS-41, ANA-24, ANA-25 · impl: mid (NET-7, NET-23, NET-24, RPT-6) · [📖](checks/bom/bom-19.md) <!-- 23 Oct 2026 -->
- <a id="bom-20" class="berc-done"></a>⚠️ `BOM-20` MPN on the board but not in the parts snapshot · impl: easy (CFG-9) · [📖](checks/bom/bom-20.md) <!-- 25 Nov 2026 -->
- <a id="bom-21" class="berc-done"></a>⚠️ `BOM-21` MPN whose maker is not settled · impl: easy (CFG-9) · [📖](checks/bom/bom-21.md) <!-- 26 Nov 2026 -->
- <a id="bom-22" class="berc-done"></a>⚠️ `BOM-22` Maker field without its MPN field · impl: easy (netlist) · [📖](checks/bom/bom-22.md) <!-- 26 Nov 2026 -->
- <a id="bom-23" class="berc-in-progress"></a>⚠️ `BOM-23` Order codes of one part that name different parts · impl: mid (CFG-5, CFG-9) · [📖](checks/bom/bom-23.md) <!-- 23 Dec 2026 -->
- <a id="bom-24" class="berc-done"></a>🛑 `BOM-24` BOM or placement file does not match the board · impl: mid (IMP-1, IMP-13) · [📖](checks/bom/bom-24.md) <!-- 1 Jan 2027 -->

### 🏷️ NAME - Naming and conventions
- <a id="name-1" class="berc-done"></a>💡 `NAME-1` Inverted signals named in several notations · impl: easy (netlist) · [📖](checks/name/name-1.md) <!-- CHK-63 -->
- <a id="name-2" class="berc-done"></a>💡 `NAME-2` Differential pairs named in several notations · impl: easy (netlist) · [📖](checks/name/name-2.md) <!-- CHK-64 -->
- <a id="name-3" class="berc-done"></a>💡 `NAME-3` Fixed-voltage power net without its voltage in the name · impl: mid (`NET-5` (sources, missing today), MPN decoding for fixed regulators) · [📖](checks/name/name-3.md) <!-- CHK-77 -->
- <a id="name-4" class="berc-in-progress"></a>💡 `NAME-4` UART nets not named by both ends · impl: easy (netlist (`NET-12` for pins named by port only)) · [📖](checks/name/name-4.md) <!-- CHK-165 -->
- <a id="name-5" class="berc-done"></a>💡 `NAME-5` Gap in a designator series ≈ NAME-6 · impl: easy (netlist) · [📖](checks/name/name-5.md) <!-- CHK-49 -->
- <a id="name-6" class="berc-done"></a>💡 `NAME-6` Designators not numbered per page · impl: easy (netlist (sheet path per component)) · [📖](checks/name/name-6.md) <!-- CHK-54 -->
- <a id="name-7" class="berc-done"></a>💡 `NAME-7` No power net name that strict mode can read · impl: easy (`NET-5`) · [📖](checks/name/name-7.md) <!-- CHK-204 -->
- <a id="name-8" class="berc-in-progress"></a>⚠️ `NAME-8` Fixed-voltage name on a net that is not fixed ≈ RAIL-3 · impl: mid (`NET-5`, `CFG-2`) · [📖](checks/name/name-8.md) <!-- 21 Oct 2026 -->
- <a id="name-9" class="berc-done"></a>💡 `NAME-9` IO numbering out of order against the part's pins · impl: easy (netlist) · [📖](checks/name/name-9.md) <!-- 21 Oct 2026 -->
- <a id="name-10" class="berc-done"></a>💡 `NAME-10` Active-low signal without a marker in its name · impl: easy (netlist (`NET-7` for pins whose names carry no marker)) · [📖](checks/name/name-10.md) <!-- 21 Oct 2026 -->
- <a id="name-11" class="berc-done"></a>💡 `NAME-11` Negative rail named without its sign · impl: easy (`NET-5`) · [📖](checks/name/name-11.md) <!-- 21 Oct 2026 -->
- <a id="name-12" class="berc-done"></a>🛑 `NAME-12` Unannotated or duplicate reference designator · impl: easy (netlist) · [📖](checks/name/name-12.md) <!-- 21 Oct 2026 -->
- <a id="name-13" class="berc-done"></a>💡 `NAME-13` Power net name without its source or group ≈ NAME-3 · impl: mid (`NET-5`) · [📖](checks/name/name-13.md) <!-- 31 Oct 2026 -->

### ✏️ DRAW - Drawing style
- <a id="draw-1" class="berc-done"></a>💡 `DRAW-1` Ground symbol not pointing down · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-1.md) <!-- 30 Oct 2026 -->
- <a id="draw-2" class="berc-done"></a>💡 `DRAW-2` Positive supply symbol not pointing up · impl: mid (NET-5, NET-26) · [📖](checks/draw/draw-2.md) <!-- 30 Oct 2026 -->
- <a id="draw-3" class="berc-done"></a>⚠️ `DRAW-3` Pin, wire end or label off the connection grid ≈ WIRE-3 · impl: mid (NET-26) · [📖](checks/draw/draw-3.md) <!-- 30 Oct 2026; KiCad endpoint_off_grid -->
- <a id="draw-4" class="berc-done"></a>⚠️ `DRAW-4` Wire meets another wire without a junction ≈ WIRE-15 · impl: mid (NET-26) · [📖](checks/draw/draw-4.md) <!-- 30 Oct 2026 -->
- <a id="draw-5" class="berc-done"></a>💡 `DRAW-5` Diagonal wire segment · impl: mid (NET-26) · [📖](checks/draw/draw-5.md) <!-- 30 Oct 2026 -->
- <a id="draw-6" class="berc-done"></a>💡 `DRAW-6` Wire on top of another wire, or of zero length · impl: mid (NET-26) · [📖](checks/draw/draw-6.md) <!-- 30 Oct 2026 -->
- <a id="draw-7" class="berc-done"></a>💡 `DRAW-7` Wire running through a symbol body, a field or a label · impl: hard (NET-26) · [📖](checks/draw/draw-7.md) <!-- 30 Oct 2026 -->
- <a id="draw-8" class="berc-done"></a>💡 `DRAW-8` Reference or value reads vertically · impl: mid (NET-26) · [📖](checks/draw/draw-8.md) <!-- 30 Oct 2026 -->
- <a id="draw-9" class="berc-done"></a>💡 `DRAW-9` Text overlaps other text, a symbol or a wire · impl: hard (NET-26) · [📖](checks/draw/draw-9.md) <!-- 30 Oct 2026 -->
- <a id="draw-10" class="berc-done"></a>💡 `DRAW-10` Stacked labels not aligned · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-10.md) <!-- 30 Oct 2026 -->
- <a id="draw-11" class="berc-done"></a>💡 `DRAW-11` Net label written vertically · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-11.md) <!-- 30 Oct 2026 -->
- <a id="draw-12" class="berc-done"></a>ℹ️ `DRAW-12` Symbol drawn against the left-to-right signal flow · impl: mid (NET-7, NET-26) · [📖](checks/draw/draw-12.md) <!-- 30 Oct 2026; info not warning, 31 Oct 2026 -->
- <a id="draw-13" class="berc-done"></a>💡 `DRAW-13` Sheet symbol with inputs on the right or outputs left · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-13.md) <!-- 30 Oct 2026 -->
- <a id="draw-14" class="berc-in-progress"></a>💡 `DRAW-14` Connector drawn in the middle of the circuit · impl: mid (NET-19, NET-26) · [📖](checks/draw/draw-14.md) <!-- 30 Oct 2026 -->
- <a id="draw-15" class="berc-done"></a>💡 `DRAW-15` Decoupling capacitor drawn far from its power pin ≈ LAY-17 · impl: mid (NET-22, NET-26) · [📖](checks/draw/draw-15.md) <!-- 30 Oct 2026 -->
- <a id="draw-16" class="berc-done"></a>💡 `DRAW-16` Drawing too small for its sheet, or into the frame · impl: mid (NET-26) · [📖](checks/draw/draw-16.md) <!-- 30 Oct 2026 -->
- <a id="draw-17" class="berc-done"></a>💡 `DRAW-17` Drawing not centred on the sheet · impl: mid (NET-26) · [📖](checks/draw/draw-17.md) <!-- 30 Oct 2026 -->
- <a id="draw-18" class="berc-done"></a>💡 `DRAW-18` Sheet too dense to read at its paper size · impl: mid (NET-26) · [📖](checks/draw/draw-18.md) <!-- 30 Oct 2026 -->
- <a id="draw-19" class="berc-done"></a>💡 `DRAW-19` Title block without a title, revision or date · impl: mid (NET-26) · [📖](checks/draw/draw-19.md) <!-- 30 Oct 2026 -->
- <a id="draw-20" class="berc-done"></a>⚠️ `DRAW-20` Sheets of one project with different revisions · impl: mid (NET-26) · [📖](checks/draw/draw-20.md) <!-- 30 Oct 2026 -->
- <a id="draw-21" class="berc-done"></a>💡 `DRAW-21` Mixed paper sizes, or a sheet larger than A3 · impl: mid (NET-26) · [📖](checks/draw/draw-21.md) <!-- 30 Oct 2026 -->
- <a id="draw-22" class="berc-done"></a>💡 `DRAW-22` Reference designator hidden on a placed part · impl: mid (NET-26) · [📖](checks/draw/draw-22.md) <!-- 30 Oct 2026 -->
- <a id="draw-23" class="berc-done"></a>⚠️ `DRAW-23` Field says not fitted, but the DNP attribute is not set ≈ BOM-13 · impl: mid (NET-20) · [📖](checks/draw/draw-23.md) <!-- 30 Oct 2026 -->
- <a id="draw-24" class="berc-done"></a>💡 `DRAW-24` Text smaller than 1.27 mm · impl: mid (NET-26) · [📖](checks/draw/draw-24.md) <!-- 30 Oct 2026 -->
- <a id="draw-25" class="berc-done"></a>💡 `DRAW-25` Sheet without a meaningful name, or a title used twice · impl: mid (NET-26) · [📖](checks/draw/draw-25.md) <!-- 30 Oct 2026 -->
- <a id="draw-26" class="berc-in-progress"></a>💡 `DRAW-26` Calculated part without a note that gives the calculation · impl: judgement (NET-23, NET-26) · [📖](checks/draw/draw-26.md) <!-- 30 Oct 2026 -->
- <a id="draw-27" class="berc-done"></a>💡 `DRAW-27` Colour set by hand on a wire, label or text · impl: mid (NET-26) · [📖](checks/draw/draw-27.md) <!-- 30 Oct 2026; off by default since 31 Oct 2026: only for black and white PDFs -->
- <a id="draw-28" class="berc-done"></a>💡 `DRAW-28` Label not lying on its wire · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-28.md) <!-- 31 Oct 2026 -->
- <a id="draw-29" class="berc-done"></a>💡 `DRAW-29` Pin joined directly to another pin without a wire · impl: mid (NET-26) · [📖](checks/draw/draw-29.md) <!-- 31 Oct 2026 -->
- <a id="draw-30" class="berc-done"></a>💡 `DRAW-30` Several power symbols of one rail on one pin group · impl: mid (NET-21, NET-26) · [📖](checks/draw/draw-30.md) <!-- 31 Oct 2026 -->
- <a id="draw-31" class="berc-in-progress"></a>💡 `DRAW-31` Section of a sheet without a heading · impl: judgement (NET-26) · [📖](checks/draw/draw-31.md) <!-- 31 Oct 2026 -->
- <a id="draw-32" class="berc-done"></a>💡 `DRAW-32` Free-standing text, or a note of no known kind · impl: mid (NET-26) · [📖](checks/draw/draw-32.md) <!-- 31 Oct 2026 -->
- <a id="draw-33" class="berc-in-progress"></a>💡 `DRAW-33` Note laid out as a table in plain text · impl: judgement (NET-26) · [📖](checks/draw/draw-33.md) <!-- 31 Oct 2026 -->
- <a id="draw-34" class="berc-done"></a>💡 `DRAW-34` Items closer than their clearance margins ≈ DRAW-9 · impl: hard (NET-26) · [📖](checks/draw/draw-34.md) <!-- 31 Oct 2026 -->
- <a id="draw-35" class="berc-done"></a>💡 `DRAW-35` Capacitor between a rail and ground drawn horizontal · impl: mid (NET-5, NET-26) · [📖](checks/draw/draw-35.md) <!-- 31 Oct 2026 -->
- <a id="draw-36" class="berc-done"></a>💡 `DRAW-36` Near-miss alignment ≈ DRAW-10 · impl: mid (NET-26) · [📖](checks/draw/draw-36.md) <!-- 31 Oct 2026 -->
- <a id="draw-37" class="berc-in-progress"></a>💡 `DRAW-37` Note box about a part without a leader to it · impl: judgement (NET-26) · [📖](checks/draw/draw-37.md) <!-- 31 Oct 2026 -->
- <a id="draw-38" class="berc-done"></a>💡 `DRAW-38` Leader line crosses a wire, a part or text · impl: hard (NET-26) · [📖](checks/draw/draw-38.md) <!-- 31 Oct 2026 -->
- <a id="draw-40" class="berc-done"></a>💡 `DRAW-40` Wiring much longer than it needs to be · impl: hard (NET-26) · [📖](checks/draw/draw-40.md) <!-- 31 Oct 2026 -->
- <a id="draw-39" class="berc-done"></a>💡 `DRAW-39` Nets that run together drawn as single labels · impl: mid (NET-26, TOOL-22) · [📖](checks/draw/draw-39.md) <!-- 31 Oct 2026 -->
- <a id="draw-41" class="berc-done"></a>💡 `DRAW-41` Wire bending right at a pin or a power symbol · impl: mid (NET-26) · [📖](checks/draw/draw-41.md) <!-- 31 Oct 2026 -->
- <a id="draw-42" class="berc-done"></a>💡 `DRAW-42` Touching items too close in colour · impl: mid (NET-26) · [📖](checks/draw/draw-42.md) <!-- 31 Oct 2026 -->
- <a id="draw-43" class="berc-done"></a>💡 `DRAW-43` Sentence starting with a lower-case letter · impl: easy (NET-26) · [📖](checks/draw/draw-43.md) <!-- 31 Oct 2026 -->
- <a id="draw-44" class="berc-done"></a>💡 `DRAW-44` Two sections of a sheet closer than the section gap · impl: hard (NET-26) · [📖](checks/draw/draw-44.md) <!-- 31 Oct 2026 -->
- <a id="draw-45" class="berc-done"></a>💡 `DRAW-45` Section headings just off a shared row or column ≈ DRAW-36 · impl: mid (NET-26) · [📖](checks/draw/draw-45.md) <!-- 31 Oct 2026 -->
- <a id="draw-46" class="berc-done"></a>💡 `DRAW-46` Leader into a small part off centre or not diagonal · impl: mid (NET-26) · [📖](checks/draw/draw-46.md) <!-- 31 Oct 2026 -->
- <a id="draw-47" class="berc-done"></a>💡 `DRAW-47` Run-on note text · impl: easy (NET-26) · [📖](checks/draw/draw-47.md) <!-- 31 Oct 2026 -->
- <a id="draw-48" class="berc-done"></a>💡 `DRAW-48` Functional block with no note on its sheet · impl: mid (NET-26) · [📖](checks/draw/draw-48.md) <!-- 25 Nov 2026 -->
- <a id="draw-49" class="berc-done"></a>⚠️ `DRAW-49` Placeholder left in a note, a text or a field ≈ BOM-5 · impl: easy (NET-26) · [📖](checks/draw/draw-49.md) <!-- 25 Nov 2026 -->
- <a id="draw-50" class="berc-done"></a>⚠️ `DRAW-50` Note reference to a note the notes file does not have · impl: mid (NET-26, CFG-2) · [📖](checks/draw/draw-50.md) <!-- 25 Nov 2026 -->
- <a id="draw-51" class="berc-done"></a>ℹ️ `DRAW-51` Block name that contradicts its parts · impl: mid (NET-26) · [📖](checks/draw/draw-51.md) <!-- 25 Nov 2026 -->
- <a id="draw-52" class="berc-done"></a>⚠️ `DRAW-52` Parts joined to their sheet by labels alone · impl: mid (NET-26) · [📖](checks/draw/draw-52.md) <!-- 30 Nov 2026 -->
- <a id="draw-53" class="berc-done"></a>⚠️ `DRAW-53` Sheet joined by labels more than by wires · impl: mid (NET-26) · [📖](checks/draw/draw-53.md) <!-- 30 Nov 2026 -->
- <a id="draw-54" class="berc-done"></a>💡 `DRAW-54` Part far from the other parts of its nets · impl: mid (NET-5, NET-26) · [📖](checks/draw/draw-54.md) <!-- 30 Nov 2026 -->
- <a id="draw-56" class="berc-done"></a>⚠️ `DRAW-56` Net in pieces where a wire would do ≈ DRAW-52, ≈ DRAW-54 · impl: hard (NET-26) · [📖](checks/draw/draw-56.md) <!-- 14 Dec 2026 -->
- <a id="draw-57" class="berc-done"></a>💡 `DRAW-57` The same circuit drawn twice · impl: mid (NET-5) · [📖](checks/draw/draw-57.md) <!-- 14 Dec 2026 -->
- <a id="draw-58" class="berc-done"></a>💡 `DRAW-58` Blocks joined by labels where wires would do · impl: mid (NET-26, TOOL-22) · [📖](checks/draw/draw-58.md) <!-- 14 Dec 2026 -->
- <a id="draw-59" class="berc-done"></a>⚠️ `DRAW-59` Bus broken out into labels where wires would do · impl: mid (NET-26) · [📖](checks/draw/draw-59.md) <!-- 15 Dec 2026 -->

### 📚 LIB - Library, symbols and footprints
- <a id="lib-1" class="berc-in-progress"></a>⚠️ `LIB-1` Symbol pin names differ from the same part elsewhere · impl: mid (CFG-5, NET-7) · [📖](checks/lib/lib-1.md) <!-- CHK-78; split 21 Oct 2026: LIB-4, LIB-5 -->
- <a id="lib-2" class="berc-in-progress"></a>⚠️ `LIB-2` Connector pinout differs from its standard · impl: mid (CFG-5, CFG-2) · [📖](checks/lib/lib-2.md) <!-- CHK-116 -->
- <a id="lib-3" class="berc-done"></a>⚠️ `LIB-3` MOSFET symbol pins not named G/D/S · impl: easy (netlist) · [📖](checks/lib/lib-3.md) <!-- new 5 Oct 2026, found in code -->
- <a id="lib-4" class="berc-done"></a>⚠️ `LIB-4` Wrong pin electrical type · impl: mid (NET-7, IMP-9, IMP-10) · [📖](checks/lib/lib-4.md) <!-- from LIB-1 -->
- <a id="lib-5" class="berc-done"></a>⚠️ `LIB-5` Symbol pins missing or duplicated against the package · impl: mid (netlist, CFG-5) · [📖](checks/lib/lib-5.md) <!-- from LIB-1 -->
- <a id="lib-6" class="berc-done"></a>🛑 `LIB-6` Footprint does not match the MPN's package · impl: mid (CFG-9) · [📖](checks/lib/lib-6.md) <!-- 21 Oct 2026 -->
- <a id="lib-7" class="berc-in-progress"></a>⚠️ `LIB-7` Symbol pin name hides a shared special function · impl: mid (NET-12, IMP-9) · [📖](checks/lib/lib-7.md) <!-- 21 Oct 2026 -->
- <a id="lib-8" class="berc-in-progress"></a>⚠️ `LIB-8` Footprint pads too small or too large for the terminals · impl: hard (TOOL-3, CFG-5) · [📖](checks/lib/lib-8.md) <!-- 21 Oct 2026 -->
- <a id="lib-9" class="berc-in-progress"></a>💡 `LIB-9` Footprint without a pin-1 or polarity mark · impl: hard (TOOL-3) · [📖](checks/lib/lib-9.md) <!-- 21 Oct 2026 -->
- <a id="lib-10" class="berc-done"></a>🛑 `LIB-10` Exposed pad not connected, or connected when it must float ≈ WIRE-8 · impl: mid (NET-7, CFG-5) · [📖](checks/lib/lib-10.md) <!-- 21 Oct 2026 -->
- <a id="lib-11" class="berc-in-progress"></a>🛑 `LIB-11` Symbol pins mapped to wrong pads on a polarized part ≈ BOM-8 · impl: mid (CFG-5, NET-7) · [📖](checks/lib/lib-11.md) <!-- 21 Oct 2026 -->
- <a id="lib-12" class="berc-done"></a>💡 `LIB-12` Footprint without a courtyard ≈ LAY-3 · impl: mid (TOOL-3) · [📖](checks/lib/lib-12.md) <!-- 21 Oct 2026 -->
- <a id="lib-13" class="berc-done"></a>⚠️ `LIB-13` Units of one symbol disagree on footprint, value or power · impl: mid (TOOL-3, IMP-1) · [📖](checks/lib/lib-13.md) <!-- 21 Oct 2026 -->
- <a id="lib-14" class="berc-done"></a>⚠️ `LIB-14` Unit of a multi-unit part not placed ≈ ANA-11 · impl: easy (IMP-1) · [📖](checks/lib/lib-14.md) <!-- 21 Oct 2026 -->
- <a id="lib-15" class="berc-done"></a>⚠️ `LIB-15` Symbol without power pins ≈ WIRE-10 · impl: easy (netlist) · [📖](checks/lib/lib-15.md) <!-- 21 Oct 2026 -->
- <a id="lib-16" class="berc-done"></a>🛑 `LIB-16` Symbol pin without a pad, or pad without a pin · impl: mid (TOOL-3, IMP-1) · [📖](checks/lib/lib-16.md) <!-- 21 Oct 2026 -->
- <a id="lib-17" class="berc-in-progress"></a>⚠️ `LIB-17` Symbol or footprint link out of date · impl: mid (TOOL-3) · [📖](checks/lib/lib-17.md) <!-- 21 Oct 2026 -->
- <a id="lib-18" class="berc-in-progress"></a>🛑 `LIB-18` Footprint mirrored from a bottom view · impl: judgement (TOOL-3) · [📖](checks/lib/lib-18.md) <!-- 21 Oct 2026 -->
- <a id="lib-19" class="berc-done"></a>⚠️ `LIB-19` Hidden pin not grouped with a pin of the same meaning ≈ WIRE-10 · impl: easy (netlist) · [📖](checks/lib/lib-19.md) <!-- 6 Nov 2026; TPD6S300A pins 16 / 17 -->
- <a id="lib-20" class="berc-done"></a>ℹ️ `LIB-20` Placed footprint overrides the symbol's own `Footprint` · impl: easy (TOOL-10) · [📖](checks/lib/lib-20.md) <!-- 13 Nov 2026 -->
- <a id="lib-21" class="berc-done"></a>⚠️ `LIB-21` Library outside the project's allowed set · impl: easy (TOOL-10, CFG-2) · [📖](checks/lib/lib-21.md) <!-- 13 Nov 2026 -->
- <a id="lib-22" class="berc-in-progress"></a>⚠️ `LIB-22` 3D model file missing or unreadable · impl: easy (IMP-21, IMP-20) · [📖](checks/lib/lib-22.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-23" class="berc-in-progress"></a>⚠️ `LIB-23` 3D model reaches out of the courtyard ≈ LAY-3 · impl: mid (TOOL-12) · [📖](checks/lib/lib-23.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-24" class="berc-in-progress"></a>⚠️ `LIB-24` Copper pad without a lead of the 3D model on it · impl: mid (TOOL-12) · [📖](checks/lib/lib-24.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-25" class="berc-done"></a>⚠️ `LIB-25` 3D model scaled · impl: easy (IMP-21) · [📖](checks/lib/lib-25.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-26" class="berc-in-progress"></a>💡 `LIB-26` 3D model file not in millimetres · impl: easy (IMP-20) · [📖](checks/lib/lib-26.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-27" class="berc-done"></a>⚠️ `LIB-27` 3D model turned by an odd angle · impl: easy (IMP-21) · [📖](checks/lib/lib-27.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-28" class="berc-done"></a>💡 `LIB-28` Footprint with no 3D model shown · impl: easy (IMP-21) · [📖](checks/lib/lib-28.md) <!-- 13 Nov 2026, TOOL-12 -->
- <a id="lib-29" class="berc-done"></a>⚠️ `LIB-29` Placed symbol carrying a `ki_` field · impl: easy · [📖](checks/lib/lib-29.md) <!-- 26 Nov 2026 -->
- <a id="lib-30" class="berc-planned"></a>⚠️ `LIB-30` Dropped: `mx3:` Datasheet link check · impl: easy · [📖](checks/lib/lib-30.md)
- <a id="lib-31" class="berc-done"></a>⚠️ `LIB-31` Footprint attribute disagrees with its pads ≈ BOM-3 · impl: easy (TOOL-3) · [📖](checks/lib/lib-31.md) <!-- 29 Nov 2026 -->
- <a id="lib-32" class="berc-done"></a>🛑 `LIB-32` Variant's symbol has other pins than the base symbol · impl: mid (IMP-13) · [📖](checks/lib/lib-32.md) <!-- 1 Jan 2027 -->

## Layout

### 📐 LAY - Layout, placement and fabrication
- <a id="lay-1" class="berc-in-progress"></a>🛑 `LAY-1` Schematic and layout do not match · impl: mid (TOOL-2, TOOL-3) · [📖](checks/lay/lay-1.md) <!-- CHK-229 -->
- <a id="lay-2" class="berc-in-progress"></a>⚠️ `LAY-2` Part or test point outside its area · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-2.md) <!-- CHK-154 -->
- <a id="lay-3" class="berc-in-progress"></a>⚠️ `LAY-3` Courtyard missing or uneven around its part · impl: hard (TOOL-3) · [📖](checks/lay/lay-3.md) <!-- CHK-219 -->

    Check that cortyard is equidistant from 3D boundary.

    Add a proper one if requested.

- <a id="lay-4" class="berc-in-progress"></a>💡 `LAY-4` Signal layer without a ground plane beside it · impl: mid (TOOL-3) · [📖](checks/lay/lay-4.md) <!-- CHK-232 -->

    SGGS for 4L recommend

- <a id="lay-5" class="berc-done"></a>⚠️ `LAY-5` Ground pours joined by too few stitching vias · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-5.md) <!-- CHK-233 -->

    6 vias in each wavelength of highest frequency signal to not excite the cavity

    [https://youtu.be/kdCJxdR7L_I?si=rVgj4WJCnR0p1eez](https://youtu.be/kdCJxdR7L_I?si=rVgj4WJCnR0p1eez)

- <a id="lay-6" class="berc-in-progress"></a>⚠️ `LAY-6` Polarized part without a pin-1 mark on the silk · impl: hard (TOOL-3) · [📖](checks/lay/lay-6.md) <!-- 21 Oct 2026 -->
- <a id="lay-7" class="berc-done"></a>💡 `LAY-7` Test point without its net name on the silk · impl: mid (TOOL-3) · [📖](checks/lay/lay-7.md) <!-- 21 Oct 2026 -->
- <a id="lay-8" class="berc-done"></a>⚠️ `LAY-8` No fiducials on a machine-assembled board · impl: mid (TOOL-3, CFG-2) · [📖](checks/lay/lay-8.md) <!-- 21 Oct 2026 -->
- <a id="lay-9" class="berc-done"></a>💡 `LAY-9` No tooling holes or panel rails · impl: mid (TOOL-3, CFG-2) · [📖](checks/lay/lay-9.md) <!-- 1 Jan 2027 -->
- <a id="lay-10" class="berc-done"></a>💡 `LAY-10` Large pad with a full paste aperture · impl: mid (TOOL-3) · [📖](checks/lay/lay-10.md) <!-- 21 Oct 2026 -->
- <a id="lay-11" class="berc-in-progress"></a>💡 `LAY-11` Small parts too close for hand assembly · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-11.md) <!-- 21 Oct 2026 -->
- <a id="lay-12" class="berc-done"></a>⚠️ `LAY-12` Big through-hole pad in a plane without thermal relief · impl: mid (TOOL-3) · [📖](checks/lay/lay-12.md) <!-- 21 Oct 2026 -->
- <a id="lay-13" class="berc-in-progress"></a>🛑 `LAY-13` Track barely touching a via or pad · impl: hard (TOOL-3) · [📖](checks/lay/lay-13.md) <!-- 21 Oct 2026 -->
- <a id="lay-14" class="berc-done"></a>🛑 `LAY-14` Creepage or clearance too small across high voltage · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-14.md) <!-- 1 Jan 2027 -->
- <a id="lay-15" class="berc-done"></a>⚠️ `LAY-15` Mounting hole without a ground or isolation decision · impl: hard (TOOL-3) · [📖](checks/lay/lay-15.md) <!-- 21 Oct 2026 -->
- <a id="lay-16" class="berc-in-progress"></a>⚠️ `LAY-16` Trace width below the current it carries · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-16.md) <!-- 21 Oct 2026 -->
- <a id="lay-17" class="berc-in-progress"></a>⚠️ `LAY-17` Decoupling capacitor far from its pin · impl: hard (TOOL-3, NET-7) · [📖](checks/lay/lay-17.md) <!-- 21 Oct 2026 -->
- <a id="lay-18" class="berc-in-progress"></a>💡 `LAY-18` No keep-out under the antenna or around the crystal · impl: hard (TOOL-3) · [📖](checks/lay/lay-18.md) <!-- 21 Oct 2026 -->
- <a id="lay-19" class="berc-in-progress"></a>💡 `LAY-19` Assembly drawing without marking codes · impl: judgement (CFG-5) · [📖](checks/lay/lay-19.md) <!-- 21 Oct 2026 -->
- <a id="lay-20" class="berc-done"></a>💡 `LAY-20` Pin 1 turned differently on connectors of one type · impl: mid (TOOL-3) · [📖](checks/lay/lay-20.md) <!-- 21 Oct 2026 -->
- <a id="lay-21" class="berc-in-progress"></a>💡 `LAY-21` Silk without revision, date code or serial blank · impl: mid (TOOL-3) · [📖](checks/lay/lay-21.md) <!-- 21 Oct 2026 -->
- <a id="lay-22" class="berc-in-progress"></a>⚠️ `LAY-22` Copper or parts too close to the board edge or V-score · impl: hard (TOOL-3) · [📖](checks/lay/lay-22.md) <!-- 21 Oct 2026 -->
- <a id="lay-23" class="berc-in-progress"></a>💡 `LAY-23` Silk over pads, text too small, bottom text not mirrored · impl: hard (TOOL-3) · [📖](checks/lay/lay-23.md) <!-- 21 Oct 2026 -->
- <a id="lay-24" class="berc-in-progress"></a>💡 `LAY-24` Fab notes without stackup, impedance or IPC-356 netlist · impl: judgement (CFG-2) · [📖](checks/lay/lay-24.md) <!-- 21 Oct 2026 -->
- <a id="lay-25" class="berc-in-progress"></a>💡 `LAY-25` Hot part next to a sensitive one · impl: hard (TOOL-3, RPT-2, NET-7) · [📖](checks/lay/lay-25.md) <!-- 21 Oct 2026 -->
- <a id="lay-26" class="berc-in-progress"></a>⚠️ `LAY-26` Fast signal crosses a gap in its reference plane · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-26.md) <!-- 1 Jan 2027 -->
- <a id="lay-27" class="berc-done"></a>⚠️ `LAY-27` Fast signal changes its reference plane without a return via · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-27.md) <!-- 1 Jan 2027 -->
- <a id="lay-28" class="berc-planned"></a>⚠️ `LAY-28` Differential pair skewed, uncoupled or uneven · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-28.md)
- <a id="lay-29" class="berc-planned"></a>🛑 `LAY-29` Bus lines of unequal length · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-29.md)
- <a id="lay-27" class="berc-planned"></a>⚠️ `LAY-27` Fast signal changes its reference plane without a return via · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-27.md)
- <a id="lay-28" class="berc-done"></a>⚠️ `LAY-28` Differential pair skewed, uncoupled or uneven · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-28.md) <!-- 1 Jan 2027 -->
- <a id="lay-29" class="berc-in-progress"></a>🛑 `LAY-29` Bus lines of unequal length · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-29.md) <!-- 1 Jan 2027 -->
- <a id="lay-30" class="berc-planned"></a>⚠️ `LAY-30` Protection part far from its connector or after the branch · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-30.md)
- <a id="lay-30" class="berc-in-progress"></a>⚠️ `LAY-30` Protection part far from its connector or after the branch · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-30.md) <!-- 1 Jan 2027 -->
- <a id="lay-31" class="berc-planned"></a>⚠️ `LAY-31` Hot loop of a converter too large · impl: hard (TOOL-3) · [📖](checks/lay/lay-31.md)
- <a id="lay-32" class="berc-planned"></a>⚠️ `LAY-32` Feedback or sense track far from its pin or beside the switch node · impl: hard (TOOL-3) · [📖](checks/lay/lay-32.md)
- <a id="lay-31" class="berc-in-progress"></a>⚠️ `LAY-31` Hot loop of a converter too large · impl: hard (TOOL-3) · [📖](checks/lay/lay-31.md) <!-- 1 Jan 2027 -->
- <a id="lay-32" class="berc-in-progress"></a>⚠️ `LAY-32` Feedback or sense track far from its pin or beside the switch node · impl: hard (TOOL-3) · [📖](checks/lay/lay-32.md) <!-- 1 Jan 2027 -->
- <a id="lay-33" class="berc-planned"></a>⚠️ `LAY-33` Exposed pad without enough thermal vias · impl: mid (TOOL-3) · [📖](checks/lay/lay-33.md)
- <a id="lay-34" class="berc-planned"></a>⚠️ `LAY-34` Open via in a solder pad · impl: mid (TOOL-3) · [📖](checks/lay/lay-34.md)
- <a id="lay-35" class="berc-done"></a>💡 `LAY-35` Small part with uneven copper on its two pads · impl: hard (TOOL-3) · [📖](checks/lay/lay-35.md) <!-- 1 Jan 2027 -->
- <a id="lay-36" class="berc-done"></a>🛑 `LAY-36` Pad without a mask opening or paste · impl: mid (TOOL-3) · [📖](checks/lay/lay-36.md) <!-- 1 Jan 2027 -->
- <a id="lay-33" class="berc-in-progress"></a>⚠️ `LAY-33` Exposed pad without enough thermal vias · impl: mid (TOOL-3) · [📖](checks/lay/lay-33.md) <!-- 1 Jan 2027 -->
- <a id="lay-34" class="berc-done"></a>⚠️ `LAY-34` Open via in a solder pad · impl: mid (TOOL-3) · [📖](checks/lay/lay-34.md) <!-- 1 Jan 2027 -->
- <a id="lay-35" class="berc-planned"></a>💡 `LAY-35` Small part with uneven copper on its two pads · impl: hard (TOOL-3) · [📖](checks/lay/lay-35.md)
- <a id="lay-36" class="berc-planned"></a>🛑 `LAY-36` Pad without a mask opening or paste · impl: mid (TOOL-3) · [📖](checks/lay/lay-36.md)
- <a id="lay-37" class="berc-planned"></a>🛑 `LAY-37` Board feature below the fab's limits · impl: mid (TOOL-3, CFG-2) · [📖](checks/lay/lay-37.md)
- <a id="lay-38" class="berc-done"></a>🛑 `LAY-38` Part bodies overlap or hang over a cutout · impl: hard (TOOL-3) · [📖](checks/lay/lay-38.md) <!-- 1 Jan 2027 -->
- <a id="lay-37" class="berc-in-progress"></a>🛑 `LAY-37` Board feature below the fab's limits · impl: mid (TOOL-3, CFG-2) · [📖](checks/lay/lay-37.md) <!-- 1 Jan 2027 -->
- <a id="lay-38" class="berc-planned"></a>🛑 `LAY-38` Part bodies overlap or hang over a cutout · impl: hard (TOOL-3) · [📖](checks/lay/lay-38.md)
- <a id="lay-39" class="berc-planned"></a>🛑 `LAY-39` Connector faces into the board · impl: hard (TOOL-3) · [📖](checks/lay/lay-39.md)
- <a id="lay-40" class="berc-planned"></a>🛑 `LAY-40` Part, via or copper step in a flex bend · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-40.md)
- <a id="lay-41" class="berc-done"></a>💡 `LAY-41` Fast track along the edge of its plane · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-41.md) <!-- 1 Jan 2027 -->
- <a id="lay-40" class="berc-done"></a>🛑 `LAY-40` Part, via or copper step in a flex bend · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-40.md) <!-- 1 Jan 2027 -->
- <a id="lay-41" class="berc-planned"></a>💡 `LAY-41` Fast track along the edge of its plane · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-41.md)
- <a id="lay-42" class="berc-planned"></a>💡 `LAY-42` Clock beside a line that leaves the board · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-42.md)
- <a id="lay-38" class="berc-planned"></a>🛑 `LAY-38` Part bodies overlap or hang over a cutout · impl: hard (TOOL-3) · [📖](checks/lay/lay-38.md)
- <a id="lay-39" class="berc-in-progress"></a>🛑 `LAY-39` Connector faces into the board · impl: hard (TOOL-3) · [📖](checks/lay/lay-39.md) <!-- 1 Jan 2027 -->
- <a id="lay-40" class="berc-planned"></a>🛑 `LAY-40` Part, via or copper step in a flex bend · impl: hard (TOOL-3, CFG-2) · [📖](checks/lay/lay-40.md)
- <a id="lay-41" class="berc-planned"></a>💡 `LAY-41` Fast track along the edge of its plane · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-41.md)
- <a id="lay-42" class="berc-in-progress"></a>💡 `LAY-42` Clock beside a line that leaves the board · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-42.md) <!-- 1 Jan 2027 -->
- <a id="lay-43" class="berc-planned"></a>⚠️ `LAY-43` Series or filter part at the wrong end of its line · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-43.md)
- <a id="lay-44" class="berc-planned"></a>💡 `LAY-44` Long fast line without termination · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-44.md)
- <a id="lay-45" class="berc-planned"></a>💡 `LAY-45` Stub on a fast net · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-45.md)
- <a id="lay-43" class="berc-done"></a>⚠️ `LAY-43` Series or filter part at the wrong end of its line · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-43.md) <!-- 1 Jan 2027 -->
- <a id="lay-44" class="berc-done"></a>💡 `LAY-44` Long fast line without termination · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-44.md) <!-- 1 Jan 2027 -->
- <a id="lay-45" class="berc-done"></a>💡 `LAY-45` Stub on a fast net · impl: hard (TOOL-3, NET-37) · [📖](checks/lay/lay-45.md) <!-- 1 Jan 2027 -->
- <a id="lay-46" class="berc-planned"></a>🛑 `LAY-46` Hole does not fit the lead · impl: hard (TOOL-3, IMP-20) · [📖](checks/lay/lay-46.md)
- <a id="lay-47" class="berc-done"></a>💡 `LAY-47` Part opposite a BGA · impl: mid (TOOL-3) · [📖](checks/lay/lay-47.md) <!-- 1 Jan 2027 -->
- <a id="lay-46" class="berc-in-progress"></a>🛑 `LAY-46` Hole does not fit the lead · impl: hard (TOOL-3, IMP-20) · [📖](checks/lay/lay-46.md) <!-- 1 Jan 2027 -->
- <a id="lay-47" class="berc-planned"></a>💡 `LAY-47` Part opposite a BGA · impl: mid (TOOL-3) · [📖](checks/lay/lay-47.md)
