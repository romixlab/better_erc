# I2C checks

The `I2C` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **UM10204** · NXP, *I²C-bus specification and user manual*, Rev. 7.0 (October 2021). The bus standard; section and table numbers below refer to it (fetched 21 Oct 2026 through a headless browser, nxp.com refuses plain HTTP clients). [nxp.com/docs/en/user-guide/UM10204.pdf](https://www.nxp.com/docs/en/user-guide/UM10204.pdf)
- **SLVA689** · TI, *I2C Bus Pullup Resistor Calculation* (2015). [ti.com/lit/an/slva689](https://www.ti.com/lit/an/slva689/slva689.pdf)
- **SLVA704** · TI, *Understanding the I2C Bus* (2015). [ti.com/lit/an/slva704](https://www.ti.com/lit/an/slva704/slva704.pdf)
- **SCPA054** · TI, *Why, When, and How to use I2C Buffers* (2018). [ti.com/lit/an/scpa054](https://www.ti.com/lit/an/scpa054/scpa054.pdf)
- **SMBus 3.1** · SBS-IF, *System Management Bus (SMBus) Specification*, v3.1 (2018). [smbus.org/specs](http://smbus.org/specs/SMBus_3_1_20180319.pdf)
- **Wikipedia, I²C** · a readable overview with the reserved-address table and the SMBus differences. [en.wikipedia.org/wiki/I²C](https://en.wikipedia.org/wiki/I%C2%B2C)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 14 (serial buses).

## Which nets are a bus

A pair of nets is an I2C bus when one of these says so, the first that does:

1. **Their names.** `SCL` and `SDA` in the same place and in any case (`/SCL1_3V3` with `/SDA1_3V3`, `/scl` with `/sda`), or `CLK` and `DAT` or `DATA` in a name that says `I2C` (`/I2C1_CLK` with `/I2C1_DAT`). `CLK` alone is never enough: SPI, SWD and SD cards have one too. A name that KiCad makes from a pin (`Net-(U1-SCL)`) does not count: the pins decide.
2. **The parts between them and a known bus.** The nets behind series resistors of a bus belong to it.
3. **The pins on them.** A part has its `SCL` pin on one net and its `SDA` pin on the other, by the pin's name or the function chosen on it, and the nets go on to another part. When the part's pins serve SPI as well (`SCL/SCLK` with `SDA/SDI`, or a chip select on a signal beside them), the MCU decides: its pins have to be SCL and SDA of one peripheral by the vendor's data, and the clock's pin no SPI clock. An MCU's pin named for its port and all its functions (`PB6/I2C1_SCL`) only says what it can be, and makes no bus.

A pair that is still open is not judged. The report's notes name it with the reason: pins that serve I2C and SPI, MCU pins that can be I2C on nets with a resistor or a tie, an SPI clock pin on the same net, or names for SMBus only. Naming the nets `SCL` and `SDA` settles it.

## Shared settings

[I2C-8](i2c-8.md), [I2C-15](i2c-15.md) and [I2C-21](i2c-21.md) judge the same estimate of a line's capacitance against the limits of one bus speed. Their settings go in the `[i2c]` table of the [project file](../../project-file.md), once for the board, or on the command line as `--set i2c.NAME=VALUE`:

```toml
[i2c]
bus_speed = "400k"
cable_capacitance = 100
```

| Setting | Default | What it does |
|---|---|---|
| `i2c.bus_speed` | `100k` | `100k`, `400k` or `1M`: the SCL frequency of the buses, which sets the longest rise time (1000, 300 or 120 ns) and the most capacitance on a line (400 pF, 550 pF at `1M`) |
| `i2c.pin_capacitance` | 10 pF | assumed capacitance of an IC or transistor pin on a line |
| `i2c.trace_capacitance` | 1.5 pF/cm | assumed capacitance of the routed trace, counted when the board file is there |
| `i2c.cable_capacitance` | 0 pF | capacitance of the cable, and of what is behind it, on each line of a bus that reaches a connector |

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`I2C-1` No pull-ups on an I2C bus](i2c-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-2` More than one pair of pull-ups on an I2C bus](i2c-2.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-3` I2C pull-up from two series resistors to nowhere](i2c-3.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-4` I2C pull-up to a net that is not a rail](i2c-4.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-5` I2C address collision](i2c-5.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`I2C-6` I2C on a connector that suggests a cable](i2c-6.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`I2C-7` Series resistor on an I2C line too high](i2c-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-8` I2C pull-up too weak for the bus speed](i2c-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-9` I2C pull-up outside the recommended range](i2c-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-10` SCL and SDA pull-ups of different value](i2c-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-11` Unpowered I2C device holds the bus low](i2c-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-12` SMBus device on an I2C bus](i2c-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`I2C-13` I2C static-offset buffers in series, or facing a low VIL](i2c-13.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-14` Push-pull auto-direction shifter on I2C](i2c-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-15` I2C mux channels that can join colliding devices](i2c-15.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-16` I2C device at a reserved address](i2c-16.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-17` I2C address strap floating](i2c-17.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-18` I2C bus segment without its own pull-ups](i2c-18.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`I2C-19` I2C segment pull-ups to a rail that can be off](i2c-19.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`I2C-20` Clock-stretching I2C device on a master that cannot stretch](i2c-20.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`I2C-21` I2C bus capacitance over 400 pF](i2c-21.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`I2C-22` Several masters on one I2C bus](i2c-22.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->
