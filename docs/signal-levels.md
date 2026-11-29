# The signal-level database

The crate `erc_levels` holds what each logic family, bus and differential standard defines for its levels: supply ranges, input thresholds, output levels with their test currents, input currents, hysteresis, differential swing and common mode, termination. It is the source of limits for level checks such as [LVL-2](checks/lvl/lvl-2.md) and for simulations, so that no number is typed from memory. No check reads it yet; this page is for anyone who uses the levels from Rust or adds a family.

## Reading a level

A family is looked up by its id, its supplies are set, and each level evaluates to a min, typical and max value. The input high threshold of I²C Fast-mode at 3.3 V:

```rust
use erc_levels::{Corner, Database, Volts};

let family = Database::builtin().get("i2c-fm").ok_or("no family i2c-fm")?;
let mut env = family.env(Corner::Typ)?;
env.insert("VDD".into(), Volts::try_new(3.3).map_err(|e| e.to_string())?);
for level in family.levels("VIH") {
    let [min, _, max] = level.volts(&env)?.ok_or("not a voltage")?;
    println!("VIH min {:?} max {:?}", min.map(|v| v.get()), max.map(|v| v.get()));
}
```

```text
VIH min Some(2.3099999999999996) max Some(3.8)
```

The family defines VIH as `0.7*VDD` to `VDD+0.5`, so the result is 2.31 V to 3.8 V.

`family.env(corner)` gives the supplies at their low, typical or high corner, and an entry inserted into it overrides one. `Level::volts` and `Level::amperes` give a row as voltages or currents, and `None` when the row is of another dimension; `Level::limits` gives it as a `Quantity` of whatever dimension it has.

