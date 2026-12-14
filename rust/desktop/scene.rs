//! Native and nested outputs share the same client stacking and styling.
use super::*;
use crate::common::types::ColorRgba;
use smithay::{
    backend::renderer::element::{
        Kind, Wrap,
        solid::{SolidColorBuffer, SolidColorRenderElement},
    },
    desktop::space::SpaceRenderElements,
};

pub(crate) mod blur;
pub(super) mod focus;
pub(super) mod motion;
pub(crate) mod rounded;

pub(crate) fn opening_alpha(
    cfg: &crate::config::LayoutConfig,
    elapsed: std::time::Duration,
    target: f32,
    suppressed: bool,
) -> (f32, bool) {
    if suppressed || !cfg.animations || !cfg.animation_fade_in || cfg.animation_duration_open == 0 {
        return (target, false);
    }
    let t = elapsed.as_secs_f64() * 1000. / f64::from(cfg.animation_duration_open);
    if t >= 1. {
        return (target, false);
    }
    // C caps the opening opacity at the current focus opacity.
    let progress = cfg.animation_curve_opacity_fade_in.sample(t) as f32;
    (
        blend(cfg.fade_in_begin_opacity, 1., progress).min(target),
        true,
    )
}

fn blend(a: f32, b: f32, t: f32) -> f32 {
    (a + (b - a) * t).clamp(0., 1.)
}
fn tint_between(a: ColorRgba, b: ColorRgba, t: f32) -> ColorRgba {
    ColorRgba::new(
        blend(a.r, b.r, t),
        blend(a.g, b.g, t),
        blend(a.b, b.b, t),
        blend(a.a, b.a, t),
    )
}
use rounded::{Mask, Rounded};
use smithay::backend::renderer::element::{Element, Id};
use smithay::wayland::compositor::{TraversalAction, with_surface_tree_downward};
pub(crate) type SceneElement<R> = Rounded<SpaceRenderElements<R, SolidColorRenderElement>>;

const SHADOW_LAYER_ALPHAS: [f32; 4] = [0.22, 0.18, 0.14, 0.10];
/// Computes up to four nested drop-shadow layer rectangles (innermost-first for Smithay's
/// front-to-back element ordering) with progressively softer alpha falloff.
pub(crate) fn shadow_layer_rects(
    rect: Rectangle<i32, Logical>,
    size: i32,
    blur: i32,
    offset_x: i32,
    offset_y: i32,
    base_color: ColorRgba,
) -> Vec<(Rectangle<i32, Logical>, ColorRgba)> {
    let size = size.max(0);
    let blur = blur.max(0);
    if (size == 0 && blur == 0) || base_color.a <= 0.0 || rect.size.w <= 0 || rect.size.h <= 0 {
        return Vec::new();
    }
    let shifted = Rectangle::new(
        (
            rect.loc.x.saturating_add(offset_x),
            rect.loc.y.saturating_add(offset_y),
        )
            .into(),
        rect.size,
    );
    if blur == 0 {
        let expanded = expand_rect(shifted, size);
        let color = ColorRgba::new(
            base_color.r,
            base_color.g,
            base_color.b,
            (base_color.a * 0.45).clamp(0.0, 1.0),
        );
        return vec![(expanded, color)];
    }

    let mut layers = Vec::with_capacity(SHADOW_LAYER_ALPHAS.len());
    for (idx, weight) in SHADOW_LAYER_ALPHAS.iter().enumerate() {
        let step = ((idx + 1) as i32 * blur) / SHADOW_LAYER_ALPHAS.len() as i32;
        let spread = size.saturating_add(step);
        let expanded = expand_rect(shifted, spread);
        let color = ColorRgba::new(
            base_color.r,
            base_color.g,
            base_color.b,
            (base_color.a * weight).clamp(0.0, 1.0),
        );
        layers.push((expanded, color));
    }
    layers
}

fn expand_rect(rect: Rectangle<i32, Logical>, margin: i32) -> Rectangle<i32, Logical> {
    let m = margin.max(0);
    Rectangle::new(
        (rect.loc.x.saturating_sub(m), rect.loc.y.saturating_sub(m)).into(),
        (
            rect.size.w.saturating_add(m.saturating_mul(2)),
            rect.size.h.saturating_add(m.saturating_mul(2)),
        )
            .into(),
    )
}
fn edges(size: smithay::utils::Size<i32, Logical>, b: i32) -> [Rectangle<i32, Logical>; 4] {
    let (w, h) = (size.w, size.h);
    [
        ((-b, -b), (w + 2 * b, b)),
        ((-b, h), (w + 2 * b, b)),
        ((-b, 0), (b, h)),
        ((w, 0), (b, h)),
    ]
    .map(|(pos, size)| Rectangle::new(pos.into(), size.into()))
}

