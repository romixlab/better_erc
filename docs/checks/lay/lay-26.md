# `LAY-26` Fast signal crosses a gap in its reference plane

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** The fast nets of the board: clocks, differential pairs, the lines of parallel buses and the nets with a `speed` of 25 MHz or more in the project file (`NET-37`). For each, the way from one pad to the others, and the nearest copper plane beside every stretch of it.

**What it catches.** A fast track that runs over a slot in its plane, or over the gap between two supplies on a split plane, with no way for the return current close by.

**Why it matters.** The return current of a fast signal flows in the plane right beside the track. At a gap it has to go around, and the loop that this makes radiates, picks up noise and adds inductance to the line. Every other track over the same gap shares that loop, so the signals couple into each other.

**Example.** A 25 MHz clock on the top layer runs over a split between 3.3 V and 1.8 V on the second layer. The return current finds its way back through decoupling capacitors some centimetres away.

**How to check.** Follow each fast track and look at the plane next to it. A gap counts from `gap` on. It does not count where the plane goes on within `detour` beside the track, such as around a single via, where the plane on the other side of the track has no gap there and is at most three times as far away, or where a capacitor, a net tie or a 0 Ω resistor joins the two sides within `bridge`. Two lines of a pair are one finding. Zones count by their fill: a net beside a zone without a current fill is left out with a note. A track that leaves its plane for good is not reported. The 0.2 mm of `gap`, the 1 mm of `detour` and the 5 mm of `bridge` are chosen values.

**Fix.** Route the track around the gap, or close the gap under it. Where two planes have to stay apart, put a capacitor between them right beside the track.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines* ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); Henry Ott, *Electromagnetic Compatibility Engineering*, chapter 16.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
