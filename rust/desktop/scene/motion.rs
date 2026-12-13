//! Tiled placement changes are committed immediately. Animate the scene
//! rectangle so clients receive one configure and navigation uses final geometry.
use crate::config::{LayoutConfig, preset::AnimationEffectType as Effect};
use smithay::utils::{Logical, Rectangle};
use std::{cell::Cell, time::Instant};

type Geometry = Rectangle<i32, Logical>;

#[derive(Clone, Copy)]
enum Kind {
    Open,
    Move,
    TagIn,
    TagOut,
}

#[derive(Clone, Copy)]
struct Slide {
    kind: Kind,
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

    pub(crate) fn open(
        &self,
        now: Instant,
        effect: Effect,
        target: Geometry,
        work: Geometry,
        output: Geometry,
        ratio: f32,
    ) {
        let mut from = target;
        match effect {
            Effect::Slide => {
                // Mango chooses the nearest usable edge, with vertical ties.
                // The starting rectangle is outside the full monitor, including panels.
                let center = target.loc - work.loc;
                let x = center.x + target.size.w / 2;
                let y = center.y + target.size.h / 2;
                let right = work.size.w - x;
                let bottom = work.size.h - y;
                if x.min(right) < y.min(bottom) {
                    from.loc.x = output.loc.x
                        + if x <= right {
                            -target.size.w
                        } else {
                            output.size.w
                        };
                } else {
                    from.loc.y = output.loc.y
                        + if y <= bottom {
                            -target.size.h
                        } else {
                            output.size.h
                        };
                }
            }
            Effect::Zoom => {
                from.size.w = ((target.size.w as f32 * ratio) as i32).max(1);
                from.size.h = ((target.size.h as f32 * ratio) as i32).max(1);
                from.loc.x += (target.size.w - from.size.w) / 2;
                from.loc.y += (target.size.h - from.size.h) / 2;
            }
            _ => {}
        }
        self.0.set((from != target).then_some(Slide {
            kind: Kind::Open,
            start: now,
            from,
            target,
            shown: from,
        }));
    }

    pub(crate) fn leaving(&self) -> bool {
        self.0.get().is_some_and(|s| matches!(s.kind, Kind::TagOut))
    }

    // Match set_tagin_animation and set_tagout_animation including partially
    // off-screen windows. A reversal starts at the last frame that was drawn.
    pub(crate) fn tag(
        &self,
        now: Instant,
        rect: Geometry,
        bounds: Geometry,
        forward: bool,
        entering: bool,
        vertical: bool,
    ) {
        let mut outside = rect;
        let offset = |pos: i32, length: i32, origin: i32, span: i32| {
            if forward == entering {
                pos.max(origin).saturating_add(span)
            } else {
                pos.saturating_sub(span).min(origin.saturating_sub(length))
            }
        };
        if vertical {
            outside.loc.y = offset(rect.loc.y, rect.size.h, bounds.loc.y, bounds.size.h);
        } else {
            outside.loc.x = offset(rect.loc.x, rect.size.w, bounds.loc.x, bounds.size.w);
        }
        let from = self.geometry(if entering { outside } else { rect });
        let target = if entering { rect } else { outside };
        self.0.set((from != target).then_some(Slide {
            kind: if entering { Kind::TagIn } else { Kind::TagOut },
            start: now,
            from,
            target,
            shown: from,
        }));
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
            kind: Kind::Move,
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
        let (duration, curve) = match slide.kind {
            Kind::Open => (cfg.animation_duration_open, cfg.animation_curve_open),
            Kind::Move => (cfg.animation_duration_move, cfg.animation_curve_move),
            Kind::TagIn | Kind::TagOut => (cfg.animation_duration_tag, cfg.animation_curve_tag),
        };
        let duration = f64::from(duration);
        if !cfg.animations || elapsed >= duration {
            self.reset();
            return false;
        }
        let t = curve.sample(elapsed / duration);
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
    fn tag_slide_uses_output_origin_selected_axis_and_presented_reversal() {
        let mut config = MangoConfig::default();
        for (k, v) in [
            ("animation_duration_tag", "200"),
            ("animation_curve_tag", "linear"),
            ("tag_animation_direction", "0"),
        ] {
            config.apply_runtime_option(k, v).unwrap();
        }
        let cfg = &config.layout;
        assert!(cfg.tag_animation_vertical);
        let output = Geometry::new((-1200, 50).into(), (1200, 900).into());
        let rect = Geometry::new((-1300, 80).into(), (300, 400).into());
        let m = Motion::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        m.tag(start, rect, output, true, false, cfg.tag_animation_vertical);
        assert!(m.leaving() && m.advance(at(100), cfg));
        let halfway = m.geometry(rect);
        assert_eq!((halfway.loc.x, halfway.loc.y), (-1300, -370));
        m.tag(at(100), rect, output, false, true, true);
        assert!(!m.leaving());
        assert_eq!(m.geometry(rect), halfway);
        assert!(!m.advance(at(300), cfg));
        assert_eq!(m.geometry(rect), rect);
        m.tag(at(300), rect, output, true, true, false);
        assert_eq!(m.geometry(rect).loc.x, 0);
        m.reset();
        m.tag(at(300), rect, output, false, true, false);
        assert_eq!(m.geometry(rect).loc.x, -2500);
    }

    #[test]
    fn open_uses_work_area_for_direction_and_output_for_origin() {
        let now = Instant::now();
        let m = Motion::default();
        let output = Geometry::new((-1200, 50).into(), (1200, 900).into());
        let work = Geometry::new((-1200, 100).into(), (1200, 850).into());
        for (x, y, ox, oy) in [
            (-1190, 400, -1400, 400),
            (-210, 400, 0, 400),
            (-700, 110, -700, -50),
            (-700, 840, -700, 950),
        ] {
            let target = Geometry::new((x, y).into(), (200, 100).into());
            m.open(now, Effect::Slide, target, work, output, 0.4);
            assert_eq!(m.geometry(target).loc, (ox, oy).into());
        }
    }

    #[test]
    fn zoom_keeps_center_and_uses_its_own_curve_and_duration() {
        let mut config = MangoConfig::default();
        config
            .apply_runtime_option("animation_type_open", "zoom")
            .unwrap();
        config
            .apply_runtime_option("animation_curve_open", "linear")
            .unwrap();
        config
            .apply_runtime_option("animation_duration_open", "200")
            .unwrap();
        config
            .apply_runtime_option("zoom_initial_ratio", "0.4")
            .unwrap();
        config
            .apply_runtime_option("animation_duration_move", "0")
            .unwrap();
        let now = Instant::now();
        let m = Motion::default();
        let target = Geometry::new((20, 40).into(), (400, 200).into());
        m.open(
            now,
            config.layout.animation_type_open,
            target,
            target,
            target,
            config.layout.zoom_initial_ratio,
        );
        assert_eq!(
            m.geometry(target),
            Geometry::new((140, 100).into(), (160, 80).into())
        );
        assert!(m.advance(now + Duration::from_millis(100), &config.layout));
        assert_eq!(
            m.geometry(target),
            Geometry::new((80, 70).into(), (280, 140).into())
        );
        assert!(!m.advance(now + Duration::from_millis(200), &config.layout));
        for effect in [Effect::Fade, Effect::None] {
            m.open(now, effect, target, target, target, 0.4);
            assert!(!m.active());
        }
    }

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
