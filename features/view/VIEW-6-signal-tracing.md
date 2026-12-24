---
id: VIEW-6
title: Signal tracing
status: wip
summary: "Signal trace: a net or pin, found by name or selected, followed through series parts, switches, translators and connectors to its ends, across linked boards."
code:
  - better_erc_app/src/views/trace/mod.rs
  - better_erc_app/src/views/trace/find.rs
  - better_erc_app/src/views/trace/query.rs
  - better_erc_app/src/views/trace/follow.rs
  - better_erc_app/src/views/trace/diagram.rs
  - better_erc_app/src/views/trace/panel.rs
  - better_erc_app/src/views/trace/listed.rs
related: [NET-10]
---

Every net shows what hangs at it (pulls, dividers, capacitors, clamps), every end its pin, direction and supply. A trace
stops after a set number of parts on one way or 40 nets, says where, and goes on from there with a click.

A trace starts from the search field, in the toolbar and in the middle of an empty page: it finds nets by name and pins
by part, number or name (`U3`, `U3.14`, `SDA`) in every open design, names the board when several are open, lists
signals before supplies, and shows what no trace starts from as disabled with the reason. It also starts from a net or
pin selected in another view, and from a double click on a net or an end in the diagram. Back shows the start before.

The page's panel lists every net of all open designs under its board, in natural order, with its voltage or class and
the other boards it runs over. A field filters by name, a box by the groups of the Nets page; the choice belongs to the
Trace page. Up and Down move while the field has the keyboard, Enter or a click starts the trace. The traced net is
marked and scrolled into view when the trace starts elsewhere, not after a click in the list. A net joined over linked
boards is one row, on the board its name is from.

Missing: a side part cannot be selected on its own; the position of a switch or mux is not known.
