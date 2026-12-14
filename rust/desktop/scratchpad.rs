use smithay::{
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Point, Rectangle},
    wayland::shell::xdg::ToplevelSurface,
};

use super::{ClientWindow, Desktop};
use crate::{
    tags::TagSet,
    window_state::{Presentation, Scratchpad, requested_size},
};

impl Desktop {
    pub(crate) fn minimize_toplevel(&mut self, surface: &ToplevelSurface) {
        if let Some(index) = self
            .windows
            .iter()
            .position(|entry| entry.window.toplevel() == Some(surface))
        {
            self.minimize(index);
        }
    }

    pub(crate) fn minimize_focused(&mut self) {
        if let Some(index) = self.focused_window_index() {
            self.minimize(index);
        }
    }

    pub(super) fn minimize(&mut self, index: usize) {
        let entry = &self.windows[index];
        if !entry.mapped || entry.minimized() || self.drag.is_some_and(|drag| drag.id == entry.id) {
            return;
        }
        let mut entry = self.windows.remove(index);
        entry.global = false;
        let was_floating = entry
            .scratchpad
            .map_or(entry.floating, Scratchpad::was_floating);
        entry.scratchpad = Some(Scratchpad::Hidden {
            was_floating,
            previously_shown: entry.scratchpad.is_some(),
        });
        self.output_states.forget_focus(&entry.window);
        self.output_states
            .remove_client_layout_states(entry.id, &self.config.layout);
        self.space.unmap_elem(&entry.window);
        entry.window.set_activated(false);
        entry.set_suspended(true);
        if let Some(toplevel) = entry.window.toplevel() {
            toplevel.send_pending_configure();
        }
        self.windows.push(entry);
        self.relayout();
    }

    pub(super) fn unminimize(&mut self, index: usize) {
        let entry = &self.windows[index];
        if entry.named_scratchpad
            && entry.minimized()
            && let Some(name) = entry.output_name.clone()
        {
            self.show_named_scratchpad(entry.id, &name, false);
            return;
        }
        let entry = &mut self.windows[index];
        if let Some(Scratchpad::Hidden { was_floating, .. }) = entry.scratchpad {
            entry.named_scratchpad = false;
            entry.scratchpad = None;
            entry.floating = was_floating;
            entry.set_suspended(false);
            let toplevel = entry.window.toplevel().cloned();
            self.relayout();
            if let Some(toplevel) = toplevel {
                toplevel.send_pending_configure();
            }
        }
    }

    pub(crate) fn restore_minimized(&mut self) {
        let Some(name) = self.active_output_name() else {
            return;
        };
        let index = self
            .focused_window_index()
            .filter(|&index| {
                matches!(
                    self.windows[index].scratchpad,
                    Some(Scratchpad::Shown { .. })
                )
            })
            .or_else(|| {
                self.windows.iter().position(|entry| {
                    entry.output_name.as_ref() == Some(&name)
                        && matches!(entry.scratchpad, Some(Scratchpad::Shown { .. }))
                })
            })
            .or_else(|| self.windows.iter().position(ClientWindow::minimized));
        let Some(index) = index else {
            return;
        };
        let tags = self
            .focused_window_index()
            .map_or_else(|| self.view(), |index| self.windows[index].tags);
        self.place_scratchpad(index, &name, tags, false);
    }

    fn hide_other_scratchpads(&mut self, name: &str, keep: Option<u64>) {
        if !self.config.layout.single_scratchpad {
            return;
        }
        let cross = self.config.layout.scratchpad_cross_monitor;
        // Minimizing moves entries to the tail, so walk original indices backwards.
        for i in (0..self.windows.len()).rev() {
            let e = &self.windows[i];
            if (cross || e.output_name.as_deref() == Some(name))
                && Some(e.id) != keep
                && matches!(e.scratchpad, Some(Scratchpad::Shown { .. }))
                && (keep.is_some() || e.named_scratchpad)
            {
                self.minimize(i);
            }
        }
    }

    pub(super) fn show_named_scratchpad(&mut self, id: u64, name: &str, custom_size: bool) {
        self.hide_other_scratchpads(name, Some(id));
        let Some(index) = self.windows.iter().position(|e| e.id == id) else {
            return;
        };
        let tags = self.view_for(name);
        let entry = &mut self.windows[index];
        entry.named_scratchpad = true;
        if entry.scratchpad.is_none() {
            entry.scratchpad = Some(Scratchpad::Hidden {
                was_floating: entry.floating,
                previously_shown: custom_size,
            });
        }
        self.place_scratchpad(index, name, tags, true);
    }

