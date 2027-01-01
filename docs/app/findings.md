# The Findings page

The Findings page lists what the checks report, the worst first. Use it to go through a design: read a finding, look at the place on its sheet, and then correct it, state a fact, or waive it. Ctrl+1 shows the page.

![The Findings page with the finding about the 3.3 V supply open](../assets/app/findings-light.png#only-light)
![The Findings page with the finding about the 3.3 V supply open](../assets/app/findings-dark.png#only-dark)

## Go through one finding

Open the folder `examples/sensor_node` in the app, and follow the finding about its 3.3 V supply:

1. Click the line `RAIL-2` in the list. The line opens and shows the facts that the finding rests on, each with its source, and the fix.
2. Click one of the parts it names, such as R4. The inspector shows its value, its order code, and its nets.
3. Choose the [Sheets](sheets.md) page. It goes to the sheet with R4, and a mark shows where the finding is.
4. Correct the value in KiCad and save. The app reads the sheet again, and the finding leaves the list.

A finding that is right and harmless on this board can be [waived here](../waivers.md#waive-a-finding-in-the-app): "Waive…" in the open finding asks for the reason.

![The form that waives a finding, with a reason filled in](../assets/app/findings-waive-light.png#only-light)
![The form that waives a finding, with a reason filled in](../assets/app/findings-waive-dark.png#only-dark)

## Findings that belong together

One mistake often causes several findings. The Findings page shows such a consequence under its cause, on a line that starts with "leads to". The cause takes the highest severity among them, and the open finding states its own severity as well. A consequence is not counted a second time. [When one mistake causes several findings](../first/report.md#when-one-mistake-causes-several-findings) explains the rule.

Similar findings are one entry that names every part and net concerned. A click on one of them selects that finding.

## Filter the list

The panel counts the findings by severity, by check, and by sheet, and a click on a group shows only that group. A finding about several sheets counts on each of them. The panel does not count waived findings, but a line under the groups says how many there are, and "Waived" in the toolbar shows them.

## Findings of linked boards

What a linked board has [by itself](../linked-boards.md#findings-a-linked-board-has-by-itself) is not in the list and not in its counts. When there is any, the toolbar has "Linked boards" with their number, which shows them beside the others. The Findings panel names each board with what it has. The other filters work on them as on any finding.
