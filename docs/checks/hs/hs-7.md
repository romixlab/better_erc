# `HS-7` USB D+ and D- swapped

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** USB data nets with pin names at the PHY and the connector.

**What it catches.** A USB 2.0 data path where the part's D+ (DP, USBDP) pin reaches the connector's D- pin, or the other way round, through any series resistors, ESD parts and chokes.

**Why it matters.** USB 2.0 has no polarity inversion (SLLA414 §2.1). With D+ and D- crossed, a full-speed device's pull-up appears on D-, so the host sees a low-speed device and the first full-speed packet fails; a high-speed device never gets past the chirp. A USB-C receptacle adds a trap: A6/A7 and B6/B7 must be joined D+ to D+ and D- to D-.

**Example.** A USB analog switch is turned round on the schematic to ease the layout, and only the side at the connector is drawn that way. The connector's D+ reaches the MCU's `USB_DM`, and the port is dead in both positions of the switch.

**How to check.** better_erc (`erc_checks/src/hs/hs_7.rs`) takes the D+ and D- contacts of each USB connector: on Type-C A6 and B6 are D+, A7 and B7 are D-. It follows each through resistors, ferrites, chokes, ties and analog switches, at most `max_hops` parts, to the IC pins named for D+ (`DP`, `USBDP`) or D- (`DM`, `USBDM`).

- A pair that is crossed on both sides of a switch arrives straight and is right.
- A switch that can lead the contact to either line of the same IC is there to exchange them, and is right.
- A contact that reaches its own pin over fewer parts than the other one is right: a resistor between D+ and D- joins the lines.
- Two lines that are tied to each other are not crossed: that is [`SHORT-12`](../short/short-12.md).
- A part whose [part data](../../part-database.md) says that a setting exchanges the two pins, such as the USB2514B hub, is a warning of [`HS-2`](hs-2.md).
- MCU pins whose names do not say D+ or D- (`PA12`) are [`HS-10`](hs-10.md).

**Fix.** Cross the traces back (usually a symbol pin-swap on the connector or the ESD array), or set the part's swap register and document it.

**References.** SLLA414 §2.1; USB251xB §5.1.29; Wikipedia, USB hardware "Pin assignments".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."HS-7"]`, or for one run with `--set HS-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `HS-7.max_hops` | 4 parts | how many parts in series (resistors, chokes, switches, capacitors) a line may pass between its two ends |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-7` reports on it.

### `hs-7_swapped_behind_parts`

<div class="berc-sheet" markdown>
![The test schematic hs-7_swapped_behind_parts](../../assets/schematics/hs-7_swapped_behind_parts.svg#only-light){ width="2845" }
![The test schematic hs-7_swapped_behind_parts](../../assets/schematics/hs-7_swapped_behind_parts-dark.svg#only-dark){ width="2845" }
</div>

```text
  error      HS-7 #0xt      USB data crossed between connector J1 and U1: J1.2 (D-) and J1.3 (D+) reach U1.3 (PA11/USB_DM) and U1.4 (PA12/USB_DP)
                            net /J1_DM, net /J1_DP, part J1, part U1, pin J1.2, pin J1.3, pin U1.3, pin U1.4
                            fix: cross the lines back (a pin swap on the connector or the ESD array), or set the part's swap register and document it
  error      HS-7 #4ak      USB data crossed between connector J2 and U3: J2.2 (D-) and J2.3 (D+) reach U3.3 (PA11/USB_DM) and U3.4 (PA12/USB_DP)
                            net /J2_DM, net /J2_DP, part J2, part U3, pin J2.2, pin J2.3, pin U3.3, pin U3.4
                            fix: cross the lines back (a pin swap on the connector or the ESD array), or set the part's swap register and document it
```

### `hs-7_usb_dp_dm_swapped`

<div class="berc-sheet" markdown>
![The test schematic hs-7_usb_dp_dm_swapped](../../assets/schematics/hs-7_usb_dp_dm_swapped.svg#only-light){ width="2868" }
![The test schematic hs-7_usb_dp_dm_swapped](../../assets/schematics/hs-7_usb_dp_dm_swapped-dark.svg#only-dark){ width="2868" }
</div>

```text
  error      HS-7 #1zc      USB data crossed between connector J1 and U1: J1.A6 (D+), J1.A7 (D-), J1.B6 (D+) and J1.B7 (D-) reach U1.3 (PA11/USB_DM) and U1.4 (PA12/USB_DP)
                            net /J1_DM, net /J1_DP, part J1, part U1, pin J1.A6, pin J1.A7, pin J1.B6, pin J1.B7, pin U1.3, pin U1.4
                            fix: cross the lines back (a pin swap on the connector or the ESD array), or set the part's swap register and document it
```

HS-7 also fires on the test schematics of other checks: `hs-10_pair_polarity`.

<!-- berc:generated-end -->
