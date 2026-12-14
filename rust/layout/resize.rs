//! Per-tag sizing. Master groups keep relative weights by client identity.
//! Grid and fair use shared tracks so dragging a divider moves the whole row or column.
use super::{Layout, grid};
use smithay::utils::{Logical, Point, Rectangle};
use std::collections::HashMap;

type Rect = Rectangle<i32, Logical>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Ratios {
    pub(super) columns: Vec<f32>,
    pub(super) rows: Vec<f32>,
    cells: HashMap<u64, [Track; 2]>,
    weights: HashMap<(u64, bool), f32>,
}

#[derive(Clone, Copy)]
pub(crate) struct Resize<'a> {
    pub layout: Layout,
    pub masters: usize,
    pub clients: &'a [(u64, Rect)],
    pub index: usize,
    pub delta: Point<i32, Logical>,
    // Which half of the client the pointer grabbed. Keyboard steps prefer the next track.
    pub grab: Option<(bool, bool)>,
}

fn adjust_track(
    weights: &mut Vec<f32>,
    count: usize,
    index: usize,
    delta: i32,
    span: i32,
    uneven_fair: bool,
) {
    if count < 2 || delta == 0 || span <= 0 {
        return;
    }
    // resize_tile_grid_fair resolves the neighbour from the occupied
    // track range even for pointer drags. An outside edge still moves a split.
    let previous = index + 1 == count;
    let other = if previous { index - 1 } else { index + 1 };
    weights.resize(count, 1.);
    let change = delta as f32 * weights[index] / span as f32 * if previous { -1. } else { 1. };
    if uneven_fair && index.max(other) == count - 1 {
        // The final row exists only in the taller columns. C fixes its
        // weight at one, so solve for the preceding row's relative weight.
        let a = count - 2;
        let b = count - 1;
        let shift = if index == a { change } else { -change };
        let share = ((weights[a] + shift) / (weights[a] + weights[b])).clamp(0.01, 0.99);
        weights[a] = (share / (1.0 - share)).clamp(0.1, 10.0);
        weights[b] = 1.;
        return;
    }
    let change = change.clamp(0.1 - weights[index], weights[other] - 0.1);
    weights[index] += change;
    weights[other] -= change;
}

fn group(layout: Layout, masters: usize, index: usize) -> usize {
    if index < masters {
        0
    } else if layout == Layout::CenterTile {
        1 + (index - masters) % 2
    } else {
        1
    }
}

// Store physical axes so switching orientation preserves client proportions.
#[derive(Clone, Copy, Debug)]
struct Track {
    index: usize,
    weight: f32,
}

fn cell(layout: Layout, n: usize, index: usize) -> (usize, usize) {
    let cols = grid::square_columns(n);
    if matches!(layout, Layout::Grid | Layout::VerticalGrid) {
        return (index % cols, index / cols);
    }
    let short = n / cols;
    let split = cols - n % cols;
    let head = short * split;
    if index < head {
        (index / short, index % short)
    } else {
        (
            split + (index - head) / (short + 1),
            (index - head) % (short + 1),
        )
    }
}

impl Ratios {
    // Explicit exchanges keep divider positions fixed. Ordinary reorders
    // (including zoom) still let the proportions follow client identities.
    pub(crate) fn exchange_slots(&mut self, a: u64, b: u64) {
        fn exchange<K: Copy + Eq + std::hash::Hash, V>(map: &mut HashMap<K, V>, a: K, b: K) {
            let left = map.remove(&a);
            if let Some(right) = map.remove(&b) {
                map.insert(a, right);
            }
            if let Some(left) = left {
                map.insert(b, left);
            }
        }
        exchange(&mut self.cells, a, b);
        for master in [true, false] {
            exchange(&mut self.weights, (a, master), (b, master));
        }
    }

    pub(crate) fn forget(&mut self, id: u64) {
        self.cells.remove(&id);
        self.weights.remove(&(id, true));
        self.weights.remove(&(id, false));
    }

