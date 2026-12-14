use calloop::LoopHandle;
use std::ffi::OsStr;

use crate::desktop::Desktop;

pub(crate) struct Runtime {
    #[cfg(feature = "xwayland")]
    active: Option<enabled::Active>,
}

impl Runtime {
    pub(crate) fn start<D: 'static>(desktop: &Desktop, outer: &LoopHandle<'_, D>) -> Self {
        #[cfg(feature = "xwayland")]
        {
            let active = match enabled::Active::start(desktop, outer) {
                Ok(active) => Some(active),
                Err(error) => {
                    tracing::warn!(%error, "XWayland is unavailable");
                    None
                }
            };
            Self { active }
        }
        #[cfg(not(feature = "xwayland"))]
        {
            let _ = (desktop, outer);
            Self {}
        }
    }

    pub(crate) fn display(&self) -> Option<&OsStr> {
        #[cfg(feature = "xwayland")]
        if let Some(active) = &self.active {
            return Some(&active.display);
        }
        None
    }

    pub(crate) fn dispatch(&mut self, desktop: &mut Desktop) -> bool {
        #[cfg(feature = "xwayland")]
        if let Some(active) = &mut self.active
            && active.ready.replace(false)
        {
            if let Err(error) = active
                .events
                .dispatch(Some(std::time::Duration::ZERO), desktop)
            {
                tracing::warn!(%error, "could not dispatch XWayland events");
            }
            return std::mem::take(&mut desktop.x11_dirty);
        }
        let _ = desktop;
        false
    }
}

#[cfg(feature = "xwayland")]
mod enabled {
    use std::{cell::Cell, error::Error, ffi::OsString, os::fd::AsFd, process::Stdio, rc::Rc};

