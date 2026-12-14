//! Pointer release placement from manage/drag_drop.c and animation/client.c.
use super::{Desktop, Layout, Logical, Point, Presentation, Rectangle, WindowDrag};
use crate::config::LayoutConfig;
type Rect = Rectangle<i32, Logical>;

#[derive(Clone, Copy)]
pub(super) struct Target {
    pub(super) id: u64,
    pub(super) zone: Rect,
    horizontal: bool,
    before: bool,
}

fn zone(
    layout: Layout,
    master: bool,
    count: usize,
    rect: Rect,
    point: Point<f64, Logical>,
    cfg: &LayoutConfig,
    id: u64,
) -> Target {
    let local = point - rect.loc.to_f64();
    let (x, y) = (local.x, local.y);
    let (w, h) = (f64::from(rect.size.w), f64::from(rect.size.h));
    let simple = layout == Layout::Dwindle && cfg.dwindle_drop_simple_split;
    let horizontal = match layout {
        Layout::Dwindle if simple => w >= h,
        Layout::Tile
        | Layout::Deck
        | Layout::RightTile
        | Layout::CenterTile
        | Layout::VerticalTile
        | Layout::VerticalDeck => {
            if master && count > 1 {
                return Target {
                    id,
                    zone: rect,
                    before: true,
                    horizontal: false,
                };
            }
            master != matches!(layout, Layout::VerticalTile | Layout::VerticalDeck)
        }
        _ => x.min(w - x) <= y.min(h - y),
    };
    let (position, length) = if horizontal {
        (x, rect.size.w)
    } else {
        (y, rect.size.h)
    };
    let before = if simple
        || matches!(
            layout,
            Layout::Tile
                | Layout::Deck
                | Layout::RightTile
                | Layout::CenterTile
                | Layout::VerticalTile
                | Layout::VerticalDeck
        ) {
        position < f64::from(length) * 0.5
    } else {
        position <= f64::from(length) * 0.5
    };
    let split = if simple {
        (length as f32 * cfg.dwindle_split_ratio) as i32
    } else {
        length / 2
    };
    let offset = if before { 0 } else { split };
    let size = if before { split } else { length - split }.max(1);
    let mut zone = rect;
    if horizontal {
        zone.loc.x += offset;
        zone.size.w = size;
    } else {
        zone.loc.y += offset;
        zone.size.h = size;
    }
    Target {
        id,
        zone,
        horizontal,
        before,
    }
}

// client_drag_begin caps the card at half the source output on both axes.
pub(super) fn card(source: Rect, output: Rect, pointer: Point<f64, Logical>) -> Rect {
    let ratio =
        |size: i32, available: i32| f64::from((available / 2).max(1)) / f64::from(size.max(1));
    let factor = ratio(source.size.w, output.size.w)
        .min(ratio(source.size.h, output.size.h))
        .min(1.);
    let scaled = |size| ((f64::from(size) * factor).round() as i32).max(1);
    let size = smithay::utils::Size::from((scaled(source.size.w), scaled(source.size.h)));
    Rect::new(
        pointer.to_i32_round() - Point::from((size.w / 2, size.h / 2)),
        size,
    )
}

impl Desktop {
    pub(super) fn tile_drop_target(&self) -> Option<Target> {
        let drag = self.drag.filter(|d| d.from_tile)?;
        let point = self.pointer_location();
        let name = self.space.output_under(point).next()?.name();
        let state = self.state_for_name(Some(&name));
        let tag = state.view.first();
        let mut count = 0;
        let mut best = None;
        let mut min = f64::INFINITY;
        for entry in &self.windows {
            if entry.id == drag.id
                || entry.floating
                || !entry.mapped
                || entry.minimized()
                || entry.unmanaged_global
                || entry.presentation != Presentation::Tiled
                || entry.output_name.as_ref() != Some(&name)
                || !state.view.intersects(entry.tags)
            {
                continue;
            }
            let rect = entry.geometry;
            let local = point - rect.loc.to_f64();
            let dist = if rect.to_f64().contains(point) {
                -1.
            } else {
                (local.x - f64::from(rect.size.w) / 2.).powi(2)
                    + (local.y - f64::from(rect.size.h) / 2.).powi(2)
            };
            if dist < min {
                min = dist;
                best = Some((count, entry));
            }
            count += 1;
        }
        let (index, entry) = best?;
        Some(zone(
            state.layouts[tag],
            index < state.master_counts[tag],
            count,
            entry.geometry,
            point,
            &self.config.layout,
            entry.id,
        ))
    }

