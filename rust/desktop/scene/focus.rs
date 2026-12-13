use crate::config::LayoutConfig;
use std::{cell::Cell, time::Instant};

#[derive(Clone, Copy)]
pub(crate) struct Transition {
    start: Instant,
    from: f32,
    active: bool,
}

impl Transition {
    fn sample(self, now: Instant, cfg: &LayoutConfig) -> (f32, bool) {
        let target = f32::from(self.active);
        if !cfg.animations || cfg.animation_duration_focus == 0 || self.from == target {
            return (target, false);
        }
        let t = now.saturating_duration_since(self.start).as_secs_f64() * 1000.
            / f64::from(cfg.animation_duration_focus);
        if t >= 1. {
            return (target, false);
        }
        let progress = cfg.animation_curve_focus.sample(t) as f32;
        (self.from + (target - self.from) * progress, true)
    }

    pub(super) fn update(
        state: &Cell<Option<Self>>,
        now: Instant,
        active: bool,
        cfg: &LayoutConfig,
    ) -> (f32, bool) {
        let target = f32::from(active);
        let mut current = state.get().unwrap_or(Self {
            start: now,
            from: target,
            active,
        });
        if active != current.active {
            // Reverse a running transition from its current value, without a jump.
            current = Self {
                start: now,
                from: current.sample(now, cfg).0,
                active,
            };
        }
        let (value, running) = current.sample(now, cfg);
        if !running {
            current.from = target;
        }
        state.set(Some(current));
        (value, running)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MangoConfig;
    use std::time::Duration;

    #[test]
    fn focus_reverses_continuously_and_stops() {
        let mut config = MangoConfig::default();
        config
            .apply_runtime_option("animation_duration_focus", "100")
            .unwrap();
        config
            .apply_runtime_option("animation_curve_focus", "linear")
            .unwrap();
        let start = Instant::now();
        let state = Cell::default();
        let sample = |ms, active| {
            Transition::update(
                &state,
                start + Duration::from_millis(ms),
                active,
                &config.layout,
            )
        };
        assert_eq!(sample(0, false), (0., false));
        assert_eq!(sample(1, true), (0., true));
        assert_eq!(sample(51, true), (0.5, true));
        assert_eq!(sample(51, false), (0.5, true));
        assert_eq!(sample(101, false), (0.25, true));
        assert_eq!(sample(151, false), (0., false));
        assert_eq!(sample(152, true), (0., true));
        config.apply_runtime_option("animations", "0").unwrap();
        assert_eq!(
            Transition::update(
                &state,
                start + Duration::from_millis(153),
                true,
                &config.layout
            ),
            (1., false)
        );
    }

    #[test]
    fn timing_changes_validate_before_mutation() {
        let mut config = MangoConfig::default();
        assert_eq!(config.layout.animation_duration_focus, 0);
        config
            .apply_runtime_option("animation_curve_focus", "0,0,1,1")
            .unwrap();
        let curve = config.layout.animation_curve_focus;
        assert!((curve.sample(0.3) - 0.3).abs() < 1e-6);
        for bad in ["0,1,2", "0,1,NaN,1", "0,1,1,1,1", "unknown"] {
            assert!(
                config
                    .apply_runtime_option("animation_curve_focus", bad)
                    .is_err()
            );
            assert_eq!(config.layout.animation_curve_focus, curve);
        }
        for bad in ["-1", "50001"] {
            assert!(
                config
                    .apply_runtime_option("animation_duration_focus", bad)
                    .is_err()
            );
        }
    }
}
