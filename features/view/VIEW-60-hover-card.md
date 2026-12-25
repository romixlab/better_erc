---
id: VIEW-60
title: Facts about what is under the pointer
status: done
summary: The tooltip of a sheet's item has a card with the facts that matter about it.
code:
  - better_erc_app/src/views/sheets/facts.rs
  - better_erc_app/src/views/sheets/card.rs
  - better_erc_app/src/panels/inspector/query/mod.rs
related:
  - VIEW-13
---
- The card has at most four lines: the inspector has the rest.
- A pin: net, function, voltage and the highest voltage it takes.
- A net: voltage, interface, drivers, pulls, pins.
- A part: value, class, role, and a rating beside what the board puts on it.
- A sheet: title, page, file, parts. A bus its nets, a no-connect its pin, a text what it names.
- The facts come from the query of the inspector, so the two never tell different things.
- The card shows once its facts are known; the tooltip does not wait for them.
