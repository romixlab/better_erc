# `DRV-16` Gate driver bootstrap diode or capacitor missing

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-5 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Gate drivers with a high side, the parts between the bootstrap pin (HB, VB, BST, BOOT, or VBOOT) and the switch pin (HS, VS, SW, PHASE, OUT, or BRIDGE), and whether the bootstrap diode is internal (part data).

**What it catches.** A half-bridge or high-side gate driver whose bootstrap capacitor (between its bootstrap pin and the switch node) is missing, or whose bootstrap diode (from the driver supply to the bootstrap pin) is missing on a part without an internal one.

**Why it matters.** The high-side gate is driven from the bootstrap capacitor, which floats on the switch node and is recharged through the diode each time the low side is on. Without the capacitor the high side never turns on; without the diode it turns on once and then decays.

**Example.** An IR2104 half-bridge driver with C between VB and VS but no external diode from VCC to VB: the high side switches for a few cycles from the initial charge and then stays off.

**How to check.** Gate drivers come from the part data, or else from the symbol's description and pin names. The check reports a high side that has no capacitor between its bootstrap pin and its switch pin. Where the part data says that the diode belongs on the board, it also reports a missing or reversed diode into the bootstrap pin. Without part data it judges only the capacitor. It reports nothing for a high side that drives no transistor, or when a connector, a converter, or a transistor on the bootstrap net could supply it another way. The check also judges a diode that is present, where the part data has its figures. While the high side is on, the diode blocks the supply voltage of the bridge, so a smaller reverse voltage rating is an error. A reverse recovery time above `max_recovery` (100 ns, a chosen value) is a warning, because a slow diode discharges the capacitor into the driver's supply at each edge.

**Fix.** Add both; size the capacitor for the high-side gate charge and the longest on time (SLUA887).

**References.** SLUA887 §2 "Basic Operation of Bootstrap Circuit", §3.1 "Bootstrap Capacitor", §3.3 "External Bootstrap Diode"; SLUA618 §5.2.2 "Bootstrap Gate-Drive Technique"; Toshiba gate drive §3.2 "Bootstrap circuit"; pin names from the LTC7065, L6498 (DocID030318), L6387E (DocID13990) and NCP5106 datasheets.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-16"]`, or for one run with `--set DRV-16.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-16.max_recovery` | 100 ns | the longest reverse recovery time of a bootstrap diode on the board |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-16` reports on it.

### `drv-16_bootstrap`

<div class="berc-sheet" markdown>
![The test schematic drv-16_bootstrap](../../assets/schematics/drv-16_bootstrap.svg#only-light){ width="1871" }
![The test schematic drv-16_bootstrap](../../assets/schematics/drv-16_bootstrap-dark.svg#only-dark){ width="1871" }
</div>

```text
  error      DRV-16 #mbt    bootstrap pin U1.8 (HB) has no capacitor to U1.6 (HS): the high side has no supply to turn its transistor on with
                            pin U1.8
                            related: pin U1.6
                            U1 type = gate driver (partdb builtin:ti/lm5109b.toml LM5109B)
                            fix: a capacitor from the bootstrap pin to the switch pin, close to the driver
                            input in1:10e20c490890f945
  error      DRV-16 #0j7    bootstrap pin U10.8 (VBOOT) has no capacitor to U10.6 (BRIDGE): the high side has no supply to turn its transistor on with
                            pin U10.8
                            related: pin U10.6
                            U10 type = gate driver (derived gate driver from the symbol's description)
                            fix: a capacitor from the bootstrap pin to the switch pin, close to the driver
  error      DRV-16 #t6q    bootstrap pin U12.8 (VBOOT) has no capacitor to U12.6 (OUT): the high side has no supply to turn its transistor on with
                            pin U12.8
                            related: pin U12.6
                            U12 type = gate driver (derived gate driver from the symbol's description)
                            fix: a capacitor from the bootstrap pin to the switch pin, close to the driver
  error      DRV-16 #vjj    bootstrap pin U2.8 (HB) has no diode from the driver's supply: the high side has no supply to turn its transistor on with
                            pin U2.8
                            related: pin U2.6
                            U2 type = gate driver (partdb builtin:ti/lm5109b.toml LM5109B)
                            fix: a fast diode from the driver's supply to the bootstrap pin, its cathode at the pin
                            input in1:10e20c490890f945
  error      DRV-16 #s1g    bootstrap pin U3.8 (HB) has only the reversed diode D2 to charge it: the high side has no supply to turn its transistor on with
                            pin U3.8
                            related: part D2, pin U3.6
                            U3 type = gate driver (partdb builtin:ti/lm5109b.toml LM5109B)
                            fix: a fast diode from the driver's supply to the bootstrap pin, its cathode at the pin
                            input in1:10e20c490890f945
  error      DRV-16 #vnt    bootstrap pin U4.8 (HB) has no capacitor to U4.6 (HS) and no diode from the driver's supply: the high side has no supply to turn its transistor on with
                            pin U4.8
                            related: pin U4.6
                            U4 type = gate driver (partdb builtin:ti/lm5109b.toml LM5109B)
                            fix: a capacitor from the bootstrap pin to the switch pin, and a fast diode from the driver's supply to the bootstrap pin
                            input in1:10e20c490890f945
  error      DRV-16 #635    bootstrap pin U7.8 (VB) has no capacitor to U7.6 (VS): the high side has no supply to turn its transistor on with
                            pin U7.8
                            related: pin U7.6
                            U7 type = gate driver (derived gate driver from the symbol's description)
                            fix: a capacitor from the bootstrap pin to the switch pin, close to the driver
  error      DRV-16 #zht    bootstrap pin U9.8 (BST) has no capacitor to U9.6 (SW): the high side has no supply to turn its transistor on with
                            pin U9.8
                            related: pin U9.6
                            U9 type = gate driver (derived gate driver from the symbol's description)
                            fix: a capacitor from the bootstrap pin to the switch pin, close to the driver
```

### `drv-16_bootstrap_diodes`

```text
  error      DRV-16 #des    the bootstrap diode D1 at U1.8 (HB) blocks the 48 V of +48V while the high side is on, above its rating of 30 V
                            pin U1.8
                            related: net +48V, part D1, pin U1.6
                            U1 type = gate driver (partdb builtin:ti/lm5109b.toml LM5109B)
                            D1 reverse voltage = 30 V (BAT54HT1D maximum ratings p. 1) (datasheet BAT54HT1D maximum ratings p. 1)
                            fix: a fast diode rated well above the supply of the bridge
                            input in1:8146fbcc42ebb775
  warning    DRV-16 #37m    the bootstrap diode D2 at U2.8 (HB) takes 1800 ns to recover: at each edge it discharges the bootstrap capacitor into the driver's supply (estimate)
                            pin U2.8
                            related: part D2, pin U2.6
                            U2 type = gate driver (partdb builtin:ti/lm5109b.toml LM5109B)
                            D2 reverse recovery time = 1800 ns (88711 electrical characteristics p. 2, 0.5 A to 1 A reverse) (datasheet 88711 electrical characteristics p. 2, 0.5 A to 1 A reverse)
                            longest recovery time = 100 ns (assumed DRV-16.max_recovery)
                            fix: a fast or Schottky diode
                            input in1:c517d74d6e2e85e0
```

<!-- berc:generated-end -->
