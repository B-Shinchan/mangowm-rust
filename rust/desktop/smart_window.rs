//! Floating window steps and obstacle snapping from src/dispatch/bind.c.
use super::{Desktop, Direction, Logical, Presentation, Rectangle, requested_size};
use crate::config::LayoutConfig;

type Rect = Rectangle<i32, Logical>;

impl Desktop {
    pub(super) fn smart_window(&mut self, dir: Direction, resize: bool) {
        let Some(i) = self.focused_window_index() else {
            return;
        };
        if self.windows[i].presentation == Presentation::Fullscreen {
            return;
        }
        let Some(output) = self
            .space
            .outputs()
            .find(|o| self.windows[i].output_name.as_deref() == Some(o.name().as_str()))
            .cloned()
        else {
            return;
        };
        let Some(bounds) = self.space.output_geometry(&output) else {
            return;
        };
        if !self.windows[i].floating && !self.make_floating(i, false) {
            return;
        }
        let work = self.layers.arrange(&output, bounds);
        let entry = &self.windows[i];
        let Some(current) = entry.float_geometry else {
            return;
        };
        let obstacles = self
            .windows
            .iter()
            .filter(|e| {
                e.id != entry.id
                    && e.output_name == entry.output_name
                    && e.floating
                    && e.mapped
                    && !e.minimized()
                    && self.space.element_location(&e.window).is_some()
            })
            .map(|e| e.geometry);
        let mut next = step(current, work, dir, resize, &self.config.layout, obstacles);
        if resize && let Some(top) = entry.window.toplevel() {
            next.size = requested_size(top, next.size);
        }
        self.windows[i].float_geometry = Some(next);
        self.relayout();
    }
}

fn step(
    mut rect: Rect,
    work: Rect,
    dir: Direction,
    resize: bool,
    cfg: &LayoutConfig,
    obstacles: impl Iterator<Item = Rect>,
) -> Rect {
    let horizontal = matches!(dir, Direction::Left | Direction::Right);
    let forward = matches!(dir, Direction::Right | Direction::Down);
    let project = |r: Rect| {
        if horizontal {
            (r.loc.x, r.size.w, r.loc.y, r.size.h)
        } else {
            (r.loc.y, r.size.h, r.loc.x, r.size.w)
        }
    };
    let (start, len, cross, span) = project(rect);
    let (base, extent, _, _) = project(work);
    let (inner, outer, divisor) = if horizontal {
        (
            cfg.gap_inner_horizontal,
            cfg.gap_outer_horizontal,
            if resize { 16 } else { 6 },
        )
    } else {
        (
            cfg.gap_inner_vertical,
            cfg.gap_outer_vertical,
            if resize { 8 } else { 4 },
        )
    };
    let distance = extent / divisor;
    let end = start.saturating_add(len);
    let mut value = if resize && !forward {
        (len - distance).max(extent / 10).max(1)
    } else {
        let edge = if forward { end } else { start };
        let target = if forward {
            edge.saturating_add(distance)
        } else {
            edge.saturating_sub(distance)
        };
        let mut snap = None;
        for obstacle in obstacles {
            let (pos, size, y, h) = project(obstacle);
            if cross.saturating_add(span) < y || cross > y.saturating_add(h) {
                continue;
            }
            let boundary = if forward {
                pos.saturating_sub(inner)
            } else {
                pos.saturating_add(size).saturating_add(inner)
            };
            if boundary > edge.min(target) && boundary < edge.max(target) {
                let previous = snap.unwrap_or(boundary);
                // C chooses the furthest crossed edge specifically for downward growth.
                snap = Some(if !forward || (resize && !horizontal) {
                    boundary.max(previous)
                } else {
                    boundary.min(previous)
                });
            }
        }
        let snapped = snap.unwrap_or(target);
        if forward {
            snapped
                .min(base.saturating_add(extent).saturating_sub(outer))
                .saturating_sub(if resize { start } else { len })
        } else {
            snapped.max(base.saturating_add(outer))
        }
    };
    if resize {
        value = value.max(1)
    }
    match (horizontal, resize) {
        (true, true) => rect.size.w = value,
        (true, false) => rect.loc.x = value,
        (false, true) => rect.size.h = value,
        (false, false) => rect.loc.y = value,
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smart_steps_follow_work_area_and_only_snap_to_crossed_edges() {
        let work = Rect::new((100, 50).into(), (1600, 800).into());
        let r = Rect::new((400, 200).into(), (200, 160).into());
        let cfg = LayoutConfig {
            gap_inner_horizontal: 8,
            gap_inner_vertical: 6,
            gap_outer_vertical: 10,
            ..Default::default()
        };
        let test = |dir, resize| {
            step(
                r,
                work,
                dir,
                resize,
                &cfg,
                [
                    Rect::new((640, 220).into(), (30, 30).into()),
                    Rect::new((630, 500).into(), (30, 30).into()),
                    Rect::new((410, 390).into(), (30, 30).into()),
                ]
                .into_iter(),
            )
        };
        assert_eq!(test(Direction::Right, false).loc.x, 432);
        assert_eq!(test(Direction::Right, true).size.w, 232);
        assert_eq!(test(Direction::Down, true).size.h, 184);
        assert_eq!(test(Direction::Up, false).loc.y, 60);
        assert_eq!(test(Direction::Up, true).size.h, 80);
        assert_eq!(test(Direction::Left, true).size.w, 160);
    }
}