    use calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, generic::Generic};
    use smithay::{
        delegate_xwayland_shell,
        reexports::wayland_server::protocol::wl_surface::WlSurface,
        utils::{Logical, Rectangle},
        wayland::xwayland_shell::{XWaylandShellHandler, XWaylandShellState},
        xwayland::{
            X11Surface, X11Wm, XWayland, XWaylandEvent, XwmHandler,
            xwm::{Reorder, ResizeEdge, WmWindowProperty, XwmId},
        },
    };

    use crate::{desktop::Desktop, window_state::Presentation};

    pub(super) struct Active {
        pub(super) events: EventLoop<'static, Desktop>,
        pub(super) ready: Rc<Cell<bool>>,
        pub(super) display: OsString,
    }

    impl Active {
        pub(super) fn start<D: 'static>(
            desktop: &Desktop,
            outer: &LoopHandle<'_, D>,
        ) -> Result<Self, Box<dyn Error>> {
            let events = EventLoop::try_new()?;
            let handle = events.handle();
            let (server, client) = XWayland::spawn(
                &desktop.display,
                None,
                std::iter::empty::<(&str, &str)>(),
                true,
                Stdio::null(),
                Stdio::null(),
                |_| (),
            )?;
            let display = OsString::from(format!(":{}", server.display_number()));
            let wm_handle = handle.clone();
            handle.insert_source(server, move |event, _, desktop: &mut Desktop| match event {
                XWaylandEvent::Ready {
                    x11_socket,
                    display_number,
                } => match X11Wm::start_wm(wm_handle.clone(), x11_socket, client.clone()) {
                    Ok(wm) => {
                        tracing::info!(display_number, "XWayland started");
                        desktop.x11_loop = Some(wm_handle.clone());
                        desktop.xwm = Some(wm);
                    }
                    Err(error) => tracing::warn!(%error, "could not start the X11 window manager"),
                },
                XWaylandEvent::Error => tracing::warn!("XWayland stopped during startup"),
            })?;
            let fd = events.as_fd().try_clone_to_owned()?;
            let ready = Rc::new(Cell::new(false));
            let wake = ready.clone();
            outer.insert_source(
                Generic::new(fd, Interest::READ, Mode::Level),
                move |_, _, _| {
                    wake.set(true);
                    Ok(PostAction::Continue)
                },
            )?;
            Ok(Self {
                events,
                ready,
                display,
            })
        }
    }

    impl XWaylandShellHandler for Desktop {
        fn xwayland_shell_state(&mut self) -> &mut XWaylandShellState {
            &mut self.xwayland_shell
        }

        fn surface_associated(&mut self, _: XwmId, _: WlSurface, surface: X11Surface) {
            self.add_x11_surface(surface);
        }
    }

    delegate_xwayland_shell!(Desktop);

    use smithay::wayland::selection::{SelectionTarget, data_device, primary_selection};

    impl XwmHandler for Desktop {
        fn allow_selection_access(&mut self, id: XwmId, _: SelectionTarget) -> bool {
            use crate::keyboard_focus::KeyboardFocus;
            !self.session_lock.active()
                && matches!(
                self.seat.get_keyboard().and_then(|kbd| kbd.current_focus()),
                Some(KeyboardFocus::X11(surface)) if surface.xwm_id() == Some(id))
        }

        fn send_selection(
            &mut self,
            id: XwmId,
            target: SelectionTarget,
            mime: String,
            fd: std::os::fd::OwnedFd,
        ) {
            if !self.allow_selection_access(id, target) {
                return;
            }
            let result = match target {
                SelectionTarget::Clipboard => {
                    data_device::request_data_device_client_selection(&self.seat, mime, fd)
                        .map_err(|e| format!("{e:?}"))
                }
                SelectionTarget::Primary => {
                    primary_selection::request_primary_client_selection(&self.seat, mime, fd)
                        .map_err(|e| format!("{e:?}"))
                }
            };
            if let Err(error) = result {
                tracing::warn!(?error, ?target, "Wayland selection transfer failed");
            }
        }

        fn new_selection(&mut self, id: XwmId, target: SelectionTarget, types: Vec<String>) {
            if !self.allow_selection_access(id, target) {
                return;
            }
            match target {
                SelectionTarget::Clipboard => {
                    data_device::set_data_device_selection(&self.display, &self.seat, types, id)
                }
                SelectionTarget::Primary => {
                    primary_selection::set_primary_selection(&self.display, &self.seat, types, id)
                }
            }
        }

        fn cleared_selection(&mut self, id: XwmId, target: SelectionTarget) {
            // A delayed X11 clear must never discard a newer Wayland selection.
            let owner = match target {
                SelectionTarget::Clipboard => {
                    data_device::current_data_device_selection_userdata(&self.seat)
                        .as_deref()
                        .copied()
                }
                SelectionTarget::Primary => {
                    primary_selection::current_primary_selection_userdata(&self.seat)
                        .as_deref()
                        .copied()
                }
            };
            if owner != Some(id) {
                return;
            }
            match target {
                SelectionTarget::Clipboard => {
                    data_device::clear_data_device_selection(&self.display, &self.seat)
                }
                SelectionTarget::Primary => {
                    primary_selection::clear_primary_selection(&self.display, &self.seat)
                }
            }
        }

        fn xwm_state(&mut self, id: XwmId) -> &mut X11Wm {
            let wm = self.xwm.as_mut().expect("active X11 window manager");
            debug_assert_eq!(wm.id(), id);
            wm
        }

        fn new_window(&mut self, _: XwmId, _: X11Surface) {}

        fn new_override_redirect_window(&mut self, _: XwmId, _: X11Surface) {}

        fn map_window_request(&mut self, _: XwmId, window: X11Surface) {
            if let Err(error) = window.set_mapped(true) {
                tracing::warn!(%error, "could not map an X11 window");
            }
        }

        fn map_window_notify(&mut self, _: XwmId, window: X11Surface) {
            self.add_x11_surface(window);
        }

        fn mapped_override_redirect_window(&mut self, _: XwmId, window: X11Surface) {
            self.add_x11_surface(window);
        }

        fn unmapped_window(&mut self, _: XwmId, window: X11Surface) {
            self.remove_x11_surface(&window);
        }

        fn destroyed_window(&mut self, _: XwmId, window: X11Surface) {
            self.remove_x11_surface(&window);
        }

        fn property_notify(&mut self, _: XwmId, window: X11Surface, property: WmWindowProperty) {
            if matches!(property, WmWindowProperty::Title | WmWindowProperty::Class) {
                self.update_x11_toplevel_metadata(&window);
            }
        }

        fn configure_request(
            &mut self,
            _: XwmId,
            window: X11Surface,
            x: Option<i32>,
            y: Option<i32>,
            width: Option<u32>,
            height: Option<u32>,
            _: Option<Reorder>,
        ) {
            let mut geometry = window.geometry();
            geometry.loc.x = x.unwrap_or(geometry.loc.x);
            geometry.loc.y = y.unwrap_or(geometry.loc.y);
            if let Some(width) = width {
                geometry.size.w = width.clamp(1, u16::MAX.into()) as i32;
            }
            if let Some(height) = height {
                geometry.size.h = height.clamp(1, u16::MAX.into()) as i32;
            }
            self.configure_x11_surface(&window, geometry);
        }

        fn configure_notify(
            &mut self,
            _: XwmId,
            window: X11Surface,
            geometry: Rectangle<i32, Logical>,
            _: Option<u32>,
        ) {
            if window.is_override_redirect() {
                self.place_override_redirect(&window, geometry);
            }
        }

        fn maximize_request(&mut self, _: XwmId, window: X11Surface) {
            self.present_x11_surface(&window, Presentation::Maximized, true);
        }

        fn unmaximize_request(&mut self, _: XwmId, window: X11Surface) {
            self.present_x11_surface(&window, Presentation::Maximized, false);
        }

        fn fullscreen_request(&mut self, _: XwmId, window: X11Surface) {
            self.present_x11_surface(&window, Presentation::Fullscreen, true);
        }

        fn unfullscreen_request(&mut self, _: XwmId, window: X11Surface) {
            self.present_x11_surface(&window, Presentation::Fullscreen, false);
        }

        fn minimize_request(&mut self, _: XwmId, window: X11Surface) {
            self.minimize_x11_surface(&window);
        }

        fn unminimize_request(&mut self, _: XwmId, window: X11Surface) {
            self.restore_x11_surface(&window);
        }

        fn resize_request(&mut self, _: XwmId, surface: X11Surface, button: u32, edge: ResizeEdge) {
            use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge as Edge;
            let edge = match edge {
                ResizeEdge::Top => Edge::Top,
                ResizeEdge::Bottom => Edge::Bottom,
                ResizeEdge::Left => Edge::Left,
                ResizeEdge::Right => Edge::Right,
                ResizeEdge::TopLeft => Edge::TopLeft,
                ResizeEdge::TopRight => Edge::TopRight,
                ResizeEdge::BottomLeft => Edge::BottomLeft,
                ResizeEdge::BottomRight => Edge::BottomRight,
            };
            self.start_x11_drag(
                &surface,
                button,
                crate::window_state::DragOperation::Resize(edge),
            );
        }

        fn move_request(&mut self, _: XwmId, surface: X11Surface, button: u32) {
            self.start_x11_drag(&surface, button, crate::window_state::DragOperation::Move);
        }

        fn disconnected(&mut self, id: XwmId) {
            self.remove_x11_session(id);
        }
    }
}
