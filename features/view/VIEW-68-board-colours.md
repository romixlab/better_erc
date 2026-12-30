---
id: VIEW-68
title: Colours of boards
status: done
summary: "Each board of a design with linked boards has a colour of its own, a small mark beside its name on every page and on its tab."
code:
  - better_erc_app/src/session/board_colours.rs
  - better_erc_app/src/draw/board.rs
  - better_erc_app/src/views/sheets/panel.rs
  - better_erc_app/src/views/boards/diagram.rs
related: [VIEW-47, VIEW-10, VIEW-13, APP-14]
---

- A board is known by the file it is read from. It has the same colour in every project that links it and in a tab of its own; two instances of one board have the same colour.
- The boards take the colours in the order they are first seen, project by project in the order of the tabs. A project in its first load holds back those after it, so the speed of the loads changes nothing. The order starts anew with the app.
- There are eight colours for each of the two themes: the five of the theme for labels and three more. None is an alert colour. More boards than that repeat them.
- The name of the board is always beside its colour. The mark has the name as its tooltip.
- In a list the `board/` before the name of an item has the colour, also in each part of `A = b/B`. Diagrams have it on the frame of a board, the Boards page on its node.
- The Sheets panel has a row for each board over its sheets. A click folds the sheets away.
- One open design without linked boards has no marks.
- Missing: marks in the results of "Find a net or a pin" on the Signal trace page and in the headings of the Compare page.
