//! Tiled placement changes are committed immediately. Animate the scene
//! rectangle so clients receive one configure and navigation uses final geometry.
use crate::config::LayoutConfig;
use smithay::utils::{Logical, Rectangle};
use std::{cell::Cell, time::Instant};

type Geometry = Rectangle<i32, Logical>;

#[derive(Clone, Copy)]
struct Slide {
    start: Instant,
    from: Geometry,
    target: Geometry,
    shown: Geometry,
}

#[derive(Default)]
pub(crate) struct Motion(Cell<Option<Slide>>);

impl Motion {
    pub(crate) fn reset(&self) {
        self.0.set(None);
    }

    pub(crate) fn active(&self) -> bool {
        self.0.get().is_some()
    }

    pub(crate) fn geometry(&self, target: Geometry) -> Geometry {
        self.0.get().map_or(target, |slide| slide.shown)
    }

    pub(crate) fn retarget(&self, now: Instant, previous: Option<Geometry>, target: Geometry) {
        let Some(previous) = previous else {
            return self.reset();
        };
        if previous == target {
            return;
        }
        // Retarget from the last displayed frame, even across rapid actions.
        let from = self.geometry(previous);
        self.0.set((from != target).then_some(Slide {
            start: now,
            from,
            target,
            shown: from,
        }));
    }

    pub(super) fn advance(&self, now: Instant, cfg: &LayoutConfig) -> bool {
        let Some(mut slide) = self.0.get() else {
            return false;
        };
        let elapsed = now.saturating_duration_since(slide.start).as_secs_f64() * 1000.;
        let duration = f64::from(cfg.animation_duration_move);
        if !cfg.animations || elapsed >= duration {
            self.reset();
            return false;
        }
        let t = cfg.animation_curve_move.sample(elapsed / duration);
        let interpolate =
            |a: i32, b: i32| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as i32;
        let (a, b) = (slide.from, slide.target);
        slide.shown = Rectangle::new(
            (interpolate(a.loc.x, b.loc.x), interpolate(a.loc.y, b.loc.y)).into(),
            (
                interpolate(a.size.w, b.size.w).max(1),
                interpolate(a.size.h, b.size.h).max(1),
            )
                .into(),
        );
        self.0.set(Some(slide));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MangoConfig;
    use std::time::Duration;

    #[test]
    fn move_retargets_from_presented_position_and_ignores_duplicate_arrangements() {
        let mut config = MangoConfig::default();
        config
            .apply_runtime_option("animation_duration_move", "100")
            .unwrap();
        config
            .apply_runtime_option("animation_curve_move", "linear")
            .unwrap();
        let m = Motion::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let a = Rectangle::new((-200, 50).into(), (200, 400).into());
        let b = Rectangle::new((200, 150).into(), (400, 200).into());
        m.retarget(start, None, a);
        assert!(!m.advance(start, &config.layout));
        m.retarget(start, Some(a), b);
        m.retarget(at(20), Some(b), b);
        assert!(m.advance(at(50), &config.layout));
        assert_eq!(
            m.geometry(b),
            Rectangle::new((0, 100).into(), (300, 300).into())
        );
        m.retarget(at(60), Some(b), a);
        assert_eq!(
            m.geometry(a),
            Rectangle::new((0, 100).into(), (300, 300).into())
        );
        assert!(m.advance(at(110), &config.layout));
        assert_eq!(
            m.geometry(a),
            Rectangle::new((-100, 75).into(), (250, 350).into())
        );
        assert!(!m.advance(at(160), &config.layout));
        assert_eq!(m.geometry(a), a);
        m.retarget(at(170), Some(a), b);
        config.layout.animations = false;
        assert!(!m.advance(at(170), &config.layout));
        assert_eq!(m.geometry(b), b);
        config.layout.animations = true;
        m.retarget(at(170), Some(a), b);
        config.layout.animation_duration_move = 0;
        assert!(!m.advance(at(170), &config.layout));
        assert_eq!(m.geometry(b), b);
    }
}