The values are `exact_units` types: `Volts`, `Amperes`, `Ohms` and `Farads`, test currents as `MilliAmperes`, temperatures as `DegC`. The data is one TOML file, [`erc_levels/data/signal_levels.toml`](https://github.com/romixlab/better_erc/blob/main/erc_levels/data/signal_levels.toml), embedded in the crate; `Database::builtin()` loads it.

## What it covers

- **Logic families:** 74LS, 74ALS, 74F, 74HC, 74HCT, 74AC, 74ACT, 74LV-A, 74LVC, 74LVC1G, 74ALVC, 74AUP, 74AVC, 74AXC and 74AXP at each supply their datasheets specify, and CD4000B at 5, 10 and 15 V.
- **JEDEC interface levels:** LVTTL and LVCMOS at 3.3, 2.5, 1.8, 1.5, 1.2 and 1.0 V, normal and wide range, with the Schmitt-trigger tables; SSTL_3, SSTL_2, SSTL_18, SSTL_15, SSTL_135, SSTL_125, DDR4 command and address, POD12; HSTL at 1.8, 1.5 and 1.2 V; HSUL_12, GTL and GTL+.
- **Buses:** I²C in every mode from Standard to Ultra Fast, SMBus 3.3 (low and high power), I3C, 1-Wire, RS-232, RS-422, RS-485, CAN (classic, FD and SIC), LIN, SD (3.3 V and UHS-I 1.8 V) and MIPI D-PHY. SPI, UART, JTAG and SWD are there as interfaces without levels of their own.
- **Differential logic and clocks:** LVDS, M-LVDS (Type 1 and 2), sub-LVDS, SLVS-400, LVPECL, PECL, ECL 10K, 10KH, 100K and 100EP, CML, HCSL and LP-HCSL.
- **Serial links:** USB 2.0 (low, full and high speed), USB 3.2 SuperSpeed, USB Type-C CC, USB PD BMC, Ethernet MII, 10BASE-T, 100BASE-TX, 1000BASE-T, 100BASE-T1 and 10BASE-T1S, HDMI TMDS, DisplayPort, and PCIe Gen1 to Gen3.

To count what is there, run the validator:

```console
$ cargo run -p erc_levels --example validate
134 families, 74 documents, 1089 levels (1065 verified), 0 problems
```

## Where the numbers come from

Every family names a source document, and every value says whether it was read there.

The document is the standard itself where the standard is free, such as NXP UM10204 for I²C and the USB specifications. Where the standard is behind a paywall or a login, it is the best free substitute, and the entry says so: the standard's harmonised twin (JEITA for JEDEC), a vendor handbook or application note, or a transceiver datasheet (for ISO 11898-2, TIA-485 and TIA-232).

A datasheet substitute gives one part's guaranteed numbers. They meet the standard but may be tighter than it; the family's `notes` say so where it matters.

A value marked `verified = true` was read from its document at the location given. A number from anywhere else (memory, a secondary source, a reasonable assumption such as a supply range the standard leaves open) stays `verified = false`, and its `note` says why.

## How the data is checked

`Database::validate()`, run by the crate's tests and by the validator above, reports:

- documents that are unknown or unused, and verified values whose document is not in the library or that have no location;
- a min, typical and max out of order, evaluated at the low, typical and high supply corners;
- VIL not below VIH, VOL not below VOH (for rows of the same supply, state and temperature), and VT- not below VT+;
- units that do not fit the parameter, rows of one parameter in different units, expressions in anything but volts, and expressions of a supply the family does not have;
- families without levels (unless `no-levels`, which needs notes), and unknown `see` references.

A further test checks that every document's file is in the technical library, where the library is on the PC (`BERC_LIBRARY_DIR`, else `~/sync`). Without it the test says so and skips.

## Adding a family

1. Get the document: the standard, else the best free substitute. Put it in the library and add its `[docs.ID]` block with the printed number, revision and date.
2. Add the family's table, reading each number from the document, and give the table and page in `loc`.
3. Check the file with `cargo run -p erc_levels --example validate`. To check a fragment before merging it into the file, pass it: `cargo run -p erc_levels --example validate -- fragment.toml`.

## The file format

One family, I²C Fast-mode, trimmed to two levels:

```toml
[family.i2c-fm]
name = "I²C Fast-mode (400 kbit/s)"
group = "I2C"                       # the family the variants belong to
kind = "open-drain"                 # single-ended | open-drain | differential | bus | no-levels
standard = "UM10204 Rev. 7.0, Fast-mode"
source = { doc = "UM10204", loc = "Table 10, p. 43" }
supply = [
  { name = "VDD", min = 1.65, max = 5.5, verified = false, note = "UM10204 sets no VDD range" },
]
level = [
  { param = "VIL", min = -0.5, max = "0.3*VDD", unit = "V", verified = true },
  { param = "VOL", max = 0.4, unit = "V", iout_ma = 3.0, cond = "VDD > 2 V", verified = true },
]
```

### Documents

A `[docs.ID]` block describes one document: title, publisher, number, revision, date, the URL it was fetched from, and its file in the technical library (`library`, relative to the library root). `kind` and `substitute_for` record whether it is the standard or a substitute, and for which standard.

### Families and supplies

- There is one table per standard and supply variant: `74lvc-3v3` and `74lvc-1v8` are separate families of group `74LVC`.
- `source = { doc, loc }` on a family is the default document and location (table and page) of its values. A single value can name another document (`doc`) or location (`loc`).
- `loc` gives pages as the PDF's own page numbers, the file's first page being p. 1, which can differ from the number printed on the page.
- `supply` lists the supplies and references in order, the main one first. A later one may refer to an earlier one: `VREF = "0.5*VDDQ"`, a termination voltage `"VCC-2"`.
- `kind = "no-levels"` is for interfaces with no electrical standard of their own (SPI, UART at logic level, SWD, JTAG). Their `notes` say which levels they run at in practice.

### Levels

| Key | Meaning |
|---|---|
| `param` | the parameter name (see below) |
| `min`, `typ`, `max` | a number in the row's unit, or a linear expression of a supply in volts: `"0.7*VDD"`, `"VDD-0.4"`, `"VREF+0.1"` |
| `unit` | V, mV, Vppd, mVppd, A, mA, uA, nA, ohm, kohm, pF or nF |
| `iout_ma` | the output test current, with JEDEC's sign: positive into the pin, so an `IOH` test is negative |
| `vsupply` | the supply a row is specified at (74HC's thresholds at 2.0, 4.5 and 6.0 V) |
| `temp_c`, `t_c` | a temperature range the row holds in, or the one temperature it is given at (ECL's 0, 25 and 85 °C columns) |
| `state` | a bus state or mode: `dominant`, `recessive`, `high-speed` |
| `cond`, `note`, `verified` | the test condition, a note, and whether the value was read from its document |

The known parameter names are, single-ended, `VIH VIL VT+ VT- VHYS VOH VOL IIH IIL II IOZ IOH IOL IOS CI`, and, differential, `VOD dVOD VOS dVOS VTH VTL VID VIC VCM RIN RTERM`. Any other name needs a `desc`, and its first letter gives its dimension.