    pub(crate) fn toggle_named_scratchpad(
        &mut self,
        app: &str,
        title: &str,
        cmd: &str,
    ) -> Result<(), String> {
        let Some(name) = self.active_output_name() else {
            return Ok(());
        };
        let compile = |pattern: &str| {
            (!pattern.is_empty() && pattern != "none")
                .then(|| fancy_regex::Regex::new(pattern).map_err(|e| e.to_string()))
                .transpose()
        };
        let app = compile(app)?;
        let title = compile(title)?;
        let matches = |re: &Option<fancy_regex::Regex>, s: Option<String>| {
            re.as_ref().is_none_or(|r| {
                r.is_match(s.as_deref().filter(|s| !s.is_empty()).unwrap_or("broken"))
                    .unwrap_or(false)
            })
        };
        let index = self.windows.iter().position(|entry| {
            if !entry.mapped
                || (!self.config.layout.scratchpad_cross_monitor
                    && entry.output_name.as_ref() != Some(&name))
            {
                return false;
            }
            let (a, t) = super::window_identifiers(&entry.window);
            matches(&app, a) && matches(&title, t)
        });
        let Some(index) = index else {
            if cmd.is_empty() {
                return Err("no matching scratchpad".into());
            }
            self.spawn_command(cmd, true);
            return Ok(());
        };
        let entry = &self.windows[index];
        if matches!(entry.scratchpad, Some(Scratchpad::Shown { .. }))
            && entry.output_name.as_ref() == Some(&name)
            && entry.tags.intersects(self.view_for(&name))
        {
            self.windows[index].named_scratchpad = true;
            self.minimize(index);
        } else {
            self.show_named_scratchpad(entry.id, &name, false);
        }
        Ok(())
    }

    pub(crate) fn toggle_scratchpad(&mut self) {
        let Some(name) = self.active_output_name() else {
            return;
        };
        self.hide_other_scratchpads(&name, None);
        let cross = self.config.layout.scratchpad_cross_monitor;
        let eligible = |e: &ClientWindow| {
            !e.named_scratchpad && (cross || e.output_name.as_ref() == Some(&name))
        };
        if let Some(index) = self
            .windows
            .iter()
            .position(|e| eligible(e) && matches!(e.scratchpad, Some(Scratchpad::Shown { .. })))
        {
            if self.windows[index].output_name.as_ref() == Some(&name)
                && self.windows[index].tags.intersects(self.view())
            {
                self.minimize(index);
            } else {
                self.place_scratchpad(index, &name, self.view(), true);
            }
        } else if let Some(index) = self
            .windows
            .iter()
            .rposition(|e| eligible(e) && e.minimized())
        {
            self.place_scratchpad(index, &name, self.view(), true);
        }
    }

    pub(super) fn place_scratchpad(&mut self, index: usize, name: &str, tags: TagSet, show: bool) {
        let geometry = if show {
            self.space
                .outputs()
                .find(|output| output.name() == name)
                .cloned()
                .and_then(|output| {
                    let bounds = self.space.output_geometry(&output)?;
                    let work = self.layers.arrange(&output, bounds);
                    let entry = &self.windows[index];
                    if matches!(
                        entry.scratchpad,
                        Some(Scratchpad::Hidden {
                            previously_shown: true,
                            ..
                        })
                    ) && entry.output_name.as_deref() == Some(name)
                    {
                        return entry.float_geometry;
                    }
                    let layout = &self.config.layout;
                    let mut size = entry.geometry.size;
                    if layout.scratchpad_width_ratio > 0. {
                        size.w =
                            ((work.size.w as f32 * layout.scratchpad_width_ratio) as i32).max(1);
                    }
                    if layout.scratchpad_height_ratio > 0. {
                        size.h =
                            ((work.size.h as f32 * layout.scratchpad_height_ratio) as i32).max(1);
                    }
                    if let Some(toplevel) = entry.window.toplevel() {
                        size = requested_size(toplevel, size);
                    }
                    let location = work.loc
                        + Point::from(((work.size.w - size.w) / 2, (work.size.h - size.h) / 2));
                    Some(Rectangle::new(location, size))
                })
        } else {
            None
        };
        let entry = &mut self.windows[index];
        let Some(previous) = entry.scratchpad.take() else {
            return;
        };
        let was_floating = previous.was_floating();
        entry.floating = show || was_floating;
        entry.presentation = Presentation::Tiled;
        entry.output_name = Some(name.to_owned());
        entry.tags = tags;
        if !show {
            entry.named_scratchpad = false;
        }
        if show {
            entry.scratchpad = Some(Scratchpad::Shown { was_floating });
        }
        if let Some(geometry) = geometry {
            entry.float_geometry = Some(geometry);
        }
        entry.set_suspended(false);
        let state = self.output_states.state_for_mut(Some(name));
        state.set_focus(state.view.first(), Some(entry.window.clone()));
        self.relayout();
    }
}

impl ClientWindow {
    fn set_suspended(&self, suspended: bool) {
        if let Some(toplevel) = self.window.toplevel() {
            toplevel.with_pending_state(|pending| {
                if suspended {
                    pending.states.set(xdg_toplevel::State::Suspended);
                } else {
                    pending.states.unset(xdg_toplevel::State::Suspended);
                }
            });
        }
        #[cfg(feature = "xwayland")]
        if let Some(surface) = self.window.x11_surface() {
            let _ = surface.set_suspended(suspended);
        }
    }
}
