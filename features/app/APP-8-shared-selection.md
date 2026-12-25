---
id: APP-8
title: Shared selection and hover
status: wip
summary: "One selection and one hover for all views: a name lights the same item everywhere, and a click selects it."
code:
  - better_erc_app/src/session/focus.rs
  - better_erc_app/src/draw/name.rs
  - better_erc_app/src/panels/inspector/mod.rs
  - better_erc/src/workspace/query/facts/mod.rs
---

A net stands for its members on every board it runs over. The answers of the views' queries are kept until the boards
or the power state change (`better_erc_app/src/session/answers.rs`).

The right panel shows what is selected, and where each value comes from:

- a part: class, value, order codes, footprint, sheet, supply, rails, pins, findings and fields; its ratings beside
  what the board puts on it, the role of a passive, its units, its datasheet and the calculations it is in
- a pin: its part, function, net, voltage and supply; its levels, limits, drive, pull, reset state, 5 V tolerance, and
  what an STM32 pin can be
- a net: its voltage with everything that states it and in each state, supply with the reason, the boards it runs over,
  pins, findings; drivers, pulls, series parts, test points, connectors, interface, and levels against receivers
- a wire or a label: its net first, then the segment or the other places of the name
- a bus: its nets, with aliases resolved
- a text: all of it to copy, with links to the parts, pins and nets it names
- a sheet, a sheet pin, a title block: page, file, title, the nets on both sides of a pin
- a no-connect: its pin
- a board: what it was read from, and how much is on it
- several items: a list to pick one from, parts by value, and the net that pins share

A value that is not known says why, and what would make it known. A list over 24 lines starts folded.
A datasheet and a web address open only on a click, a web address only with http or https.

What a finding leads to is under it and not counted. Findings that only name the item are apart, under "Also named in".

Missing: what a pin of an MCU other than an STM32 can do.
