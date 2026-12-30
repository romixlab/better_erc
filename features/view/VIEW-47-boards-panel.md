---
id: VIEW-47
title: Boards panel
status: done
summary: "Panel of the Boards page: the boards with the number of their links; a click brings one out with its links."
code:
  - better_erc_app/src/views/boards/panel.rs
  - better_erc_app/src/views/boards/link.rs
related: [VIEW-44, VIEW-10, APP-10]
---

A row is a board in scope or one at the far end of a link, with the number of its links; the hover names the connectors
of each. With several projects in scope each has a heading. The needles of one board on another count as one link.

The number is a dash while a connector names one of a linked board and the two could not be linked; the hover says which.

A click brings the board out with its links and the boards at their ends, and dims the rest: every board and link stays
in the picture and in the count, also a board behind an adapter. A click on a dimmed link opens it. A second click dims
nothing. A board without links takes a click too. A board that the design lost keeps its row until it is let go.

Below the rows is the form that links the project in front to another open project (APP-10).