impl Desktop {
    pub(crate) fn scene<R: blur::BlurRenderer + ImportAll>(
        &self,
        renderer: &mut R,
        output: &Output,
        animating: &mut bool,
    ) -> Vec<SceneElement<R>>
    where
        R::TextureId: Clone + Texture + 'static,
    {
        let mut elements = Vec::new();
        let Some(bounds) = self.space.output_geometry(output) else {
            return elements;
        };
        let scale = output.current_scale().fractional_scale();
        let cfg = &self.config.layout;
        let name = output.name();
        let view = self.view_for(&name);
        let tag = view.first();
        let monocle = self.layout_for(&name, tag) == Layout::Monocle;
        let hide_single_radius = cfg.no_radius_when_single
            && self
                .mapped_windows()
                .filter(|e| {
                    !e.minimized()
                        && e.output_name.as_deref() == Some(name.as_str())
                        && view.intersects(e.tags)
                        && !e.floating
                        && e.presentation == Presentation::Tiled
                })
                .take(2)
                .count()
                == 1;
        let focused = self.focused();
        let now = std::time::Instant::now();
        let visible = self.space.elements().rev().filter_map(|window| {
            if !self.space.element_bbox(window)?.overlaps(bounds) {
                return None;
            }
            let entry = self.windows.iter().find(|e| &e.window == window)?;
            Some((entry, self.space.element_location(window)?, false))
        });
        // Leaving windows have already lost focus and input. Keep only the visual
        // transition on their own output, outside Space and normal hit testing.
        let leaving = self
            .windows
            .iter()
            .filter(|e| {
                e.motion.leaving()
                    && e.mapped
                    && !e.minimized()
                    && e.output_name.as_deref() == Some(name.as_str())
                    && !view.intersects(e.tags)
            })
            .map(|e| (e, e.content_geometry.loc, true));
        let drop_target = self.tile_drop_target();
        for (entry, location, leaving) in visible.chain(leaving) {
            let window = &entry.window;
            let running = entry.motion.advance(now, cfg);
            if leaving && !running {
                continue;
            }
            *animating |= running;
            let geometry = window.geometry();
            let displayed =
                if let Some(drag) = self.drag.filter(|d| d.from_tile && d.id == entry.id) {
                    let source = self
                        .space
                        .outputs()
                        .find(|o| entry.output_name.as_ref() == Some(&o.name()))
                        .and_then(|o| self.space.output_geometry(o))
                        .unwrap_or(bounds);
                    drop_target::card(drag.geometry, source, self.pointer_location())
                } else {
                    entry
                        .motion
                        .geometry(Rectangle::new(location, geometry.size))
                };
            let origin = displayed.loc - bounds.loc;
            let resizing = displayed.size != geometry.size;
            let active = focused == Some(window);
            let (weight, running) = if entry.no_animation {
                (f32::from(active), false)
            } else {
                focus::Transition::update(&entry.focus_transition, now, active, cfg)
            };
            *animating |= running;
            let alpha = blend(
                entry.unfocused_opacity.unwrap_or(cfg.unfocused_opacity),
                entry.focused_opacity.unwrap_or(cfg.focused_opacity),
                weight,
            );
            let alpha = if let Some(start) = entry.opening.get() {
                let (opacity, pending) = opening_alpha(
                    cfg,
                    now.saturating_duration_since(start),
                    alpha,
                    entry.no_animation || entry.no_fade_in,
                );
                if !pending {
                    entry.opening.set(None);
                }
                *animating |= pending;
                opacity
            } else {
                alpha
            };
            let mut solids = entry.effects.borrow_mut();
            let solid =
                |buf: &mut SolidColorBuffer, rect: Rectangle<i32, Logical>, color: ColorRgba| {
                    buf.update(rect.size, color.to_premultiplied());
                    SpaceRenderElements::<R, SolidColorRenderElement>::Element(Wrap::from(
                        SolidColorRenderElement::from_buffer(
                            buf,
                            (rect.loc + origin).to_physical_precise_round(scale),
                            scale,
                            1.,
                            Kind::Unspecified,
                        ),
                    ))
                };
            if let Some(target) = drop_target.filter(|target| target.id == entry.id) {
                let zone = Rectangle::new(target.zone.loc - bounds.loc - origin, target.zone.size);
                elements.insert(
                    0,
                    Rounded::plain(solid(&mut solids[9], zone, cfg.drop_color)),
                );
            }
            let radius = if entry.presentation == Presentation::Fullscreen
                || entry.no_radius
                || (hide_single_radius
                    && !entry.floating
                    && entry.presentation == Presentation::Tiled)
                || (cfg.monocle_no_radius && monocle && !entry.floating)
            {
                0
            } else {
                cfg.border_radius
            };
            let rect = Rectangle::new(origin, displayed.size);
            let mask = Mask::new(
                rect.to_physical_precise_round(scale),
                (radius as f64 * scale).round() as i32,
                0,
            );
            let clip = |element| {
                if radius > 0 {
                    Rounded::clipped(element, mask, scale)
                } else {
                    Rounded::plain(element)
                }
            };
            if cfg.dim_enable {
                let tint = tint_between(cfg.dim_unfocused_color, cfg.dim_focused_color, weight);
                if tint.a > 0. {
                    elements.push(clip(solid(
                        &mut solids[4],
                        Rectangle::from_size(displayed.size),
                        tint,
                    )));
                }
            }
            let surfaces: Vec<WaylandSurfaceRenderElement<R>> = window.render_elements(
                renderer,
                (origin - geometry.loc).to_physical_precise_round(scale),
                scale.into(),
                alpha,
            );
            // Popup trees have their own geometry and must extend past the parent.
            let mut tree = Vec::new();
            if (radius > 0 || resizing)
                && let Some(root) =
                    KeyboardFocus::from_window(window).and_then(|focus| focus.surface())
            {
                with_surface_tree_downward(
                    &root,
                    (),
                    |_, _, _| TraversalAction::DoChildren(()),
                    |surface, _, _| {
                        tree.push(Id::from_wayland_resource(surface));
                    },
                    |_, _, _| true,
                );
            }
            let mut needs_blur = cfg.blur
                && cfg.blur_optimized
                && cfg.blur_params_radius > 0
                && !entry.no_blur
                && alpha > 0.;
            for surface in surfaces {
                // Avoid re-importing the wallpaper or running a shader behind
                // a completely opaque client, including during a resize.
                if needs_blur && alpha >= 1. {
                    let at = surface.geometry(scale.into()).loc;
                    let client =
                        Rectangle::new(origin, geometry.size).to_physical_precise_round(scale);
                    let local = Rectangle::new(client.loc - at, client.size);
                    if surface
                        .opaque_regions(scale.into())
                        .iter()
                        .any(|r| r.contains_rect(local))
                    {
                        needs_blur = false;
                    }
                }
                let is_client = tree.contains(surface.id());
                let element = SpaceRenderElements::Surface(surface);
                elements.push(if is_client && resizing {
                    let src =
                        Rectangle::new(origin, geometry.size).to_physical_precise_round(scale);
                    Rounded::resized(element, src, mask, scale)
                } else if is_client {
                    clip(element)
                } else {
                    Rounded::plain(element)
                });
            }
            if entry.border_width > 0 {
                let color = if entry.urgent {
                    cfg.urgent_color
                } else if active && entry.scratchpad.is_some() {
                    cfg.scratchpad_color
                } else if active && entry.global {
                    cfg.global_color
                } else if active && entry.overlay {
                    cfg.overlay_color
                } else if active && entry.presentation == Presentation::Maximized {
                    cfg.maximized_screen_color
                } else {
                    tint_between(cfg.border_color, cfg.focus_color, weight)
                };
                if radius > 0 {
                    let outer =
                        expand_rect(Rectangle::from_size(displayed.size), entry.border_width);
                    let border = solid(&mut solids[0], outer, color);
                    let mask = Mask::new(
                        border.geometry(scale.into()),
                        ((radius + entry.border_width) as f64 * scale).round() as i32,
                        (entry.border_width as f64 * scale).round().max(1.0) as i32,
                    );
                    elements.push(Rounded::clipped(border, mask, scale));
                } else {
                    for (rect, buf) in edges(displayed.size, entry.border_width)
                        .into_iter()
                        .zip(solids.iter_mut())
                    {
                        elements.push(Rounded::plain(solid(buf, rect, color)));
                    }
                }
            }
            if needs_blur
                && let Some(background) = self.layers.wallpaper(renderer, output, bounds.loc)
                && let Some(program) = self.blur_cache.program(renderer.gles())
            {
                let size = background.geometry(scale.into()).size;
                let radius = cfg.blur_params_radius as f32 * scale as f32 / 2.;
                let effect = blur::Blur {
                    id: entry.blur_id.clone(),
                    program,
                    params: [
                        radius / size.w.max(1) as f32,
                        radius / size.h.max(1) as f32,
                        cfg.blur_params_brightness,
                        cfg.blur_params_contrast,
                        cfg.blur_params_saturation,
                        cfg.blur_params_noise,
                    ],
                };
                elements.push(Rounded::backdrop(
                    SpaceRenderElements::Surface(background),
                    mask,
                    scale,
                    effect,
                ));
            }
            if cfg.shadows
                && !entry.no_shadow
                && entry.presentation != Presentation::Fullscreen
                && (!cfg.shadow_only_floating || entry.floating)
            {
                for ((rect, color), buf) in shadow_layer_rects(
                    Rectangle::from_size(displayed.size),
                    cfg.shadows_size,
                    cfg.shadows_blur,
                    cfg.shadows_position_x,
                    cfg.shadows_position_y,
                    cfg.shadows_color,
                )
                .into_iter()
                .zip(&mut solids[5..])
                {
                    elements.push(Rounded::plain(solid(buf, rect, color)));
                }
            }
        }
        elements
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shadow_layers_expand_monotonically_with_decreasing_alpha() {
        let rect = Rectangle::new((50, 50).into(), (400, 300).into());
        let base = ColorRgba::from_u32_rgba(0x0000_00ff);
        let layers = shadow_layer_rects(rect, 10, 16, 4, 6, base);

        assert_eq!(layers.len(), 4);
        assert_eq!(
            layers[0].0,
            Rectangle::new((40, 42).into(), (428, 328).into())
        );
        assert_eq!(
            layers[3].0,
            Rectangle::new((28, 30).into(), (452, 352).into())
        );
        for pair in layers.windows(2) {
            assert!(pair[1].0.size.w > pair[0].0.size.w);
            assert!(pair[1].0.size.h > pair[0].0.size.h);
            assert!(pair[1].1.a < pair[0].1.a);
        }
    }

    #[test]
    fn shadow_layers_collapse_cleanly_when_blur_or_size_is_zero() {
        let rect = Rectangle::new((0, 0).into(), (200, 100).into());
        let base = ColorRgba::from_u32_rgba(0x1122_33ff);

        assert!(shadow_layer_rects(rect, 0, 0, 0, 0, base).is_empty());
        let crisp = shadow_layer_rects(rect, 8, 0, 2, 3, base);
        assert_eq!(crisp.len(), 1);
        assert_eq!(
            crisp[0].0,
            Rectangle::new((-6, -5).into(), (216, 116).into())
        );
        assert!((crisp[0].1.a - 0.45).abs() < 1e-4);
    }

    #[test]
    fn visual_settings_round_trip_and_invalid_values_preserve_previous_state() {
        let mut cfg = MangoConfig::default();
        cfg.apply_runtime_option("focused_opacity", "0.8").unwrap();
        cfg.apply_runtime_option("unfocused_opacity", "0.4")
            .unwrap();
        cfg.apply_runtime_option("border_px", "6").unwrap();
        cfg.apply_runtime_option("focus_color", "0x66ccffff")
            .unwrap();
        cfg.apply_runtime_option("dim_enable", "1").unwrap();
        assert_eq!(cfg.layout.focused_opacity, 0.8);
        assert_eq!(cfg.layout.unfocused_opacity, 0.4);
        assert_eq!(cfg.layout.focus_color.to_u32_rgba(), 0x66ccffff);
        assert_eq!(cfg.layout.border_px, 6);
        assert!(cfg.layout.dim_enable);
        let before = cfg.layout.clone();
        for (key, val) in [
            ("border_px", "-1"),
            ("focused_opacity", "NaN"),
            ("dim_unfocused_color", "invalid"),
        ] {
            assert!(cfg.apply_runtime_option(key, val).is_err());
            assert_eq!(cfg.layout, before);
        }
    }
    #[test]
    fn fade_is_capped_by_focus_and_never_restarts_after_expiry() {
        let mut cfg = crate::config::MangoConfig::default();
        cfg.apply_runtime_option("animation_curve_opacity_fade_in", "linear")
            .unwrap();
        let sample = |ms, target, skip| {
            super::opening_alpha(
                &cfg.layout,
                std::time::Duration::from_millis(ms),
                target,
                skip,
            )
        };
        assert_eq!(sample(0, 1., false), (0.5, true));
        assert_eq!(sample(200, 1., false), (0.75, true));
        assert_eq!(sample(200, 0.3, false), (0.3, true));
        assert_eq!(sample(200, 1., true), (1., false));
        assert_eq!(sample(401, 1., false), (1., false));
    }

    #[test]
    fn border_edges_cover_only_the_outer_ring() {
        let rects = edges((400, 200).into(), 4);
        let client = Rectangle::from_size((400, 200).into());
        for (i, r) in rects.iter().enumerate() {
            assert!(r.intersection(client).is_none());
            assert!(
                rects[..i]
                    .iter()
                    .all(|other| r.intersection(*other).is_none())
            );
        }
        assert_eq!(
            rects.iter().map(|r| r.size.w * r.size.h).sum::<i32>(),
            408 * 208 - 400 * 200
        );
    }
}
