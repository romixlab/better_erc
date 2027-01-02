# `LAY-41` Fast track along the edge of its plane

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3, NET-37 |

**Data it needs:** graph, layout, board pads, board nets, board copper, board fills, current fills.

<!-- berc:facts-end -->

**Looks at.** The fast nets (`NET-37`), the way from one pad of each to the others, and how far the plane beside every stretch of it goes on to the left and the right of the track.

**What it catches.** A clock or another fast net that runs along the edge of its reference plane: at the edge of the board, or beside a large opening in the plane.

**Why it matters.** Near the edge the field of the track is not held by the plane any more and leaks out. Long parallel runs there are a common cause of failed emission tests.

**Example.** A 25 MHz clock runs for 40 mm at 0.6 mm from the edge of the board.

**How to check.** Add up the length of each fast net that runs closer to the edge of its plane than `distance`, from the middle of the track. TI asks for 90 mil (2.286 mm) between high-speed differential pairs and the edge of the reference plane; that is the default for all fast nets. The edge is looked for at a right angle to the track, so a track that runs straight to a connector at the edge has none beside it. Where the plane goes on again within `opening`, such as behind the hole around a via or a pin, there is no edge. Where a plane on the other side of the track is at most three times as far away as the nearest, it has to end there too. A net is reported when more than `length` of it runs there, at the edges of all planes together. The 10 mm of `length` and the 5 mm of `opening` are chosen values. The lines of a bus or a pair that run most at the edge of the same plane are one finding, with the length and the distance of each and the longest first. Zones count by their fill: a net beside a zone without a current fill is left out with a note. A track that crosses the edge or lies outside the plane belongs to `LAY-26`. A USB 2.0 pair known to run slower than 480 Mbit/s is left out, as its edges take 4 ns and more (*USB 2.0 specification*, table 7-9): by the `speed` of its nets in the project file, else by the `usb_rate` in the data of the parts at its ends, else by a name for full speed on its nets or pins (`USB_FS`, `USBFS`, `OTG_FS`).

**Fix.** Move the track inwards, or extend the plane with a row of ground vias along its edge.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, section 3.2 ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); NEC EMIStream, design rule check, Traces Near Plane Edge ([necam.com](https://www.necam.com/en_US/docs/34901B6B-0047-4562-B236-8CDB173167E4.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-41"]`, or for one run with `--set LAY-41.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-41.distance` | 2.286 mm | how far the middle of a fast track has to stay from the edge of its plane |
| `LAY-41.length` | 10 mm | how much of a net may run closer to the edge than that |
| `LAY-41.opening` | 5 mm | how far the plane has to stay away beside the track: a smaller opening is no edge |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-41` reports on it.

### `lay-41_plane_edge`

<div class="berc-sheet" markdown>
![The test schematic lay-41_plane_edge](../../assets/schematics/lay-41_plane_edge.svg#only-light){ width="2949" }
![The test schematic lay-41_plane_edge](../../assets/schematics/lay-41_plane_edge-dark.svg#only-dark){ width="2949" }
</div>

```text
  suggestion LAY-41 #t8a    /CLK_EDGE runs along the edge of the plane beside the track for 47.5 mm, closer than 2.3 mm: the closest place is on F.Cu at x 159.7 y 101.5, 1 mm from the edge of /GND on In1.Cu
                            net /CLK_EDGE
                            related: net /GND
                            fast = the clock from X1.3 (derived the outputs of the clock parts (NET-37))
                            length at the edge = 47.5 mm (pcb lay-41_plane_edge.kicad_pcb)
                            from the edge = 1 mm (pcb lay-41_plane_edge.kicad_pcb)
                            distance = 2.3 mm (derived LAY-41 default)
                            length = 10 mm (derived LAY-41 default)
                            opening = 5 mm (derived LAY-41 default)
                            fix: move the track away from the edge, or let the plane reach farther past it, with a row of ground vias along its edge
  suggestion LAY-41 #eye    /CLK_OPENING runs along the edge of the plane beside the track for 25 mm, closer than 2.3 mm: the closest place is on F.Cu at x 144.7 y 123, 1 mm from the edge of /GND on In1.Cu
                            net /CLK_OPENING
                            related: net /GND
                            fast = the clock from X3.3 (derived the outputs of the clock parts (NET-37))
                            length at the edge = 25 mm (pcb lay-41_plane_edge.kicad_pcb)
                            from the edge = 1 mm (pcb lay-41_plane_edge.kicad_pcb)
                            distance = 2.3 mm (derived LAY-41 default)
                            length = 10 mm (derived LAY-41 default)
                            opening = 5 mm (derived LAY-41 default)
                            fix: move the track away from the edge, or let the plane reach farther past it, with a row of ground vias along its edge
  suggestion LAY-41 #0gn    /REF_N and /REF_P run along the edge of the plane beside the track for up to 17 mm, closer than 2.3 mm: the closest place is on F.Cu at x 168.4 y 133.6, 1.1 mm from the edge of /GND on In1.Cu
                            net /REF_N, net /REF_P
                            related: net /GND
                            fast = the clock from X6.5 (derived the outputs of the clock parts (NET-37))
                            length at the edge = /REF_N 17 mm, /REF_P 14.4 mm (pcb lay-41_plane_edge.kicad_pcb)
                            from the edge = /REF_N 1.1 mm, /REF_P 1.5 mm (pcb lay-41_plane_edge.kicad_pcb)
                            distance = 2.3 mm (derived LAY-41 default)
                            length = 10 mm (derived LAY-41 default)
                            opening = 5 mm (derived LAY-41 default)
                            fix: move the track away from the edge, or let the plane reach farther past it, with a row of ground vias along its edge
```

### `lay-41_quad_spi`

<div class="berc-sheet" markdown>
![The test schematic lay-41_quad_spi](../../assets/schematics/lay-41_quad_spi.svg#only-light){ width="1565" }
![The test schematic lay-41_quad_spi](../../assets/schematics/lay-41_quad_spi-dark.svg#only-dark){ width="1565" }
</div>

```text
  suggestion LAY-41 #nng    /QSPI_IO0, /QSPI_IO1 and /QSPI_SCK run along the edge of the plane beside the track for up to 32.5 mm, closer than 2.3 mm: the closest place is on F.Cu at x 117.6 y 101.2, 0.7 mm from the edge of /GND on In1.Cu
                            net /QSPI_IO0, net /QSPI_IO1, net /QSPI_SCK
                            related: net /GND
                            fast = the line SCK of QSPI (QSPI) (derived the interfaces of the board (NET-28))
                            length at the edge = /QSPI_SCK 32.5 mm, /QSPI_IO0 27.7 mm, /QSPI_IO1 26.2 mm (pcb lay-41_quad_spi.kicad_pcb)
                            from the edge = /QSPI_SCK 0.7 mm, /QSPI_IO0 1.5 mm, /QSPI_IO1 1.9 mm (pcb lay-41_quad_spi.kicad_pcb)
                            distance = 2.3 mm (derived LAY-41 default)
                            length = 10 mm (derived LAY-41 default)
                            opening = 5 mm (derived LAY-41 default)
                            fix: move the track away from the edge, or let the plane reach farther past it, with a row of ground vias along its edge
```

<!-- berc:generated-end -->
