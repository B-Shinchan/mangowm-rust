//! Clip rendering in physical pixels. Smithay batches the horizontal damage
//! strips in the same texture draw on both GLES and multi-GPU renderers.
use smithay::{
    backend::renderer::{
        element::{Element, Id, Kind, RenderElement, UnderlyingStorage},
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    utils::{Buffer, Physical, Rectangle, Scale, Transform},
};

type Rect = Rectangle<i32, Physical>;

#[derive(Clone, Copy, Debug)]
pub(super) struct Mask {
    bounds: Rect,
    radius: i32,
    border: i32,
}

impl Mask {
    pub(super) fn new(bounds: Rect, radius: i32, border: i32) -> Self {
        let radius = radius.min(bounds.size.w / 2).min(bounds.size.h / 2).max(0);
        Self {
            bounds,
            radius,
            border,
        }
    }

    // Pixel centers inside the quarter-circle. The remainder of the window
    // is a single rectangular run regardless of the output height.
    fn inset(radius: i32, row: i32) -> i32 {
        if row >= radius {
            return 0;
        }
        let dy = f64::from(radius - row) - 0.5;
        radius - (f64::from(radius).powi(2) - dy * dy).sqrt().round() as i32
    }

    fn clip(&self, damage: &[Rect]) -> Vec<Rect> {
        let mut result = Vec::new();
        let (w, h) = (self.bounds.size.w, self.bounds.size.h);
        let b = self.border;
        let r = self.radius;
        for rect in damage {
            let Some(part) = rect.intersection(self.bounds) else {
                continue;
            };
            let mut y = part.loc.y - self.bounds.loc.y;
            let end = y + part.size.h;
            while y < end {
                let row = y.min(h - 1 - y);
                let inset = Self::inset(r, row);
                let middle = r.max(b);
                let next = if row >= middle {
                    end.min(h - middle)
                } else {
                    y + 1
                };
                let mut span = |left: i32, right: i32| {
                    let x = part.loc.x.max(self.bounds.loc.x + left);
                    let width = (part.loc.x + part.size.w).min(self.bounds.loc.x + right) - x;
                    if width > 0 {
                        result.push(Rect::new(
                            (x, self.bounds.loc.y + y).into(),
                            (width, next - y).into(),
                        ));
                    }
                };
                if b > 0 && row >= b && 2 * b < w {
                    let inner = b + Self::inset((r - b).max(0), row - b);
                    span(inset, inner);
                    span(w - inner, w - inset);
                } else {
                    span(inset, w - inset);
                }
                y = next;
            }
        }
        result
    }
}

fn resized_rect(rect: Rect, source: Rect, target: Rect) -> Rect {
    let axis = |pos, len, origin, extent: i32, dest, size| {
        let map = |p: i32| {
            ((f64::from(p) - f64::from(origin)) * f64::from(size) / f64::from(extent.max(1)))
                .round() as i32
        };
        let start = map(pos);
        (dest + start, (map(pos + len) - start).max(1))
    };
    let (x, w) = axis(
        rect.loc.x,
        rect.size.w,
        source.loc.x,
        source.size.w,
        target.loc.x,
        target.size.w,
    );
    let (y, h) = axis(
        rect.loc.y,
        rect.size.h,
        source.loc.y,
        source.size.h,
        target.loc.y,
        target.size.h,
    );
    Rectangle::new((x, y).into(), (w, h).into())
}

#[derive(Debug)]
pub(crate) struct Rounded<E> {
    element: E,
    mask: Option<Mask>,
    destination: Option<Rect>,
    blur: Option<Box<super::blur::Blur>>,
}

impl<E: Element> Rounded<E> {
    pub(crate) fn plain(element: E) -> Self {
        Self {
            element,
            mask: None,
            blur: None,
            destination: None,
        }
    }
    pub(super) fn clipped(element: E, mut mask: Mask, scale: f64) -> Self {
        mask.bounds.loc -= element.geometry(scale.into()).loc;
        Self {
            element,
            mask: Some(mask),
            blur: None,
            destination: None,
        }
    }

    pub(super) fn backdrop(element: E, mask: Mask, scale: f64, effect: super::blur::Blur) -> Self {
        let mut result = Self::clipped(element, mask, scale);
        result.blur = Some(Box::new(effect));
        result
    }

    // Scale each subsurface about the same window origin. Round both edges
    // independently so adjacent surfaces continue to share their seam.
    pub(super) fn resized(element: E, source: Rect, mut mask: Mask, scale: f64) -> Self {
        let rect = element.geometry(scale.into());
        let destination = resized_rect(rect, source, mask.bounds);
        mask.bounds.loc -= destination.loc;
        Self {
            element,
            mask: Some(mask),
            blur: None,
            destination: Some(destination),
        }
    }

    // Distinguish geometry or radius changes even without a client commit.
    // XOR is reversible so the inner element retains its partial damage history.
    fn translate(&self, commit: CommitCounter) -> CommitCounter {
        let Some(m) = self.mask else { return commit };
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        if let Some(blur) = &self.blur {
            self.element.id().hash(&mut hash);
            blur.params.map(f32::to_bits).hash(&mut hash);
        }
        (
            m.bounds.loc.x,
            m.bounds.loc.y,
            m.bounds.size.w,
            m.bounds.size.h,
            m.radius,
            m.border,
        )
            .hash(&mut hash);
        (commit.distance(Some(0usize.into())).unwrap_or_default() ^ hash.finish() as usize).into()
    }
}

impl<E: Element> Element for Rounded<E> {
    fn id(&self) -> &Id {
        self.blur
            .as_ref()
            .map_or_else(|| self.element.id(), |blur| &blur.id)
    }
    fn current_commit(&self) -> CommitCounter {
        self.translate(self.element.current_commit())
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.element.src()
    }
    fn transform(&self) -> Transform {
        self.element.transform()
    }
    fn geometry(&self, scale: Scale<f64>) -> Rect {
        self.destination
            .unwrap_or_else(|| self.element.geometry(scale))
    }
    fn alpha(&self) -> f32 {
        self.element.alpha()
    }
    fn kind(&self) -> Kind {
        self.element.kind()
    }
    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        if self.blur.is_some() {
            if commit == Some(self.current_commit()) {
                return DamageSet::default();
            }
            // Neighbouring samples can change when the source changes outside
            // the damage rectangle. Cover both the old and new clip.
            return std::iter::once(Rectangle::from_size(self.element.geometry(scale).size))
                .collect();
        }
        if let Some(dst) = self.destination {
            return std::iter::once(Rectangle::from_size(dst.size)).collect();
        }
        self.element
            .damage_since(scale, commit.map(|c| self.translate(c)))
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        if self.destination.is_some() {
            return OpaqueRegions::default();
        }
        let Some(mask) = self.mask else {
            return self.element.opaque_regions(scale);
        };
        if mask.border > 0 {
            return OpaqueRegions::default();
        }
        // Conservative center only. Avoid fragmenting the background into
        // one region per scanline during occlusion tracking.
        let mut center = mask.bounds;
        center.loc.y += mask.radius;
        center.size.h -= 2 * mask.radius;
        let regions: Vec<_> = self
            .element
            .opaque_regions(scale)
            .iter()
            .filter_map(|r| r.intersection(center))
            .collect();
        OpaqueRegions::from_slice(&regions)
    }
}

