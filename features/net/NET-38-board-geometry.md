---
id: NET-38
title: Board geometry
status: done
summary: "The copper of a net as a graph on the board: paths with their length and delay, branches, planes beside a track, neighbours, loops."
code:
  - erc_analysis/src/board/mod.rs
  - erc_analysis/src/board/beside.rs
  - erc_analysis/src/board/body.rs
  - erc_analysis/src/board/copper.rs
  - erc_analysis/src/board/edge.rs
  - erc_analysis/src/board/fab.rs
  - erc_analysis/src/board/graph.rs
  - erc_analysis/src/board/line.rs
  - erc_analysis/src/board/near.rs
  - erc_analysis/src/board/neck.rs
  - erc_analysis/src/board/path.rs
  - erc_analysis/src/board/perforation.rs
  - erc_analysis/src/board/planes.rs
  - erc_analysis/src/board/reach.rs
  - erc_analysis/src/board/region.rs
  - erc_analysis/src/board/relief.rs
  - erc_analysis/src/board/returns.rs
  - erc_analysis/src/board/rim.rs
  - erc_analysis/src/board/solder.rs
  - erc_analysis/src/board/spread.rs
  - erc_analysis/src/board/stacked.rs
  - erc_analysis/src/board/strips.rs
  - erc_analysis/src/board/surface.rs
related:
  - NET-17
---

`BoardCopper` is one for each board, `Ctx::copper` keeps it. A net's graph is built when it is first asked for. On a board with 17 000 tracks and 8 layers the graphs of all nets take 0.13 s in a release build, and every path, plane, branch and neighbour of all nets with up to 30 pads about 1 s.

What counts by an outline says so: `Path::by_outline`, `Loop::by_outline`. The planes of a track are refused (`NotFilled`) where a zone beside it has no current fill.

The delay is within about 10 %: solder mask and glass weave are not in it. The length through a via counts to its middle, as layout tools do, and its height only in the delay.
