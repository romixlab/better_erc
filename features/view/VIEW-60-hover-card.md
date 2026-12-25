---
id: VIEW-60
title: Facts about what is under the pointer
status: wip
summary: The tooltip of a sheet's item has a card with the facts that matter about it.
code:
  - better_erc_app/src/views/sheets/facts.rs
  - better_erc_app/src/views/sheets/card.rs
  - better_erc_app/src/panels/inspector/query.rs
related:
  - VIEW-13
---
Missing: facts about a part, a net and a sheet, and all but the net of a pin.

- The card of a pin says which net it is on.
- The facts come from the query of the inspector, so the two never tell different things.
- The card shows once its facts are known; the tooltip does not wait for them.
