# Keys, 3D mouse, and settings

## Keys

| Key | What it does |
|---|---|
| Ctrl+1 to Ctrl+9 | Shows a page: Findings, Parts, Nets, Power, Boards, Buses, Trace, MCU pins, and Calculations |
| Ctrl+K | Searches every command of the app by its name |
| Ctrl+B | Shows or hides the panel of the page |
| Alt+Left, Alt+Right | Goes back and forward over pages, sheets, and selections, as the side buttons of the mouse do |
| Ctrl+O, Ctrl+Shift+O | Opens a design, or the design in a folder |
| F5 | Reads every open project again |
| Ctrl+Z, Ctrl+Shift+Z | Takes back a change on a sheet, and does it again |
| Escape | Clears the selection on a sheet |
| Arrow keys, Enter, Escape | On the Blocks page: move between blocks, open one, close it |
| F | On the Blocks page: shows the whole diagram |

The menus show the key of each command beside it. On macOS, use Command in place of Ctrl.

## Move the drawings with a 3D mouse

A 3Dconnexion device moves and zooms the sheets, the circuit of a chip, and the diagrams of the Blocks, Power, Boards, Buses, and Trace pages. On Linux the app reads it through [spacenavd](https://spacenav.sourceforge.net/), the free driver. Install the package of your distribution and enable its service.

The puck moves the drawing under the pointer, or the last one that the pointer was on. It stays with that drawing until you let go. Pull the puck towards you to zoom in at the pointer, and push it away to zoom out. A twist does nothing.

| Button | A tap | Held |
|---|---|---|
| Left | goes back | a pie menu with the most used pages |
| Right | goes forward | a pie menu with "Fit", the tools of the page, and the panels |
| Both | nothing | a pie menu with the other pages |

Move the pointer out across the circle of the menu to do the action there. An action that cannot be used now is muted, and the menu gives the reason.

The page "3D mouse" of the settings says whether the device is there, or why not. "Calibrate…" on that page finds which way the puck reads and which button is which. The file `spacemouse.toml` holds the mapping, and every app that reads the device through the same library uses it.

## Settings

The settings have these pages about better_erc, beside those about the look of the window:

| Page | Setting | What it does |
|---|---|---|
| Projects | Open linked boards as projects | Opens a tab for each board that a design links, once |
| Sheet colours | Sheet colours | Takes the colours of KiCad's theme, or those of the app |
| Power on the sheets | Glow of nets with power | Lights the nets that are on in the state shown |
| Power on the sheets | Moving charge | Moves dots from the source of a net to its loads |
| Sheet editing | Tools that change sheets | Allows the Move tool to write to `.kicad_sch` files; off at first |
| 3D mouse | Calibrate… | Finds which way the device reads and which button is which |
