# The Compare and Review pages

These two pages serve the last look before an order: what changed since the boards that exist, and what a person has approved.

## Compare with an older revision

The Compare page shows what changed in the design since another revision: the nets, the parts, and the lines of the bill of materials (BOM). Use it before you order boards again, to see that only the intended changes are in.

Type a commit, a branch, or a tag of the design's git repository, and press Enter. The "Last commit" button compares your files with the last commit. "File…" and "Folder…" compare with another design. The app reads a git revision from the repository and does not touch your files.

| Change | What it means |
|---|---|
| Added, removed | Only one of the revisions has it. |
| Renamed | The net has the same pins under another name. |
| Changed | The name is the same, but the pins or fields differ. |

A BOM line shows only when the number of its parts changed. A part whose designator changed shows as one part removed and one added. "Read again" reads both revisions again, for example after a branch has moved.

The page compares the project's own board, not the boards linked to it.

![The Compare page: R4 has another value, and a finding is gone](../assets/app/compare-light.png#only-light)
![The Compare page: R4 has another value, and a finding is gone](../assets/app/compare-dark.png#only-dark)

## Review a design

The Review page takes you through a design net by net or part by part. Open an item to see its interfaces, its findings, and its pins. Then approve it, reject it, or leave a comment for a colleague. The page then opens the next item.

A verdict holds only for what you looked at. When the pins of a net change, the net loses its verdict and moves to the group "Changed since". The same happens to a part when its value or the net of one of its pins changes. The page still shows the old verdict with its day.

The verdicts are in the file `NAME.review.toml` beside the project file. Commit it with the design, so that everyone sees the state of the review.

![The Review page with the first net of the demo board](../assets/app/review-light.png#only-light)
![The Review page with the first net of the demo board](../assets/app/review-dark.png#only-dark)
