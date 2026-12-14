use smithay::{
    desktop::Window,
    utils::{Logical, Point, Rectangle},
};

use super::{Desktop, fullscreen_location, scroller_orientation};
use crate::{
    layout::{Layout, compute_effective_area, dwindle::DwindleTree, scroll::ScrollerState},
    window_state::{DragOperation, Presentation, constrain_floating_location},
};

// Layout slots are outer rectangles. Reserve the effective border before
// configuring the client, keeping at least one content pixel on either axis.
fn inset_slot(slot: Rectangle<i32, Logical>, requested: i32) -> (Rectangle<i32, Logical>, i32) {
    let border = requested
        .max(0)
        .min((slot.size.w.min(slot.size.h).max(1) - 1) / 2);
    let content = Rectangle::new(
        slot.loc + Point::from((border, border)),
        (
            (slot.size.w.max(1) - 2 * border),
            (slot.size.h.max(1) - 2 * border),
        )
            .into(),
    );
    (content, border)
}

impl Desktop {
    pub(super) fn arrange_windows(&mut self, keep_panel_focus: bool) {
        let now = std::time::Instant::now();
        let layers = &mut self.layers;
        let mapped_outputs: Vec<_> = self
            .space
            .outputs()
            .filter_map(|output| {
                self.space.output_geometry(output).map(|bounds| {
                    (
                        output.name(),
                        bounds,
                        layers.arrange(output, bounds),
                        output.current_scale().fractional_scale(),
                    )
                })
            })
            .collect();
        let Some(first_output) = mapped_outputs.first().map(|(name, _, _, _)| name.clone()) else {
            self.apply_seat_focus(None, false);
            return;
        };

        for entry in &mut self.windows {
            if entry.output_name.is_none() {
                entry.output_name = Some(first_output.clone());
            }
        }

        let active_name = self.active_output_name().unwrap_or(first_output);
        let cursor = self.pointer_location();
        let mut active_focus: Option<Window> = None;

        for (out_name, output_bounds, bounds, scale) in mapped_outputs {
            // Upstream copies the current mask on arrange, so unpinning
            // leaves a global window on the tags where it was last seen.
            let current = self.view_for(&out_name);
            for entry in &mut self.windows {
                if (entry.global || entry.unmanaged_global)
                    && !entry.minimized()
                    && entry.output_name.as_deref() == Some(&out_name)
                {
                    entry.tags = current;
                }
            }
            self.apply_tag_gather(&out_name);
            let (
                view,
                tag_index,
                layout,
                mcount,
                mfact,
                scroll_defaults,
                gaps,
                enable_gaps,
                state_focus,
                state_prev_focus,
            ) = {
                let state = self.state_for_name(Some(&out_name));
                let idx = state.view.first();
                (
                    state.view,
                    idx,
                    state.layouts[idx],
                    state.master_counts[idx],
                    state.master_factors[idx],
                    state.scroller_defaults[idx],
                    state.gaps,
                    state.enable_gaps,
                    state.focus_by_tag[idx].clone(),
                    state.prev_focus_by_tag[idx].clone(),
                )
            };

            let old_view = self
                .output_states
                .state_for_mut(Some(&out_name))
                .arranged_view
                .replace(view);
            let cfg = &self.config.layout;
            let switch = old_view.filter(|old| {
                old.first() != view.first()
                    && cfg.animations
                    && cfg.animation_duration_tag > 0
                    && self.drag.is_none()
            });
            for entry in self.windows.iter().filter(|entry| {
                entry.output_name.as_deref() == Some(out_name.as_str())
                    && (!entry.mapped || entry.minimized() || !view.intersects(entry.tags))
            }) {
                let window = &entry.window;
                if let Some(loc) = self.space.element_location(window) {
                    let rect = Rectangle::new(loc, entry.content_geometry.size);
                    if let Some(old) = switch
                        && entry.mapped
                        && !entry.minimized()
                        && !entry.no_animation
                        && old.intersects(entry.tags)
                        && output_bounds.overlaps(rect)
                    {
                        entry.motion.tag(
                            now,
                            rect,
                            output_bounds,
                            view.first() > old.first(),
                            false,
                            cfg.tag_animation_vertical,
                        );
                    } else {
                        entry.motion.reset();
                    }
                    window.set_activated(false);
                    if let Some(toplevel) = window.toplevel() {
                        toplevel.send_pending_configure();
                    }
                    self.space.unmap_elem(window);
                } else if !entry.mapped
                    || entry.minimized()
                    || old_view != Some(view)
                    || !cfg.animations
                {
                    entry.motion.reset();
                }
            }

            let visible_entries: Vec<_> = self
                .windows
                .iter()
                .filter(|entry| {
                    entry.mapped
                        && !entry.minimized()
                        && entry.output_name.as_deref() == Some(out_name.as_str())
                        && view.intersects(entry.tags)
                })
                .map(|entry| {
                    let local_rect = Rectangle::new(
                        entry.tiled_geometry.loc - bounds.loc,
                        entry.tiled_geometry.size,
                    );
                    (
                        entry.id,
                        entry.window.clone(),
                        local_rect,
                        entry.presentation,
                        entry.floating,
                    )
                })
                .collect();
            let visible: Vec<_> = visible_entries
                .iter()
                .map(|(_, window, _, _, _)| window.clone())
                .collect();

            let mut layout_config = self.config.layout.clone();
            layout_config.default_master_count = mcount;
            layout_config.default_master_factor = mfact;
            let (gappoh, gappov, gappih, gappiv) = if enable_gaps { gaps } else { (0, 0, 0, 0) };
            layout_config.gap_outer_horizontal = gappoh;
            layout_config.gap_outer_vertical = gappov;
            layout_config.gap_inner_horizontal = gappih;
            layout_config.gap_inner_vertical = gappiv;

            let has_stateful_layout =
                layout == Layout::Dwindle || scroller_orientation(layout).is_some();
            let tiled_entries: Vec<_> = visible_entries
                .iter()
                .filter(|(_, _, _, presentation, floating)| {
                    !*floating && (has_stateful_layout || *presentation == Presentation::Tiled)
                })
                .collect();
            let vis_pairs: Vec<(u64, Rectangle<i32, Logical>)> = tiled_entries
                .iter()
                .map(|&&(id, _, rect, _, _)| (id, rect))
                .collect();
            let focus_id = state_focus.as_ref().and_then(|win| {
                tiled_entries
                    .iter()
                    .find(|(_, window, _, _, _)| window == win)
                    .map(|(id, _, _, _, _)| *id)
            });
            let prev_id = state_prev_focus.as_ref().and_then(|win| {
                visible_entries
                    .iter()
                    .find(|(_, window, _, _, _)| window == win)
                    .map(|(id, _, _, _, _)| *id)
            });

            let assigned_rects: Vec<(u64, Rectangle<i32, Logical>)> = if layout == Layout::Dwindle {
                let eff = compute_effective_area(
                    bounds.size,
                    tiled_entries.len(),
                    &layout_config,
                    layout,
                );
                let local_cursor = Point::from((
                    cursor.x - f64::from(bounds.loc.x),
                    cursor.y - f64::from(bounds.loc.y),
                ));
                let tree = self
                    .output_states
                    .state_for_mut(Some(&out_name))
                    .dwindle_trees[tag_index]
                    .get_or_insert_with(DwindleTree::new);
                tree.sync_and_arrange(
                    eff.area,
                    eff.inner_main,
                    eff.inner_cross,
                    &vis_pairs,
                    focus_id,
                    prev_id,
                    local_cursor,
                    &layout_config,
                )
            } else if let Some(axis) = scroller_orientation(layout) {
                let local_bounds = Rectangle::new((0, 0).into(), bounds.size);
                let scroller = self
                    .output_states
                    .state_for_mut(Some(&out_name))
                    .scroller_states[tag_index]
                    .get_or_insert_with(ScrollerState::new);
                scroller.sync_and_arrange(
                    axis,
                    local_bounds,
                    local_bounds,
                    &vis_pairs,
                    focus_id,
                    prev_id,
                    &layout_config,
                    scroll_defaults,
                )
            } else {
                let ratios =
                    &mut self.output_states.state_for_mut(Some(&out_name)).ratios[tag_index];
                if let Some(ratios) = ratios {
                    ratios.sync_grid(layout, &vis_pairs);
                }
                tiled_entries
                    .iter()
                    .map(|(id, _, _, _, _)| *id)
                    .zip(layout.arrange_weighted(
                        bounds.size,
                        tiled_entries.len(),
                        &layout_config,
                        ratios.as_deref(),
                        &vis_pairs,
                    ))
                    .collect()
            };

            for (id, tile) in assigned_rects {
                if let Some(entry) = self.windows.iter_mut().find(|entry| entry.id == id) {
                    entry.tiled_geometry = Rectangle::new(tile.loc + bounds.loc, tile.size);
                }
            }
            let borders = self.output_states.render_borders_for(&out_name, tag_index)
                && !(layout_config.no_border_when_single && visible.len() == 1);
            let tiled_borders = !(layout_config.no_border_when_single && tiled_entries.len() == 1
                || layout_config.monocle_no_border && layout == Layout::Monocle);
            for entry in self
                .windows
                .iter_mut()
                .filter(|entry| visible.contains(&entry.window))
            {
                let previous = self
                    .space
                    .element_location(&entry.window)
                    .map(|loc| Rectangle::new(loc, entry.content_geometry.size));
                entry.geometry = entry
                    .presentation
                    .geometry(output_bounds, bounds, layout, &layout_config)
                    .unwrap_or_else(|| {
                        entry.float_geometry.filter(|_| entry.floating).map_or(
                            entry.tiled_geometry,
                            |geometry| {
                                if self.drag.is_some_and(|drag| {
                                    drag.id == entry.id
                                        && matches!(drag.operation, DragOperation::Move)
                                }) {
                                    geometry
                                } else {
                                    constrain_floating_location(geometry, bounds)
                                }
                            },
                        )
                    });
                if entry.floating && entry.presentation == Presentation::Tiled {
                    entry.float_geometry = Some(entry.geometry);
                }
                entry
                    .window
                    .override_z_index(match (entry.presentation, entry.floating) {
                        _ if entry.overlay => 4,
                        (Presentation::Fullscreen, _) => 3,
                        (Presentation::Maximized, _) => 1,
                        (Presentation::Tiled, true) => 2,
                        (Presentation::Tiled, false) => 0,
                    });
                let border = if borders
                    && (entry.floating || tiled_borders)
                    && !entry.no_border
                    && !entry.allow_csd
                    && entry.presentation != Presentation::Fullscreen
                {
                    layout_config.border_px
                } else {
                    0
                };
                // Floating geometry already describes the requested client size.
                (entry.content_geometry, entry.border_width) =
                    if entry.floating && entry.presentation == Presentation::Tiled {
                        (entry.geometry, border)
                    } else {
                        inset_slot(entry.geometry, border)
                    };
                if let Some(toplevel) = entry.window.toplevel() {
                    toplevel.with_pending_state(|pending| {
                        pending.size = Some(entry.content_geometry.size);
                        entry
                            .presentation
                            .apply(pending, entry.floating, entry.fake_fullscreen);
                    });
                }
                #[cfg(feature = "xwayland")]
                if let Some(surface) = entry.window.x11_surface() {
                    let fullscreen =
                        entry.fake_fullscreen || entry.presentation == Presentation::Fullscreen;
                    if surface.is_fullscreen() != fullscreen {
                        let _ = surface.set_fullscreen(fullscreen);
                    }
                    if surface.is_maximized() != (entry.presentation == Presentation::Maximized) {
                        let _ =
                            surface.set_maximized(entry.presentation == Presentation::Maximized);
                    }
                    if surface.geometry() != entry.content_geometry
                        && let Err(error) = surface.configure(entry.content_geometry)
                    {
                        tracing::debug!(%error, "could not configure an X11 window");
                    }
                }
                let position = if entry.presentation == Presentation::Fullscreen {
                    fullscreen_location(&entry.window, entry.geometry)
                } else {
                    entry.content_geometry.loc
                };
                let animate =
                    layout_config.animations && !entry.no_animation && self.drag.is_none();
                if let Some(effect) = entry.pending_open.take() {
                    if animate
                        && layout_config.animation_duration_open != 0
                        && effect != crate::config::preset::AnimationEffectType::None
                        && entry.presentation != Presentation::Fullscreen
                        && output_bounds.overlaps(entry.content_geometry)
                    {
                        if layout_config.animation_fade_in && !entry.no_fade_in {
                            entry.opening.set(Some(now));
                        }
                        entry.motion.open(
                            now,
                            effect,
                            entry.content_geometry,
                            bounds,
                            output_bounds,
                            layout_config.zoom_initial_ratio,
                        );
                    }
                } else if let Some(old) = switch
                    && !entry.no_animation
                    && previous.is_none()
                    && !old.intersects(entry.tags)
                    && output_bounds.overlaps(entry.content_geometry)
                {
                    entry.motion.tag(
                        now,
                        entry.content_geometry,
                        output_bounds,
                        view.first() > old.first(),
                        true,
                        layout_config.tag_animation_vertical,
                    );
                } else if animate
                    && entry.motion.active()
                    && previous == Some(entry.content_geometry)
                {
                    // A repeated configure during opening must not cancel or restart it.
                } else if animate
                    && layout_config.animation_duration_move != 0
                    && !entry.floating
                    && entry.presentation == Presentation::Tiled
                    && previous.is_some_and(|p| output_bounds.contains(p.loc))
                    && output_bounds.contains(position)
                {
                    entry.motion.retarget(now, previous, entry.content_geometry);
                } else {
                    entry.motion.reset();
                }
                entry.window.with_surfaces(|_, states| {
                    smithay::wayland::fractional_scale::with_fractional_scale(states, |s| {
                        s.set_preferred_scale(scale)
                    });
                });
                self.space
                    .map_element(entry.window.clone(), position, false);
            }

            let out_focus = state_focus
                .as_ref()
                .filter(|window| {
                    visible.contains(window)
                        && self
                            .windows
                            .iter()
                            .any(|e| e.overlay && !e.unmanaged_global && &e.window == *window)
                })
                .cloned()
                .or_else(|| {
                    self.preferred_visible_window(&out_name, state_focus.as_ref())
                        .map(|entry| entry.window.clone())
                });
            if let Some(window) = &out_focus {
                self.space.raise_element(window, false);
            }

            if let Some(out_state) = self.output_states.get_mut(&out_name) {
                out_state.set_focus(tag_index, out_focus.clone());
            }
            if out_name == active_name {
                active_focus = out_focus;
            }
        }

        self.apply_seat_focus(active_focus, keep_panel_focus);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn border_reservation_never_produces_zero_or_negative_content() {
        for width in [1, 2, 3, 7, 400, 1200] {
            for height in [1, 2, 3, 8, 600] {
                let slot = Rectangle::new((-10, 20).into(), (width, height).into());
                for requested in [0, 1, 4, 200] {
                    let (rect, border) = inset_slot(slot, requested);
                    assert!(rect.size.w >= 1 && rect.size.h >= 1);
                    assert_eq!(rect.size.w + 2 * border, width);
                    assert_eq!(rect.size.h + 2 * border, height);
                    assert_eq!(rect.loc, slot.loc + Point::from((border, border)));
                    assert!(border <= requested);
                }
            }
        }
    }
}
