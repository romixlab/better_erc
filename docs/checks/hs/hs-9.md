# `HS-9` Common-mode choke on USB 3 or PCIe lanes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** High-speed lane nets, four-terminal chokes in series.

**What it catches.** A common-mode choke fitted in series with a USB 3, PCIe or other multi-gigabit lane.

**Why it matters.** At 5 Gbit/s and above a choke's pads, windings and the via transitions to reach it add more loss and reflection than the common-mode noise it removes; TI recommends 0402 0 Ω no-stuff options because larger parts typically introduce more loss than the filter itself (SLLA414 §4.14). Chokes are an EMC fix to be proven on the test bench, not a default part.

**Example.** A USB 3.0 Type-A host port with an 0805 wire-wound choke on SSTX and SSRX copied from a USB 2.0 design: SuperSpeed devices fall back to USB 2.0 on long cables.

**How to check.** A four-terminal choke (library class or reference prefix with two windings) in series with both lines of a lane whose pins are PCIe, USB 3, SATA, DP or HDMI.

**Fix.** Default to a 0402 0 Ω footprint pair that can take a choke if EMC testing calls for it; keep AC caps on the protected side of it, everything close to the connector (SLLA414 §4.14).

**References.** SLLA414 §4.13-4.14; SPRAAR7 §3.14.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-9` reports on it.

### `hs-9_choke_on_lanes`

<div class="berc-sheet" markdown>
![The test schematic hs-9_choke_on_lanes](../../assets/schematics/hs-9_choke_on_lanes.svg#only-light){ width="1751" }
![The test schematic hs-9_choke_on_lanes](../../assets/schematics/hs-9_choke_on_lanes-dark.svg#only-dark){ width="1751" }
</div>

```text
  suggestion HS-9 #a89      common-mode choke L1 sits in a multi-gigabit lane (/SSTX_HUB_N, /SSTX_HUB_P, /SSTX_N, /SSTX_P): at these rates its pads and windings cost more loss and reflection than the noise it removes
                            net /SSTX_HUB_N, net /SSTX_HUB_P, net /SSTX_N, net /SSTX_P, part L1
                            fix: default to a 0402 0 Ω footprint pair that can take a choke if EMC testing calls for one; AC caps on the protected side, all close to the connector
```

<!-- berc:generated-end -->