impl<R: super::blur::BlurRenderer, E: RenderElement<R>> RenderElement<R> for Rounded<E> {
    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rect,
        damage: &[Rect],
        opaque: &[Rect],
    ) -> Result<(), R::Error> {
        if let Some(mask) = self.mask {
            let clipped = mask.clip(damage);
            if clipped.is_empty() {
                return Ok(());
            }
            if let Some(blur) = &self.blur {
                R::set_blur(frame, Some(blur));
                let result = self.element.draw(frame, src, dst, &clipped, opaque);
                R::set_blur(frame, None);
                return result;
            }
            self.element.draw(frame, src, dst, &clipped, opaque)
        } else {
            self.element.draw(frame, src, dst, damage, opaque)
        }
    }

    fn underlying_storage(&self, renderer: &mut R) -> Option<UnderlyingStorage<'_>> {
        if self.mask.is_some() {
            None
        } else {
            self.element.underlying_storage(renderer)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_subsurfaces_keep_shared_edges_when_scaled() {
        let src = Rect::new((-20, 8).into(), (303, 100).into());
        let dst = Rect::new((17, -11).into(), (137, 97).into());
        let left = resized_rect(Rect::new(src.loc, (151, 100).into()), src, dst);
        let right = resized_rect(Rect::new((131, 8).into(), (152, 100).into()), src, dst);
        assert_eq!(left.loc, dst.loc);
        assert_eq!(left.loc.x + left.size.w, right.loc.x);
        assert_eq!(right.loc.x + right.size.w, dst.loc.x + dst.size.w);
        assert_eq!(left.size.h, dst.size.h);
    }

    fn covered(rects: &[Rect], x: i32, y: i32) -> usize {
        rects.iter().filter(|r| r.contains((x, y))).count()
    }

    #[test]
    fn rounded_damage_is_local_symmetric_and_never_overdraws() {
        for (w, h, r) in [
            (1, 1, 14),
            (10, 9, 90),
            (43, 37, 14),
            (60, 32, 0),
            (28, 28, 14),
        ] {
            let bounds = Rect::new((3, 5).into(), (w, h).into());
            let mask = Mask::new(bounds, r, 0);
            let damage = Rect::new((0, 0).into(), (w + 8, h + 12).into());
            let runs = mask.clip(&[damage]);
            for y in 0..h + 12 {
                for x in 0..w + 8 {
                    let dx = (mask.radius - (x - 3).min(w + 2 - x)).max(0);
                    let dy = (mask.radius - (y - 5).min(h + 4 - y)).max(0);
                    let inside = bounds.contains((x, y))
                        && ((2 * dx - 1).max(0).pow(2) + (2 * dy - 1).max(0).pow(2)
                            <= 4 * mask.radius.pow(2));
                    assert_eq!(
                        covered(&runs, x, y),
                        usize::from(inside),
                        "{bounds:?} at {x},{y}"
                    );
                }
            }
        }
    }

    #[test]
    fn rounded_border_and_client_meet_without_gaps_or_overlap() {
        let bounds = Rect::from_size((72, 48).into());
        let outer = Mask::new(bounds, 16, 0).clip(&[bounds]);
        let ring = Mask::new(bounds, 16, 2).clip(&[bounds]);
        let content = Mask::new(Rect::new((2, 2).into(), (68, 44).into()), 14, 0).clip(&[bounds]);
        for y in 0..48 {
            for x in 0..72 {
                assert_eq!(
                    covered(&outer, x, y),
                    covered(&ring, x, y) + covered(&content, x, y)
                );
            }
        }
    }

    #[test]
    fn partial_subsurface_damage_respects_parent_origin() {
        let bounds = Rect::new((-40, -20).into(), (80, 60).into());
        let damage = Rect::new((25, 25).into(), (17, 17).into());
        let runs = Mask::new(bounds, 14, 0).clip(&[damage]);
        assert_eq!(covered(&runs, 25, 25), 1);
        assert_eq!(covered(&runs, 24, 25), 0);
        assert_eq!(covered(&runs, 39, 39), 0);
        assert_eq!(covered(&runs, 40, 30), 0);
    }
}
