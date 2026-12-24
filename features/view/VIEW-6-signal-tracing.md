---
id: VIEW-6
title: Signal tracing
status: wip
summary: "Signal trace: a net or pin, found by name or selected, followed through series parts, switches, translators and connectors to its ends, across linked boards; from a rail, back to its sources and on to its loads."
code:
  - better_erc_app/src/views/trace/mod.rs
  - better_erc_app/src/views/trace/find.rs
  - better_erc_app/src/views/trace/query.rs
  - better_erc_app/src/views/trace/follow.rs
  - better_erc_app/src/views/trace/diagram.rs
  - better_erc_app/src/views/trace/names.rs
  - better_erc_app/src/views/trace/rail.rs
  - better_erc_app/src/views/trace/rail_diagram.rs
  - better_erc_app/src/views/trace/panel.rs
  - better_erc_app/src/views/trace/listed.rs
related: [NET-10, VIEW-7]
---

Every net shows what hangs at it (pulls, dividers, capacitors, clamps), every end its pin, direction and supply. A trace
stops after a set number of parts on one way or 40 nets, says where, and goes on from there with a click.

A trace starts from the search field, in the toolbar and in the middle of an empty page: it finds nets by name and pins
by part, number or name (`U3`, `U3.14`, `SDA`) in every open design, names the board when several are open, and
shows what no trace starts from (grounds, unconnected pins) at the end, disabled with the reason. It also starts from a net or
pin selected in another view, and from a double click on a net or an end in the diagram. Back shows the start before.

The page's panel lists every net of all open designs under its board, in natural order, with its voltage or class and
the other boards it runs over. A field filters by name, a box by the groups of the Nets page; the choice belongs to the
Trace page. Up and Down move while the field has the keyboard, Enter or a click starts the trace. The traced net is
marked and scrolled into view when the trace starts elsewhere, not after a click in the list. A net joined over linked
boards is one row, on the board its name is from.

A trace from a rail is a part of the Power page's map (VIEW-7), drawn as it is there and in the chosen power state: back
through beads, fuses, shunts, switches and converters to the sources, forward to the rails made from it. Other feeders
of a rail made from it are shown and not followed. Loads hang at each rail in boxes by kind (ICs, connectors, pull-ups,
others) that come folded; the capacitors to ground are one box with their total capacitance and are no loads. Test points,
the inductors of converters and unfitted parts are left out. The limits are those of a signal trace, with 40 rails in place of 40 nets. A trace that
goes back through a part does not go forward from there: the other rails of a source are not on the way.

Only a net the analyses call a rail starts such a trace; another net in the picture, such as one between a fuse and a
switch, starts its signal trace on a double click. In a signal trace, a double click on a line that names a rail starts
the rail's trace.

Missing: a side part cannot be selected on its own; the position of a switch or mux is not known.
