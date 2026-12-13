---
title: Layouts
description: Configure and switch between different window layouts.
---

## Supported Layouts

mangowm supports 14 layouts assigned per `(output, tag)`. The table below lists them in the exact `switch_layout` cycle order (`0..13`) matching C `src/layout/arrange.c`, Rust `rust/config/preset.rs`, and Rust `rust/layout.rs`, together with their IPC and status-bar symbols:

| Index | Name | Symbol | Category |
| --- | --- | --- | --- |
| 0 | `tile` | `T` | Master-stack (horizontal) |
| 1 | `scroller` | `S` | Scrollable strip (horizontal) |
| 2 | `grid` | `G` | Grid |
| 3 | `monocle` | `M` | Overlapping full-area |
| 4 | `deck` | `K` | Master-stack with overlapping stack |
| 5 | `center_tile` | `CT` | Centered master-stack |
| 6 | `right_tile` | `RT` | Right-side master-stack |
| 7 | `vertical_scroller` | `VS` | Scrollable strip (vertical) |
| 8 | `vertical_tile` | `VT` | Master-stack (vertical) |
| 9 | `vertical_grid` | `VG` | Grid (vertical) |
| 10 | `vertical_deck` | `VK` | Vertical master-stack with overlapping stack |
| 11 | `dwindle` | `DW` | Binary space-partitioning tree |
| 12 | `fair` | `F` | Even columns |
| 13 | `vertical_fair` | `VF` | Even rows |

> **Note:** The public IPC/cycle index is the `0..13` table position above (for example, `right_tile` is cycle index `6` and `vertical_tile` is `8`).

---

## Geometry by Client Count, Equal Geometries, and Overlaps

- **1 client**:
  - `tile`, `right_tile`, `vertical_tile`, `center_tile`, `deck`, `vertical_deck`, `monocle`, `dwindle`, `fair`, `vertical_fair` give the single tiled client the full work area (minus outer gaps when `smart_gaps=0`; `smart_gaps=1` removes outer gaps for a single tiled client in non-grid layouts).
  - `grid` and `vertical_grid` center a single client at 90% of the work area and retain outer margins even when `smart_gaps=1`.
  - `scroller` and `vertical_scroller` size a single client using `scroller_default_proportion_single` unless `scroller_ignore_proportion_single=1` is set.
- **2 clients**:
  - Master-stack layouts (`tile`, `right_tile`, `vertical_tile`, `center_tile`, `deck`, `vertical_deck`) with `default_master_count=1` place client 0 in the master region (sized by `default_master_factor`, default `0.55`) and client 1 in the stack region. In `center_tile` with `center_when_single_stack=1`, the master and single stack share a two-column split instead of reserving an empty second stack side.
  - `grid` / `vertical_grid` place 2 clients side-by-side (`grid`) or stacked (`vertical_grid`) at 65% cross-axis size, centered.
  - `fair` / `vertical_fair` split the full work area evenly into 2 columns (`fair`) or 2 rows (`vertical_fair`).
  - `dwindle` splits the work area into two leaves using `dwindle_split_ratio` (default `0.5`).
  - `monocle` gives both clients identical full work-area geometry (overlapping).
- **3 clients**:
  - `tile`, `right_tile`, `vertical_tile` (with `default_master_count=1`) keep client 0 in the master region and split clients 1 and 2 equally in the stack region.
  - `center_tile` (with `default_master_count=1`) places client 0 in the center and places clients 1 and 2 in the left and right stack regions.
  - `deck` and `vertical_deck` (with `default_master_count=1`) give client 0 the master region and assign clients 1 and 2 the **exact same overlapping stack rectangle**, with the focused stack client drawn on top.
  - `monocle` assigns all 3 clients **identical full work-area geometry** (overlapping).
  - `grid` / `vertical_grid` lay out a 2x2 grid with the 3rd client centered in the second row (`grid`) or second column (`vertical_grid`).
  - `fair` / `vertical_fair` distribute all 3 clients across balanced columns or rows without leaving an empty half-row/half-column.
  - `dwindle` splits the focused leaf again, subdividing one half of the 2-client split.

---

## Master Count and Per-Tag State

- **Master count**: `default_master_count` sets the initial master count for `tile`, `right_tile`, `vertical_tile`, `center_tile`, `deck`, and `vertical_deck`. Use `incnmaster,1` and `incnmaster,-1` to adjust the active `(output, tag)` master count at runtime. When `count <= master_count`, all visible tiled clients are arranged in the master region (`stack_rows` / columns).
- **Per-`(output, tag)` state**: Active layout, `master_count`, `master_factor`, `scroller` strip stacks/proportions, `dwindle` split trees, and per-tag focus history are stored independently per `(output, tag)`. Adding or removing a monitor preserves other outputs' layout and master state. Enabling `tag_gather=1` compacts occupied tags.

