# The Boards page

A product is often more than one board. When the project file says how the boards plug together, better_erc checks them as one design: a bus that starts on one board and ends on the other has one set of pull-ups and one list of addresses. The Boards page shows the boards and how their connectors join. Ctrl+5 shows the page.

![The Boards page with the sensor node, the display board, and the pins that meet at their connectors](../assets/app/boards-light.png#only-light)
![The Boards page with the sensor node, the display board, and the pins that meet at their connectors](../assets/app/boards-dark.png#only-dark)

## Check that two connectors fit

Click the link between two boards. The table lists each pair of pins that meet, with the net of each side. Pins that clash come first, such as a supply that meets ground. Then come the pins that join two signals which do not belong together, marked in amber.

If a plug can go in more than one way, "plug flipped" shows what meets what when it is turned.

## Find the links of one board

The Boards page draws every board in scope with its links. Click a board in the panel to bring it out with its links and the boards at their ends. The page dims the others and keeps them in the picture, so a board behind an adapter stays in sight. A click on a dimmed link still shows its pins. Click the board again to dim nothing.

## Link two open projects

A carrier board and the module that plugs into it are often two KiCad projects. Link them to follow a net from one board to the other:

1. Open both projects, and bring the host board to the front. The link goes into its project file.
2. Go to the Boards page. In its panel, choose the other project and one connector of each board.
3. Choose "Link boards". The hover text of the button shows what it writes.

A connector that already has a link is off, and its hover text says why.

[Linked boards](../linked-boards.md) explains what the link does, and how to write it by hand.
