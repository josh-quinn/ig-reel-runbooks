# Design System: Reel Runbooks ("Stark Minimal")
**Project ID:** 10563011517900348948 (screen `5639f170a2da4a4586a3b66f25aa64c5`)

## 1. Visual Theme & Atmosphere
Stark, quiet and content-first. Pictures carry all the colour; the interface is near-black on white. Regions are
separated by space, not borders or boxes. Dense but calm, for long browsing sessions.

## 2. Color Palette & Roles
Light values come from the Stitch screen. **Dark values are derived, not from a mockup**; check their contrast when built.

| Role (CSS variable) | Light | Dark |
|---|---|---|
| Paper `--background` | Pure White `#ffffff` | Near Black `#09090b` |
| Soft fill `--surface-low` (chips, inputs, active row) | Mist Zinc `#f4f4f5` | Charcoal `#18181b` |
| Stronger fill `--surface-high`, hairline `--outline-variant` | Pale Zinc `#e4e4e7` | Graphite `#27272a` |
| Ink `--on-surface`, primary action `--primary` | Ink Black `#09090b` | Soft White `#fafafa` |
| Text on primary `--on-primary` | White `#ffffff` | Near Black `#09090b` |
| Secondary text `--on-surface-variant` (darkened from the mockup's `#71717a` for contrast) | Slate Zinc `#6b6b74` | Ash `#a1a1aa` |
| Outline `--outline` | Ash `#a1a1aa` | Iron `#52525b` |
| Destructive `--error` | Signal Red `#dc2626` | Coral Red `#f87171` |

## 3. Typography Rules
Both fonts are bundled. Sizes are taken from the Stitch page.

| Use | Font |
|---|---|
| Brand, folder heading | Space Grotesk 700, 17/24, tracking -0.425px |
| Post title in the panel, dialog title | Space Grotesk 600, 16/22 (dialogs 16/24), tracking -0.32px |
| Card title | Inter 600, 13/18, tracking -0.325px |
| Reading text | Inter 400, 13/21 for captions, 13/18 for answers and comments |
| Buttons, creator, counts | Inter 500, 12/16; sidebar rows 13/18 |
| Section labels | Inter 600, 11/14, uppercase, tracking 0.55px |
| Tags and badges | Inter 600, 11/14, tracking 0.44px |

Counts, dates and durations use tabular figures.

## 4. Component Stylings
* **Corners:** 2px checks and tags, 4px buttons and rows, 8px pictures, inputs and dialogs, 12px floating bar.
* **Header:** 56px high, with the 24px app icon before the name. Search 288 by 32, type filters 28 high, view switch and sort 32 high, one solid ink action.
* **Buttons:** 28px high, 10px side padding, 15px icon with a 6px gap. Primary is solid ink; secondary is soft fill or none.
* **Cards:** no box or border. A 3:4 picture, 8px gap, then creator and folder tag, then a one-line title.
* **Selection:** 2px ink ring, 2px off the picture. Checks show on hover, on focus and while anything is selected.
* **Badges:** duration or type at the bottom right, 10px in; the post shown in the panel says "Open".
* **Sidebar rows:** 32px high, 2px apart, 16px deeper per level. A 14px arrow, a 16px icon chosen from the name until you pick one, count on the right. On hover or focus "..." appears left of the count, which always stays visible.
  "All posts", "Unsorted" and "New folder" start where top-level folders do, right of the arrows. While dragging, the upper and lower quarter
  of a row are the places above and below it, shown by a 2px line; the middle is the folder itself, shown by a dashed outline.
* **Dragging folders:** dashed 2px ink outline on the target and an ink label under it that says what the drop does; red when it is refused.
* **Rename:** a field in place of the name, all of it selected. Enter or a click elsewhere saves, Esc cancels.
* **Folder menu and icon picker:** white box, 8px corners, soft shadow, next to the row. Icons are 24px buttons, six in a row.
* **List view:** 36px soft header that sorts and stays in view, 48px rows, 32px thumbnails, hairline dividers only.
* **Panel:** 360px. Sections 28px apart. AI answers sit in soft cards with 14px padding.
* **Floating bar:** 40px high, 24px from the bottom, soft shadow, labels never wrap.
* **Section switch:** Posts and Runbooks at the top of the sidebar, two 28px halves in a soft box; the active one is solid ink.
* **Filters:** 28px text buttons with a small arrow. One in use turns solid ink and shows its value.
* **Runbook rows:** at least 88px high with a 48 by 64px picture, bold title, one-line summary and up to four soft tags; creator and date on the right, hairline dividers, the open row on soft fill.
* **Videos without a runbook:** the same rows as runbooks, without tags. While runbooks are made, the second line shows the step with
  a 14px ring, the place in line, or the reason for a failure in the error colour. The run itself is one quiet line at the foot of
  the sidebar, "Making 2 of 5", with a Stop button.
* **Update row:** pinned at the foot of the Posts sidebar over a hairline, 32px like a folder row, with the time of the last update
  where folders have their count. While it runs: a 14px ring, the step, the number of new posts and Stop. An error stays above the
  row, in the error colour, with the way out below it.
* **Notes at the foot of the sidebar:** what AI is doing, has ready or could not finish, each over a hairline with its buttons below. The
  text wraps, because it can be the reason of a failure. Undo is a 32px row above Update and names the last change. Redo is a second row below it, only while there is
  something to redo.
* **Review of new folders:** a full view of at most 1180px with two trees, now (2 parts) and after (3 parts), that scroll by themselves
  between the heading and the buttons. Rows are 32px, 20px deeper per level: arrow, check, icon, name, then in grey words where it came
  from, and the count. The row in focus has a 2px outline and marks its counterpart in the other tree with the stronger fill. Each tree
  is one tab stop. The only solid ink action says what it does, "Apply: 52 folders become 39". Below 1240px only the new tree is shown.
* **Runbook text:** numbered tabs, underlined in the panel and soft 32px pills in the full view. The first action sits in a soft box, small grey capitals name the other parts, and code sits on soft fill with its Copy button.
* **Full view:** one column of at most 760px, a 24px bold title, and a bar on top that stays in view: back on the left, one solid ink action and soft ones on the right. Transcript, text on screen and caption are closed 44px soft rows. The post is in the 360px panel beside it.
* **Ask AI:** a soft 32px button right of the search. Its view is one column of at most 760px like the full view: the question as a 20px title, the
  parts of the answer 20px apart, and under each its sources as soft cards with a 48 by 64px picture, at least 220px wide. The open source has
  a 2px ink ring. A small grey label marks what is not from the library. The field for the next question comes last, in a soft 12px box.
* **Dialogs:** 512px (384px for one field) over a 35% black backdrop; one primary action, bottom right.
* **Changes from Ask AI:** one bordered 12px card in the answer lists all of them, with a line between two. Each has a 16px checkbox, what it does as
  a 15px title, and one grey line on what happens to the posts. Posts have a checkbox each; after 12 a soft button shows the rest. One ink button at
  the foot names what it does. What is done has a check mark in place of its checkbox. An offered plan is a card of the same kind.
* **Messages:** ink strip above the floating bar. Every folder change offers Undo there instead of asking first.
* **Icons:** Material Symbols Outlined, 16px, or 15px inside buttons.

## 5. Layout Principles
Three columns: 220px folders, posts, 360px panel. The grid has 20px side padding, 16px between columns and 24px between
rows: four cards wide beside the open panel on a 1728px screen, five or six without it, fewer in small windows. Below
1240px the panel slides over the posts.

**Appearance** (the sun or moon in the header) holds two choices, kept in the browser: mode (light, dark) changes only the
colours above, and style (bordered, plain) changes how regions are separated. Bordered is the default. This document
describes plain, and bordered builds on it.

**Bordered** follows the Stitch screen "Saved Posts Workspace — Dark Gallery" (`395475e2aeab43169999cf934121d8b2`). It is one block
at the end of `web/app.css`, so a rule for plain never needs to know about it:
* Header, sidebar and side panel end in a 1px `--surface-high` line. The space behind the items is tinted: `--canvas` `#f7f7f8`,
  dark `#111113`. In dark, panels and items are one step lighter than it (`#18181b`, lines `#303036`).
* Each post, runbook and the full view is a box with a 1px line, 12px corners and 8px to 24px inside; posts are 12px apart. The
  line darkens under the pointer, and a selected item has a 2px line in `--primary`.
* Fields, tags, chips and quiet buttons get the same 1px line.

## 6. Where the app differs from the mockup
* Secondary text is darker, for contrast. The selected count can be clicked to clear the selection.
* Added because the mockup has no place for them: dark switch, folder heading with rename, move, merge and delete, folder menu, comments, saved date.
* The full view hides filters, order and view, which act on the list only. The panel keeps its two buttons in view and shows the folders.
* The picture of an open video or carousel carries one dark 36px button in its middle. The post plays in the same 3:4 frame, whole and on
  black, with the browser's controls. A carousel has round 32px arrows at its sides and its count at the top, clear of those controls.
  When only Instagram's player can show a post, it takes the frame's place and 12px more on each side, because it needs 326px.
* "Not made yet" is pinned under the folders behind a hairline, because a long folder tree would push it out of sight.
* Activity is a full view of at most 860px: a table of tokens, filters, then one hairline row for each entry under its day. A failure has the
  error colour and says so in words.
* Related items use the source cards of Ask AI, one below the other in the panel, with the reason as a third line in the secondary colour.
* The bar's labels do not wrap.
* The list and the suggestion dialog come from the earlier indigo mockups, restyled to match this one.