    // Grid reads each track from its first client. Fair prefers a client
    // that stayed on the same track, falling back to the first saved weight.
    pub(crate) fn sync_grid(&mut self, layout: Layout, clients: &[(u64, Rect)]) {
        let n = clients.len();
        let fair = matches!(layout, Layout::Fair | Layout::VerticalFair);
        if n == 0
            || self.cells.is_empty()
            || (!fair && (n == 1 || !matches!(layout, Layout::Grid | Layout::VerticalGrid)))
        {
            return;
        }
        let cols = grid::square_columns(n);
        self.columns.clear();
        self.columns.resize(cols, 0.);
        self.rows.clear();
        self.rows.resize(n.div_ceil(cols), 0.);
        let axis = usize::from(layout.is_vertical());
        for (i, (id, _)) in clients.iter().enumerate() {
            let (col, row) = cell(layout, n, i);
            let saved = self.cells.get(id);
            for (slot, idx, first, physical) in [
                (&mut self.columns[col], col, row == 0, axis),
                (&mut self.rows[row], row, col == 0, 1 - axis),
            ] {
                let track = saved.map(|pair| pair[physical]);
                if fair {
                    if let Some(old) = track
                        && (old.index == idx || *slot == 0.)
                    {
                        *slot = old.weight;
                    }
                } else if first {
                    *slot = track.map_or(1., |t| t.weight);
                }
            }
        }
        for w in self.columns.iter_mut().chain(self.rows.iter_mut()) {
            if *w == 0. {
                *w = 1.;
            }
        }
        self.save_cells(layout, clients);
    }

    fn save_cells(&mut self, layout: Layout, clients: &[(u64, Rect)]) {
        for (i, (id, _)) in clients.iter().enumerate() {
            let (col, row) = cell(layout, clients.len(), i);
            let mut pair = [
                Track {
                    index: col,
                    weight: self.columns.get(col).copied().unwrap_or(1.),
                },
                Track {
                    index: row,
                    weight: self.rows.get(row).copied().unwrap_or(1.),
                },
            ];
            if layout.is_vertical() {
                pair.swap(0, 1);
            }
            self.cells.insert(*id, pair);
        }
    }