---

## Scroller Navigation (`scroller` and `vertical_scroller`)

`scroller` (horizontal strip) and `vertical_scroller` (vertical strip) maintain a persistent strip of columns or rows per `(output, tag)`:

- **Focus & strip movement**: `focusstack` and `focusdir` move focus along the strip or between stacked windows inside a column/row, scrolling the strip to keep the focused window visible inside `scroller_structs`.
- **Centering & overspread**: `scroller_focus_center=1` always centers the focused column/row; `scroller_prefer_center=1` centers when the focused and previously focused windows would not both fit; `scroller_prefer_overspread=1` aligns the first or last column/row to the work-area edge when appropriate.
- **Column/row stacking**: `scroller_stack,left` / `scroller_stack,right` (for `scroller`) and `scroller_stack,up` / `scroller_stack,down` (for `vertical_scroller`) merge or unstack windows within a column/row.
- **Proportions**: `set_proportion,<value>` and `switch_proportion_preset` update the focused column/row proportion (using `scroller_proportion_preset`, `scroller_default_proportion`, `scroller_default_proportion_single`, and `scroller_ignore_proportion_single`).

```ini
# Scroller layout settings
scroller_structs=20
scroller_default_proportion=0.9
scroller_focus_center=0
scroller_prefer_center=0
scroller_prefer_overspread=1
edge_scroller_pointer_focus=1
edge_scroller_focus_allow_speed=0.0
scroller_default_proportion_single=1.0
scroller_ignore_proportion_single=1
scroller_proportion_preset=0.5,0.8,1.0
```

---

## Master-Stack Settings

```ini
# Master-stack layout settings
new_is_master=1
smart_gaps=0
default_master_factor=0.55
default_master_count=1
center_master_overspread=0
center_when_single_stack=1
tag_num=9
tag_gather=0
```

---

## Dwindle Layout

`dwindle` maintains a persistent binary split tree per `(output, tag)` with stable window identities:

```ini
# Dwindle layout settings
dwindle_split_ratio=0.5
dwindle_smart_split=0
dwindle_horizontal_split=0
dwindle_vertical_split=0
dwindle_preserve_split=0
dwindle_drop_simple_split=1
dwindle_manual_split=0
```

---

## Monocle & Deck Options

```ini
# Monocle & Deck layout settings (parsed; tab/close options are not yet applied at runtime)
monocle_tab_mode=1
monocle_right_button_close=0
monocle_no_border=0
monocle_no_gap=0
monocle_no_radius=0
deck_tab_mode=1
```

> **Pending runtime options:** In the current Rust build (`mango -p`), `monocle_tab_mode`, `monocle_right_button_close`, and `deck_tab_mode` are parsed and accepted without error, but do not yet have runtime tab-bar or close-button behavior.

---

## Resizing Status and Incomplete Resizing

- **Working**:
  - `setmfact` adjusts `master_factor` for master-stack layouts.
  - `set_proportion`, `switch_proportion_preset`, and `resizewin` adjust `scroller` and `vertical_scroller` strip proportions.
  - `resizewin` and pointer-drag split resizing adjust `dwindle` split ratios.
  - `resizewin` resizes floating windows.
  - In Tile, Right Tile, Vertical Tile and Center Tile, `resizewin` and a bound resize drag change the master split and the relative sizes of clients within a column or row. Deck changes the master split while keeping the stack overlapped.
  - Grid and Fair share adjustable row and column boundaries, including their vertical variants. Monocle has no divider.
  - `smartmovewin` and `smartresizewin` switch the focused window to floating mode and step in a cardinal direction. They account for work area edges, gaps and nearby floating windows.

Sizing state belongs to the output and tag. Grid takes track weights from the first client in each row or column. Fair prefers clients that remained on the same track. Full ratio restoration across tag changes still needs comparison with upstream.

---

## Switching Layouts

You can cycle through layouts with `switch_layout` (which cycles `circle_layout` when non-empty, or all 14 layouts in `0..13` order otherwise) or jump directly with `setlayout`:

```ini
# Custom layout cycle order
circle_layout=grid,scroller,tile

# Keybindings
bind=SUPER,n,switch_layout
bind=SUPER,t,setlayout,tile
bind=SUPER,s,setlayout,scroller
```

You can also assign default layouts per tag using [Tag Rules](rules.md#tag-rules).
