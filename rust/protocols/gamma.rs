//! Exclusive per-output wlr-gamma-control-v1 leases on native DRM outputs.
use super::Desktop;
use smithay::{
    backend::drm::WeakDrmDeviceFd,
    output::Output,
    reexports::{
        drm::control::{Device, crtc},
        wayland_server::{
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
            backend::ClientId,
        },
    },
};
use std::{fs::File, io, os::unix::fs::FileExt};
use wayland_protocols_wlr::gamma_control::v1::server::{
    zwlr_gamma_control_manager_v1::{self as manager, ZwlrGammaControlManagerV1 as Manager},
    zwlr_gamma_control_v1::{self as control, ZwlrGammaControlV1 as Control},
};

type Ramps = [Vec<u16>; 3];
const MAX_ENTRIES: usize = 65536;

fn read_table(file: File, size: usize) -> io::Result<Ramps> {
    let meta = file.metadata()?;
    if !(1..=MAX_ENTRIES).contains(&size) || !meta.is_file() || meta.len() != (size * 6) as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // A positional read handles memfds left at EOF and never waits on a client pipe.
    let mut bytes = vec![0; size * 6];
    file.read_exact_at(&mut bytes, 0)?;
    let mut samples = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_ne_bytes);
    Ok(std::array::from_fn(|_| {
        samples.by_ref().take(size).collect()
    }))
}

type Apply = Box<dyn Fn(&Ramps) -> io::Result<()>>;

struct Screen {
    output: Output,
    original: Ramps,
    apply: Apply,
    owner: Option<Control>,
    pending: Option<Ramps>,
    paused: bool,
    changed: bool,
}

impl Screen {
    fn restore(&mut self) {
        if self.changed {
            match (self.apply)(&self.original) {
                Ok(()) => self.changed = false,
                Err(err) => tracing::warn!(%err, "Failed to restore output gamma"),
            }
        }
    }

    fn release(&mut self, failed: bool) {
        if let Some(control) = self.owner.take()
            && failed
            && control.is_alive()
        {
            control.failed();
        }
        self.pending = None;
        if !self.paused {
            self.restore();
        }
    }

    fn update(&mut self) {
        if self.paused {
            return;
        }
        if let Some(table) = &self.pending {
            if let Err(err) = (self.apply)(table) {
                tracing::warn!(%err, "Failed to set output gamma");
                self.release(true);
            } else {
                self.changed = true;
            }
        } else {
            self.restore();
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        if !self.paused {
            self.restore();
        }
    }
}

#[derive(Default)]
pub(crate) struct Gamma(Vec<Screen>);

impl Gamma {
    pub(crate) fn advertise(display: &DisplayHandle) {
        display.create_global::<Desktop, Manager, _>(1, ());
    }

    pub(crate) fn add(
        &mut self,
        output: &Output,
        fd: WeakDrmDeviceFd,
        handle: crtc::Handle,
    ) -> io::Result<()> {
        let dev = fd.upgrade().ok_or(io::ErrorKind::NotConnected)?;
        let size = dev.get_crtc(handle)?.gamma_length() as usize;
        if !(1..=MAX_ENTRIES).contains(&size) {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let mut original = std::array::from_fn(|_| vec![0; size]);
        let [r, g, b] = &mut original;
        dev.get_gamma(handle, r, g, b)?;
        self.0.push(Screen {
            output: output.clone(),
            original,
            apply: Box::new(move |[r, g, b]| {
                fd.upgrade()
                    .ok_or(io::ErrorKind::NotConnected)?
                    .set_gamma(handle, r, g, b)
            }),
            owner: None,
            pending: None,
            paused: false,
            changed: false,
        });
        Ok(())
    }

    pub(crate) fn remove(&mut self, output: &Output) {
        if let Some(i) = self.0.iter().position(|s| &s.output == output) {
            self.0.swap_remove(i).release(true);
        }
    }

    pub(crate) fn pause(&mut self) {
        for screen in &mut self.0 {
            if !screen.paused {
                screen.restore();
            }
            screen.paused = true;
        }
    }

    pub(crate) fn resume(&mut self, output: &Output) {
        if let Some(screen) = self.0.iter_mut().find(|s| &s.output == output) {
            screen.paused = false;
            screen.update();
        }
    }

    fn owned(&mut self, resource: &Control) -> Option<&mut Screen> {
        self.0
            .iter_mut()
            .find(|s| s.owner.as_ref() == Some(resource))
    }
}

impl GlobalDispatch<Manager, ()> for Desktop {
    fn can_view(client: Client, _: &()) -> bool {
        super::ClientState::same_user(&client)
    }

    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        id: New<Manager>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(id, ());
    }
}

impl Dispatch<Manager, ()> for Desktop {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &Manager,
        req: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let manager::Request::GetGammaControl { id, output } = req {
            let resource = init.init(id, ());
            let Some(screen) = Output::from_resource(&output).and_then(|o| {
                state
                    .gamma
                    .0
                    .iter_mut()
                    .find(|s| s.output == o && s.owner.is_none())
            }) else {
                resource.failed();
                return;
            };
            resource.gamma_size(screen.original[0].len() as u32);
            screen.owner = Some(resource);
        }
    }
}

impl Dispatch<Control, ()> for Desktop {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &Control,
        req: control::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let Some(screen) = state.gamma.owned(resource) else {
            return;
        };
        match req {
            control::Request::SetGamma { fd } => {
                match read_table(File::from(fd), screen.original[0].len()) {
                    Ok(table) => {
                        screen.pending = Some(table);
                        screen.update();
                    }
                    Err(_) => {
                        resource.post_error(control::Error::InvalidGamma, "invalid gamma table")
                    }
                }
            }
            control::Request::Destroy => screen.release(false),
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, resource: &Control, _: &()) {
        if let Some(screen) = state.gamma.owned(resource) {
            screen.release(false);
        }
    }
}

#[cfg(test)]
mod tests;
