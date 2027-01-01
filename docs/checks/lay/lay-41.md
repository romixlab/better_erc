# `LAY-41` Fast track along the edge of its plane

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The fast nets (`NET-37`), the way from one pad of each to the others, and how far the plane beside every stretch of it goes on to the left and the right of the track.

**What it catches.** A clock or another fast net that runs along the edge of its reference plane: at the edge of the board, or beside a large opening in the plane.

**Why it matters.** Near the edge the field of the track is not held by the plane any more and leaks out. Long parallel runs there are a common cause of failed emission tests.

**Example.** A 25 MHz clock runs for 40 mm at 0.6 mm from the edge of the board.

**How to check.** Add up the length of each fast net that runs closer to the edge of its plane than `distance`, from the middle of the track. TI asks for 90 mil (2.286 mm) between high-speed differential pairs and the edge of the reference plane; that is the default for all fast nets. The edge is looked for at a right angle to the track, so a track that runs straight to a connector at the edge has none beside it. Where the plane goes on again within `opening`, such as behind the hole around a via or a pin, there is no edge. Where a plane on the other side of the track is at most three times as far away as the nearest, it has to end there too. A net is reported when more than `length` of it runs there, at the edges of all planes together. The 10 mm of `length` and the 5 mm of `opening` are chosen values. The lines of a bus or a pair that run most at the edge of the same plane are one finding, with the length and the distance of each and the longest first. Zones count by their fill: a net beside a zone without a current fill is left out with a note. A track that crosses the edge or lies outside the plane belongs to `LAY-26`. A USB 2.0 pair known to run slower than 480 Mbit/s is left out, as its edges take 4 ns and more (*USB 2.0 specification*, table 7-9): by the `speed` of its nets in the project file, else by the `usb_rate` in the data of the parts at its ends, else by a name for full speed on its nets or pins (`USB_FS`, `USBFS`, `OTG_FS`).

**Fix.** Move the track inwards, or extend the plane with a row of ground vias along its edge.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, section 3.2 ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); NEC EMIStream, design rule check, Traces Near Plane Edge ([necam.com](https://www.necam.com/en_US/docs/34901B6B-0047-4562-B236-8CDB173167E4.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
