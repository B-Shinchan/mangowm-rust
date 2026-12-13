//! Timing functions from src/animation/common.c. Input is elapsed time / duration.
use super::{AnimationCurve, AnimationEasing};
use std::f64::consts::{PI, TAU};

fn bezier([x1, y1, x2, y2]: [f64; 4], t: f64) -> f64 {
    let cubic = |s: f64, p: f64, q: f64| {
        let u = 1. - s;
        3. * u * u * s * p + 3. * u * s * s * q + s * s * s
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if cubic(mid, x1, x2) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    cubic((lo + hi) * 0.5, y1, y2)
}

fn bounce(mut t: f64) -> f64 {
    let d = 2.75;
    let base = if t < 1. / d {
        0.
    } else if t < 2. / d {
        t -= 1.5 / d;
        0.75
    } else if t < 2.5 / d {
        t -= 2.25 / d;
        0.9375
    } else {
        t -= 2.625 / d;
        0.984375
    };
    7.5625 * t * t + base
}

fn back(t: f64, c: f64) -> f64 {
    t * t * ((c + 1.) * t - c)
}
fn elastic(t: f64, period: f64) -> f64 {
    -(10. * t - 10.).exp2() * ((10. * t - 10. - period / 4.) * TAU / period).sin()
}
impl AnimationCurve {
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        if let Some(e) = AnimationEasing::from_name(raw) {
            return Some(Self::Named(e));
        }
        let mut parts = raw.split(',');
        let mut points = [0.; 4];
        for point in &mut points {
            *point = parts
                .next()?
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())?;
        }
        parts.next().is_none().then_some(Self::Bezier(points))
    }

    pub(crate) fn sample(self, t: f64) -> f64 {
        use AnimationEasing::*;
        if t <= 0. {
            return 0.;
        }
        if t >= 1. {
            return 1.;
        }
        let name = match self {
            Self::Bezier(points) => return bezier(points, t),
            Self::Named(name) => name,
        };
        // All symmetric curves are reflected around the halfway point.
        let both = |f: fn(f64) -> f64| {
            if t < 0.5 {
                0.5 * f(t * 2.)
            } else {
                1. - 0.5 * f(2. - 2. * t)
            }
        };
        let circ = |x: f64| 1. - (1. - x * x).sqrt();
        match name {
            Linear => t,
            Snappy => bezier([0.05, 0.9, 0.1, 1.05], t),
            EaseInSine => 1. - (t * PI / 2.).cos(),
            EaseOutSine => (t * PI / 2.).sin(),
            EaseInOutSine => (1. - (PI * t).cos()) / 2.,
            EaseInQuad => t * t,
            EaseOutQuad => 1. - (1. - t).powi(2),
            EaseInOutQuad => both(|x| x * x),
            EaseInCubic => t.powi(3),
            EaseOutCubic => 1. - (1. - t).powi(3),
            EaseInOutCubic => both(|x| x.powi(3)),
            EaseInQuart => t.powi(4),
            EaseOutQuart => 1. - (1. - t).powi(4),
            EaseInOutQuart => both(|x| x.powi(4)),
            EaseInQuint => t.powi(5),
            EaseOutQuint => 1. - (1. - t).powi(5),
            EaseInOutQuint => both(|x| x.powi(5)),
            EaseInExpo => (10. * t - 10.).exp2(),
            EaseOutExpo => 1. - (-10. * t).exp2(),
            EaseInOutExpo => both(|x| (10. * x - 10.).exp2()),
            EaseInCirc => circ(t),
            EaseOutCirc => 1. - circ(1. - t),
            EaseInOutCirc => both(|x| 1. - (1. - x * x).sqrt()),
            EaseInBack => back(t, 1.70158),
            EaseOutBack => 1. - back(1. - t, 1.70158),
            EaseInOutBack => both(|x| back(x, 1.70158 * 1.525 + 1.)),
            EaseInElastic => elastic(t, 3.),
            EaseOutElastic => 1. - elastic(1. - t, 3.),
            EaseInOutElastic => both(|x| elastic(x, 4.5)),
            EaseInBounce => 1. - bounce(1. - t),
            EaseOutBounce => bounce(t),
            EaseInOutBounce => both(|x| 1. - bounce(1. - x)),
        }
    }
}