    pub(super) fn finish_tile_drop(&mut self, drag: WindowDrag, target: Option<Target>) {
        let Some(index) = self.windows.iter().position(|e| e.id == drag.id) else {
            return;
        };
        let entry = &mut self.windows[index];
        entry.floating = false;
        entry.float_geometry = drag.saved_float;
        let Some(name) = entry.output_name.clone() else {
            return;
        };
        let state = self.output_states.state_for_mut(Some(&name));
        if !entry.tags.intersects(state.view) {
            entry.tags = state.view;
        }
        let Some(target) = target else { return };
        let tag = state.view.first();
        let layout = state.layouts[tag];
        let cfg = &self.config.layout;
        if layout == Layout::Dwindle
            && let Some(tree) = &mut state.dwindle_trees[tag]
        {
            tree.remove(drag.id, cfg);
            tree.insert(
                drag.id,
                Some(target.id),
                cfg.dwindle_split_ratio,
                target.before,
                target.horizontal,
                !cfg.dwindle_drop_simple_split,
                false,
            );
        }
        if matches!(layout, Layout::Scroller | Layout::VerticalScroller)
            && let Some(strip) = &mut state.scroller_states[tag]
        {
            strip.drop_next_to(
                drag.id,
                target.id,
                target.before,
                target.horizontal == (layout == Layout::VerticalScroller),
                state.scroller_defaults[tag],
            );
        }
        let before = target.before ^ (layout == Layout::RightTile && target.horizontal);
        let Some(dest) = self.windows.iter().position(|e| e.id == target.id) else {
            return;
        };
        let moved = self.windows.remove(index);
        self.windows.insert(
            dest - usize::from(index < dest) + usize::from(!before),
            moved,
        );
    }

    pub(super) fn snap_floating(&mut self, id: u64) {
        let Some(index) = self.windows.iter().position(|e| e.id == id && e.floating) else {
            return;
        };
        let entry = &self.windows[index];
        let Some(name) = entry.output_name.as_deref() else {
            return;
        };
        let Some(output) = self.space.outputs().find(|o| o.name() == name).cloned() else {
            return;
        };
        let Some(bounds) = self.space.output_geometry(&output) else {
            return;
        };
        let work = self.layers.arrange(&output, bounds);
        let view = self.view_for(name);
        let others = self
            .windows
            .iter()
            .filter(|e| {
                e.id != id
                    && e.mapped
                    && !e.minimized()
                    && e.floating
                    && e.output_name.as_deref() == Some(name)
                    && view.intersects(e.tags)
            })
            .map(|e| e.geometry);
        if let Some(rect) = entry.float_geometry {
            self.windows[index].float_geometry = Some(snap(
                rect,
                [bounds, work],
                others,
                self.config.layout.snap_distance,
            ));
        }
    }
}

// Compare independent axes in signed coordinates, including outputs left of the origin.
fn snap(mut rect: Rect, bounds: [Rect; 2], others: impl Iterator<Item = Rect>, limit: i32) -> Rect {
    let mut distances = [limit; 4];
    let mut consider = |other: Rect, inside: bool| {
        let far = other.loc + other.size.to_point();
        let end = rect.loc + rect.size.to_point();
        let (start, stop) = if inside {
            (other.loc, far)
        } else {
            (far, other.loc)
        };
        for (min, gap) in distances.iter_mut().zip([
            rect.loc.x.saturating_sub(start.x),
            stop.x.saturating_sub(end.x),
            rect.loc.y.saturating_sub(start.y),
            stop.y.saturating_sub(end.y),
        ]) {
            if gap >= 0 {
                *min = (*min).min(gap);
            }
        }
    };
    for bound in bounds {
        consider(bound, true);
    }
    for other in others {
        consider(other, false);
    }
    let shift = |a: i32, b: i32| {
        if a < b {
            -a
        } else if b < limit {
            b
        } else {
            0
        }
    };
    rect.loc += Point::from((
        shift(distances[0], distances[1]),
        shift(distances[2], distances[3]),
    ));
    rect
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_card_fits_both_axes_and_never_upscales() {
        let output = Rect::new((0, 0).into(), (1200, 800).into());
        let pointer = (-100., 300.).into();
        let tall = Rect::from_size((600, 800).into());
        assert_eq!(
            card(tall, output, pointer),
            Rect::new((-250, 100).into(), (300, 400).into())
        );
        let small = Rect::from_size((151, 99).into());
        assert_eq!(card(small, output, pointer).size, small.size);
    }
    #[test]
    fn snap_uses_nearest_gap_per_axis_and_strict_threshold() {
        let bounds = Rect::new((-1000, 0).into(), (1000, 800).into());
        let work = Rect::new((-1000, 40).into(), (1000, 760).into());
        let rect = Rect::new((-970, 48).into(), (300, 200).into());
        let neighbor = Rect::new((-665, 100).into(), (200, 150).into());
        assert_eq!(
            snap(rect, [bounds, work], std::iter::empty(), 30).loc,
            (-970, 40).into()
        );
        assert_eq!(
            snap(rect, [bounds, work], std::iter::once(neighbor), 30).loc,
            (-965, 40).into()
        );
        assert_eq!(
            snap(rect, [bounds, work], std::iter::once(neighbor), 0),
            rect
        );
    }
    #[test]
    fn placement_tracks_master_orientation_and_dwindle_ratio() {
        let cfg = LayoutConfig {
            dwindle_split_ratio: 0.6,
            ..Default::default()
        };
        let rect = Rect::new((100, 100).into(), (400, 200).into());
        let at =
            |layout, master, count| zone(layout, master, count, rect, (465., 110.).into(), &cfg, 7);
        assert_eq!(at(Layout::Tile, true, 2).zone, rect);
        assert_eq!(at(Layout::Tile, false, 2).zone.size, (400, 100).into());
        assert_eq!(
            at(Layout::VerticalTile, false, 2).zone.loc,
            (300, 100).into()
        );
        assert_eq!(
            at(Layout::Dwindle, false, 2).zone,
            Rect::new((340, 100).into(), (160, 200).into())
        );
        assert!(at(Layout::Scroller, false, 2).before);
    }
}