    pub(crate) fn resize(&mut self, req: Resize<'_>, factor: &mut f32) {
        let Resize {
            layout,
            masters,
            clients,
            index,
            delta,
            grab,
        } = req;
        let n = clients.len();
        let (id, geom) = clients[index];
        let (dx, dy, w, h, grab) = if layout.is_vertical() {
            (
                delta.y,
                delta.x,
                geom.size.h,
                geom.size.w,
                grab.map(|(l, t)| (t, l)),
            )
        } else {
            (delta.x, delta.y, geom.size.w, geom.size.h, grab)
        };
        if matches!(
            layout,
            Layout::Grid | Layout::VerticalGrid | Layout::Fair | Layout::VerticalFair
        ) {
            let cols = grid::square_columns(n);
            let rows = n.div_ceil(cols);
            let (col, row) = cell(layout, n, index);
            adjust_track(&mut self.columns, cols, col, dx, w, false);
            adjust_track(
                &mut self.rows,
                rows,
                row,
                dy,
                h,
                matches!(layout, Layout::Fair | Layout::VerticalFair) && !n.is_multiple_of(cols),
            );
            self.save_cells(layout, clients);
            return;
        }
        let master = index < masters;
        if dx != 0 && masters > 0 && (n > masters || layout == Layout::CenterTile) {
            let mut change =
                dx as f32 * if master { *factor } else { 1. - *factor } / w.max(1) as f32;
            if layout == Layout::RightTile {
                change = -change;
            }
            if layout == Layout::CenterTile {
                if master {
                    change *= if grab.is_some_and(|p| p.0) { -2. } else { 2. };
                } else if geom.loc.x < clients[0].1.loc.x {
                    change = -change;
                }
            }
            *factor = (*factor + change).clamp(0.1, 0.9);
        }
        if dy == 0 || matches!(layout, Layout::Deck | Layout::VerticalDeck) {
            return;
        }
        let role = group(layout, masters, index);
        let mut members = clients
            .iter()
            .enumerate()
            .filter(|(i, _)| group(layout, masters, *i) == role);
        let Some((first, _)) = members.next() else {
            return;
        };
        let Some((last, _)) = members.next_back() else {
            return;
        };
        let group_size = (members.count() + 2) as f32;
        let direction = if index == first {
            1.
        } else if index == last {
            -1.
        } else if grab.is_none_or(|p| p.1) {
            -2.
        } else {
            2.
        };
        let weight = |id| self.weights.get(&(id, master)).copied().unwrap_or(1.);
        let other: f32 = clients
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index && group(layout, masters, *i) == role)
            .map(|(_, c)| weight(c.0))
            .sum();
        let old = weight(id) / (weight(id) + other);
        let share = (old + direction * dy as f32 * old / h.max(1) as f32).clamp(0.1, 0.9);
        // Normalize after every step to keep long resize sequences numerically stable.
        let scale = (1. - share) * group_size / other;
        for (i, (member, _)) in clients.iter().enumerate() {
            if group(layout, masters, i) == role {
                let v = self.weights.entry((*member, master)).or_insert(1.);
                *v = if *member == id {
                    share * group_size
                } else {
                    (*v * scale).max(1e-6)
                };
            }
        }
    }

    pub(super) fn apply_groups(
        &self,
        layout: Layout,
        masters: usize,
        clients: &[(u64, Rect)],
        tiles: &mut [Rect],
    ) {
        if self.weights.is_empty()
            || !matches!(
                layout,
                Layout::Tile | Layout::RightTile | Layout::VerticalTile | Layout::CenterTile
            )
        {
            return;
        }
        for role in 0..3 {
            let indices: Vec<_> = (0..tiles.len())
                .filter(|&i| group(layout, masters, i) == role)
                .collect();
            if indices.len() < 2 {
                continue;
            }
            let weight = |i: usize| {
                self.weights
                    .get(&(clients[i].0, role == 0))
                    .copied()
                    .unwrap_or(1.)
            };
            let mut sum: f32 = indices.iter().map(|&i| weight(i)).sum();
            let mut left: i32 = indices.iter().map(|&i| tiles[i].size.h).sum();
            let mut y = tiles[indices[0]].loc.y;
            let gap = tiles[indices[1]].loc.y - y - tiles[indices[0]].size.h;
            if gap < 0 {
                continue;
            }
            for (pos, &i) in indices.iter().enumerate() {
                let remaining = (indices.len() - pos - 1) as i32;
                let span = if remaining == 0 {
                    left
                } else {
                    ((left as f32 * weight(i) / sum) as i32).clamp(1, left - remaining)
                };
                tiles[i].loc.y = y;
                tiles[i].size.h = span;
                y += span + gap;
                left -= span;
                sum -= weight(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LayoutConfig;

    #[test]
    fn exchange_preserves_grid_dividers_and_sparse_master_and_stack_weights() {
        let mut ratios = Ratios::default();
        let mut clients: Vec<_> = (0..4)
            .map(|id| (id, Rect::from_size((400, 300).into())))
            .collect();
        ratios.resize(
            Resize {
                layout: Layout::Grid,
                masters: 1,
                clients: &clients,
                index: 0,
                delta: (100, 0).into(),
                grab: None,
            },
            &mut 0.5,
        );
        ratios.weights.insert((0, true), 1.25);
        ratios.weights.insert((1, false), 0.75);
        clients.swap(0, 1);
        ratios.exchange_slots(0, 1);
        ratios.sync_grid(Layout::Grid, &clients);
        assert_eq!(ratios.columns, [1.25, 0.75]);
        assert_eq!(
            ratios.weights,
            HashMap::from([((1, true), 1.25), ((0, false), 0.75)])
        );
    }

    #[test]
    fn grid_uses_the_new_head_client_after_closing_or_reordering() {
        let mut ratios = Ratios::default();
        let mut clients: Vec<_> = (0..5)
            .map(|id| (id, Rect::from_size((400, 300).into())))
            .collect();
        ratios.resize(
            Resize {
                layout: Layout::Grid,
                masters: 1,
                clients: &clients,
                index: 1,
                delta: (100, 0).into(),
                grab: Some((true, false)),
            },
            &mut 0.5,
        );
        assert_eq!(ratios.columns, [1., 1.25, 0.75]);
        ratios.forget(1);
        clients.remove(1);
        ratios.sync_grid(Layout::Grid, &clients);
        assert_eq!(ratios.columns, [1., 0.75]);
        clients.swap(0, 1);
        ratios.sync_grid(Layout::Grid, &clients);
        assert_eq!(ratios.columns, [0.75, 1.]);
        ratios.sync_grid(Layout::VerticalGrid, &clients);
        assert_eq!(ratios.columns, [1., 1.]);
        assert_eq!(ratios.rows, [0.75, 0.75]);
    }

    #[test]
    fn resize_moves_each_supported_static_divider_without_losing_area() {
        for layout in Layout::SUPPORTED {
            if matches!(
                layout,
                Layout::Scroller | Layout::VerticalScroller | Layout::Dwindle | Layout::Monocle
            ) {
                continue;
            }
            for n in 2..=9 {
                let mut cfg = LayoutConfig::default();
                let size = (1250, 850).into();
                let original = layout.arrange_with_config(size, n, &cfg);
                let clients: Vec<_> = original
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(i, r)| (i as u64, r))
                    .collect();
                let mut ratios = Ratios::default();
                let req = Resize {
                    layout,
                    masters: 1,
                    clients: &clients,
                    index: 0,
                    delta: (40, 40).into(),
                    grab: None,
                };
                ratios.resize(req, &mut cfg.default_master_factor);
                let tiles = layout.arrange_weighted(size, n, &cfg, Some(&ratios), &clients);
                assert_ne!(tiles, original, "{layout:?} n={n}");
                for (i, r) in tiles.iter().enumerate() {
                    assert!(r.size.w > 0 && r.size.h > 0 && r.loc.x >= 0 && r.loc.y >= 0);
                    assert!(r.loc.x + r.size.w <= size.w && r.loc.y + r.size.h <= size.h);
                    for other in &tiles[..i] {
                        if r.overlaps(*other) {
                            assert!(
                                matches!(layout, Layout::Deck | Layout::VerticalDeck) && r == other
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn centered_stacks_resize_independently_and_keep_their_gaps() {
        let layout = Layout::CenterTile;
        let mut cfg = LayoutConfig::default();
        let size = (1280, 800).into();
        let before = layout.arrange_with_config(size, 5, &cfg);
        let clients: Vec<_> = before
            .iter()
            .copied()
            .enumerate()
            .map(|(i, r)| (i as u64, r))
            .collect();
        let mut ratios = Ratios::default();
        let req = Resize {
            layout,
            masters: 1,
            clients: &clients,
            index: 1,
            delta: (0, 45).into(),
            grab: None,
        };
        ratios.resize(req, &mut cfg.default_master_factor);
        let after = layout.arrange_weighted(size, 5, &cfg, Some(&ratios), &clients);
        for i in [0, 2, 4] {
            assert_eq!(before[i], after[i]);
        }
        assert!((after[1].size.h - before[1].size.h - 45).abs() <= 1);
        assert_eq!(
            after[3].loc.y - after[1].loc.y - after[1].size.h,
            cfg.gap_inner_vertical
        );
        assert_eq!(
            after[3].loc.y + after[3].size.h,
            before[3].loc.y + before[3].size.h
        );
    }

    #[test]
    fn shared_grid_tracks_clamp_and_outer_grabs_move_the_internal_divider() {
        let mut tracks = Vec::new();
        adjust_track(&mut tracks, 3, 0, 100, 400, false);
        assert_eq!(tracks, [1.25, 0.75, 1.]);
        adjust_track(&mut tracks, 3, 2, i32::MAX, 400, false);
        assert!((tracks[2] - 0.1).abs() < 1e-5);
        assert!((tracks.iter().sum::<f32>() - 3.).abs() < 1e-5);
    }

    #[test]
    fn fair_extra_track_stays_at_unit_weight_on_both_axes() {
        for layout in [Layout::Fair, Layout::VerticalFair] {
            for id in [5, 6] {
                let mut cfg = LayoutConfig::default();
                let size = (1200, 900).into();
                let clients: Vec<_> = layout
                    .arrange_with_config(size, 7, &cfg)
                    .into_iter()
                    .enumerate()
                    .map(|(id, r)| (id as u64, r))
                    .collect();
                // Seven clients fill 2, 2, 3 cells. Resize from either side
                // of the last divider in the tall column.
                let span = if layout.is_vertical() {
                    clients[id].1.size.w
                } else {
                    clients[id].1.size.h
                };
                let mut ratios = Ratios::default();
                ratios.resize(
                    Resize {
                        layout,
                        masters: 1,
                        clients: &clients,
                        index: id,
                        delta: (30, 30).into(),
                        grab: Some((false, false)),
                    },
                    &mut cfg.default_master_factor,
                );
                let share = (1. + 30. / span as f32) / 2.;
                assert_eq!(ratios.rows[2], 1.);
                assert!((ratios.rows[1] - share / (1. - share)).abs() < 1e-5);
                let after = layout.arrange_weighted(size, 7, &cfg, Some(&ratios), &clients);
                assert_ne!(after[0].size, clients[0].1.size);
            }
        }
    }
}
