# `LAY-26` Fast signal crosses a gap in its reference plane

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, NET-37 |

**Missing:** a track that leaves its plane for good, such as at the edge of the plane.

**Data it needs:** graph, part classes, values, layout, board pads, board nets, board copper, board fills, current fills.

<!-- berc:facts-end -->

**Looks at.** The fast nets of the board: clocks, differential pairs, the lines of parallel buses and the nets with a `speed` of 25 MHz or more in the project file (`NET-37`). For each, the way from one pad to the others, and the nearest copper plane beside every stretch of it.

**What it catches.** A fast track that runs over a slot in its plane, or over the gap between two supplies on a split plane, with no way for the return current close by.

**Why it matters.** The return current of a fast signal flows in the plane right beside the track. At a gap it has to go around, and the loop that this makes radiates, picks up noise and adds inductance to the line. Every other track over the same gap shares that loop, so the signals couple into each other.

**Example.** A 25 MHz clock on the top layer runs over a split between 3.3 V and 1.8 V on the second layer. The return current finds its way back through decoupling capacitors some centimetres away.

**How to check.** Follow each fast track and look at the plane next to it. A gap counts from `gap` on. It does not count where the plane goes on within `detour` beside the track, such as around a single via, where the plane on the other side of the track has no gap there and is at most three times as far away, or where a capacitor, a net tie or a 0 Ω resistor joins the two sides within `bridge`. Two lines of a pair are one finding. Zones count by their fill: a net beside a zone without a current fill is left out with a note. A track that leaves its plane for good is not reported. A USB 2.0 pair known to run slower than 480 Mbit/s is left out, as its edges take 4 ns and more (*USB 2.0 specification*, table 7-9): by the `speed` of its nets in the project file, else by the `usb_rate` in the data of the parts at its ends, else by a name for full speed on its nets or pins (`USB_FS`, `USBFS`, `OTG_FS`). The 0.2 mm of `gap`, the 1 mm of `detour` and the 5 mm of `bridge` are chosen values.

**Fix.** Route the track around the gap, or close the gap under it. Where two planes have to stay apart, put a capacitor between them right beside the track.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines* ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); Henry Ott, *Electromagnetic Compatibility Engineering*, chapter 16.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-26"]`, or for one run with `--set LAY-26.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-26.gap` | 0.2 mm | the shortest gap along the track that counts |
| `LAY-26.detour` | 1 mm | how far beside the track the plane may go on around the gap |
| `LAY-26.bridge` | 5 mm | how far from the crossing a capacitor or a link between the two planes may be |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-26` reports on it.

### `lay-26_split_planes`

<div class="berc-sheet" markdown>
![The test schematic lay-26_split_planes](../../assets/schematics/lay-26_split_planes.svg#only-light){ width="1932" }
![The test schematic lay-26_split_planes](../../assets/schematics/lay-26_split_planes-dark.svg#only-dark){ width="1932" }
</div>

```text
  warning    LAY-26 #4w3    /CLK_SLOT on F.Cu crosses a gap of 2.1 mm in /GND on In1.Cu at x 138.9 y 114, with nothing near that joins the two sides
                            net /CLK_SLOT
                            related: net /GND
                            fast = the clock from X1.3 (derived the outputs of the clock parts (NET-37))
                            gap = 2.1 mm (pcb lay-26_split_planes.kicad_pcb)
                            detour = 1 mm (derived LAY-26 default)
                            bridge = 5 mm (derived LAY-26 default)
                            fix: route the track around the gap or close the gap under it; where the two planes have to stay apart, put a capacitor between them right beside the track
  warning    LAY-26 #t6j    /CLK_SPLIT on F.Cu crosses the gap between /+1V8 and /+3V3 on In1.Cu at x 140 y 133, with nothing near that joins the two sides
                            net /CLK_SPLIT
                            related: net /+1V8, net /+3V3
                            fast = the clock from X3.3 (derived the outputs of the clock parts (NET-37))
                            gap = 0.6 mm (pcb lay-26_split_planes.kicad_pcb)
                            detour = 1 mm (derived LAY-26 default)
                            bridge = 5 mm (derived LAY-26 default)
                            fix: route the track around the gap or close the gap under it; where the two planes have to stay apart, put a capacitor between them right beside the track
  warning    LAY-26 #p6s    /REF_N and /REF_P on F.Cu cross a gap of 2.1 mm in /GND on In1.Cu at x 138.9 y 109, with nothing near that joins the two sides
                            net /REF_N, net /REF_P
                            related: net /GND
                            fast = the clock from X5.5 (derived the outputs of the clock parts (NET-37))
                            gap = 2.1 mm (pcb lay-26_split_planes.kicad_pcb)
                            detour = 1 mm (derived LAY-26 default)
                            bridge = 5 mm (derived LAY-26 default)
                            fix: route the track around the gap or close the gap under it; where the two planes have to stay apart, put a capacitor between them right beside the track
```

<!-- berc:generated-end -->
