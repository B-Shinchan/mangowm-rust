//! Named cursor images and client cursor trees share a logical hotspot on both backends.
use super::Desktop;
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            ImportAll, ImportMem,
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
            },
        },
    },
    input::pointer::{CursorIcon, CursorImageStatus, CursorImageSurfaceData},
    output::Output,
    utils::{IsAlive, Logical, Point, Rectangle, Size, Transform},
    wayland::compositor::with_states,
};
use std::{
    collections::HashMap,
    io::Read,
    time::{Duration, Instant},
};
use xcursor::{CursorTheme, parser::Image};

struct Frame {
    buffer: MemoryRenderBuffer,
    hotspot: Point<f64, Logical>,
    size: Size<i32, Logical>,
    delay: u64,
}

impl Frame {
    fn from_image(image: Image, logical: i32) -> Self {
        let factor = f64::from(logical) / f64::from(image.size.max(1));
        let dim = |v: u32| (f64::from(v) * factor).round().clamp(1., 1024.) as i32;
        let size = Size::from((dim(image.width), dim(image.height)));
        let hotspot = Point::from((
            f64::from(image.xhot) * f64::from(size.w) / f64::from(image.width),
            f64::from(image.yhot) * f64::from(size.h) / f64::from(image.height),
        ));
        // Xcursor stores little-endian premultiplied ARGB words on disk.
        let buffer = MemoryRenderBuffer::from_slice(
            &image.pixels_rgba,
            Fourcc::Argb8888,
            (image.width as i32, image.height as i32),
            1,
            Transform::Normal,
            None,
        );
        Self {
            buffer,
            hotspot,
            size,
            delay: u64::from(image.delay.max(1)),
        }
    }
}

struct Icon {
    frames: Vec<Frame>,
    start: Instant,
}

impl Icon {
    fn current(&self, animating: &mut bool) -> &Frame {
        if self.frames.len() > 1 {
            *animating = true;
            let duration: u64 = self.frames.iter().map(|f| f.delay).sum();
            let mut at = self.start.elapsed().as_millis() as u64 % duration;
            for frame in &self.frames {
                if at < frame.delay {
                    return frame;
                }
                at -= frame.delay;
            }
        }
        &self.frames[0]
    }
}

#[derive(Default)]
pub(super) struct Cache {
    name: String,
    theme: Option<CursorTheme>,
    icons: HashMap<(CursorIcon, i32, u32), Icon>,
}

impl Cache {
    fn frame(
        &mut self,
        name: &str,
        icon: CursorIcon,
        size: i32,
        scale: f64,
        animating: &mut bool,
    ) -> &Frame {
        if self.theme.is_none() || self.name != name {
            self.icons.clear();
            self.name = name.to_owned();
            self.theme = Some(CursorTheme::load(if name.is_empty() {
                "default"
            } else {
                name
            }));
        }
        let physical = (f64::from(size) * scale).round() as u32;
        let key = (icon, size, physical);
        if self.icons.len() >= 16 && !self.icons.contains_key(&key) {
            self.icons.clear();
        }
        let image = self.icons.entry(key).or_insert_with(|| {
            let mut frames = Vec::new();
            if let Some(theme) = &self.theme {
                for candidate in std::iter::once(icon.name())
                    .chain(icon.alt_names().iter().copied())
                    .chain(["left_ptr", "default"])
                {
                    let Some(path) = theme.load_icon(candidate) else {
                        continue;
                    };
                    let Ok(file) = std::fs::File::open(path) else {
                        continue;
                    };
                    let mut bytes = Vec::new();
                    if file.take(16 * 1024 * 1024).read_to_end(&mut bytes).is_err() {
                        continue;
                    }
                    if let Some(images) = decode(&bytes, physical) {
                        frames.extend(images.into_iter().map(|img| Frame::from_image(img, size)));
                        break;
                    }
                }
            }
            if frames.is_empty() {
                let side = size * CURSOR_SIZE / CURSOR_ARROW_HEIGHT;
                frames.push(Frame {
                    buffer: default_cursor_buffer(),
                    size: (side, side).into(),
                    hotspot: (0., 0.).into(),
                    delay: 1,
                });
            }
            Icon {
                frames,
                start: Instant::now(),
            }
        });
        image.current(animating)
    }
}

// Bound decoded storage too. Multiple TOC entries may refer to a single large image.
fn decode(bytes: &[u8], physical: u32) -> Option<Vec<Image>> {
    let word = |offset: usize| {
        Some(u32::from_le_bytes(
            bytes.get(offset..offset + 4)?.try_into().ok()?,
        ))
    };
    let start = word(4)? as usize;
    if start > bytes.len() {
        return None;
    }
    let count = word(12)? as usize;
    if count > 4096 {
        return None;
    }
    let mut pixels = 0u64;
    for i in 0..count {
        let toc = start + 12 * i;
        if word(toc)? != 0xfffd0002 {
            continue;
        }
        let pos = word(toc + 8)? as usize;
        if pos > bytes.len() {
            return None;
        }
        let (w, h) = (word(pos + 16)?, word(pos + 20)?);
        if w > 1024 || h > 1024 {
            return None;
        }
        pixels += u64::from(w) * u64::from(h);
        if pixels > 4 * 1024 * 1024 {
            return None;
        }
    }
    let mut images = xcursor::parser::parse_xcursor(bytes)?;
    let nominal = images
        .iter()
        .filter(|img| img.size > 0)
        .min_by_key(|img| img.size.abs_diff(physical))?
        .size;
    images.retain(|img| img.size == nominal);
    Some(images)
}

impl Desktop {
    pub(crate) fn show_cursor(&mut self, now: Instant) {
        self.cursor_activity = Some(now);
    }
    pub(crate) fn hide_cursor(&mut self) {
        self.cursor_activity = None;
    }

    // An expired deadline requests exactly one repaint, then disarms until
    // pointer input. Do not discard a client cursor or replace its hotspot.
    pub(crate) fn cursor_timeout(&self, now: Instant) -> Option<Duration> {
        let seconds = self.config.layout.cursor_hide_timeout;
        if seconds == 0 {
            return None;
        }
        Some(
            Duration::from_secs(seconds.into())
                .saturating_sub(now.saturating_duration_since(self.cursor_activity?)),
        )
    }
    pub(crate) fn expire_cursor(&mut self, now: Instant) -> bool {
        if self.cursor_timeout(now) != Some(Duration::ZERO) {
            return false;
        }
        self.hide_cursor();
        true
    }

    fn local_pointer(&self, output: &Output) -> Option<Point<f64, Logical>> {
        self.cursor_activity?;
        let pos = self.pointer_location();
        let rect = self.space.output_geometry(output)?.to_f64();
        rect.contains(pos).then_some(pos - rect.loc)
    }

    pub(crate) fn cursor_frames(&self, output: &Output, elapsed: Duration) {
        if let CursorImageStatus::Surface(surface) = &self.cursor_status
            && surface.alive()
            && self.local_pointer(output).is_some()
        {
            smithay::desktop::utils::send_frames_surface_tree(
                surface,
                output,
                elapsed,
                Some(Duration::ZERO),
                |_, _| Some(output.clone()),
            );
        }
    }

    pub(crate) fn cursor_elements<R, E>(
        &self,
        renderer: &mut R,
        output: &Output,
        animating: &mut bool,
    ) -> Vec<E>
    where
        R: ImportAll + ImportMem,
        R::TextureId: Clone + Send + 'static,
        E: From<MemoryRenderBufferRenderElement<R>> + From<WaylandSurfaceRenderElement<R>>,
    {
        let Some(local) = self.local_pointer(output) else {
            return vec![];
        };
        let scale = output.current_scale().fractional_scale();
        let drag_status = self.drag.map(|drag| {
            use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge::*;
            use crate::window_state::DragOperation;
            CursorImageStatus::Named(match drag.operation {
                DragOperation::Resize(edge) => match edge {
                    TopLeft => CursorIcon::NwResize, TopRight => CursorIcon::NeResize,
                    BottomLeft => CursorIcon::SwResize, BottomRight => CursorIcon::SeResize,
                    Left => CursorIcon::WResize, Right => CursorIcon::EResize,
                    Top => CursorIcon::NResize, Bottom => CursorIcon::SResize,
                    _ => CursorIcon::Grab,
                },
                _ => CursorIcon::Grab,
            })
        });
        let icon = match drag_status.as_ref().unwrap_or(&self.cursor_status) {
            CursorImageStatus::Hidden => return vec![],
            CursorImageStatus::Surface(surface) if surface.alive() => {
                let hotspot = with_states(surface, |states| {
                    states
                        .data_map
                        .get::<CursorImageSurfaceData>()
                        .and_then(|attrs| attrs.lock().ok().map(|attrs| attrs.hotspot))
                        .unwrap_or_default()
                });
                return render_elements_from_surface_tree(
                    renderer,
                    surface,
                    (local - hotspot.to_f64()).to_physical_precise_round(scale),
                    scale,
                    1.,
                    Kind::Cursor,
                );
            }
            CursorImageStatus::Surface(_) => CursorIcon::Default,
            CursorImageStatus::Named(icon) => *icon,
        };
        let cfg = &self.config.layout;
        let mut cache = self.cursors.borrow_mut();
        let frame = cache.frame(&cfg.cursor_theme, icon, cfg.cursor_size, scale, animating);
        MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            (local - frame.hotspot).to_physical_precise_round(scale),
            &frame.buffer,
            None,
            None,
            Some(frame.size),
            Kind::Cursor,
        )
        .into_iter()
        .map(E::from)
        .collect()
    }
}
const CURSOR_ARROW_HEIGHT: i32 = 16;
const CURSOR_SIZE: i32 = 64;
fn render_cursor_pixels(pixels: &mut [u8]) {
    pixels.fill(0);
    for y in 0..CURSOR_ARROW_HEIGHT {
        let max_x = if y < 11 {
            y + 1
        } else {
            (CURSOR_ARROW_HEIGHT - y + 5).max(1)
        }
        .min(CURSOR_ARROW_HEIGHT);
        for x in 0..max_x {
            let offset = ((y * CURSOR_SIZE + x) * 4) as usize;
            let border = x == 0 || y == 0 || x + 1 == max_x || y == CURSOR_ARROW_HEIGHT - 1;
            let color = if border {
                [20, 20, 20, 255]
            } else {
                [255, 255, 255, 255]
            };
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
}

fn default_cursor_buffer() -> MemoryRenderBuffer {
    let mut buffer = MemoryRenderBuffer::new(
        Fourcc::Argb8888,
        (CURSOR_SIZE, CURSOR_SIZE),
        1,
        Transform::Normal,
        None,
    );
    let mut render = buffer.render();
    let _ = render.draw(|pixels| {
        render_cursor_pixels(pixels);
        Result::<_, ()>::Ok(vec![Rectangle::from_size(
            (CURSOR_SIZE, CURSOR_SIZE).into(),
        )])
    });
    drop(render);
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timer_disarms_after_hiding_and_pointer_activity_resets_deadline() {
        let display = wayland_server::Display::<Desktop>::new().unwrap();
        let mut desktop = Desktop::new(display.handle()).unwrap();
        let now = Instant::now();
        desktop.show_cursor(now);
        assert_eq!(desktop.cursor_timeout(now), None);
        desktop.config.layout.cursor_hide_timeout = 2;
        let later = now + Duration::from_secs(1);
        assert_eq!(desktop.cursor_timeout(later), Some(Duration::from_secs(1)));
        desktop.show_cursor(later);
        assert!(!desktop.expire_cursor(now + Duration::from_secs(2)));
        assert!(desktop.expire_cursor(now + Duration::from_secs(3)));
        assert!(!desktop.expire_cursor(now + Duration::from_secs(4)));
        assert_eq!(desktop.cursor_timeout(later), None);
    }

    #[test]
    fn bounded_decoder_rejects_invalid_offsets_and_oversized_images() {
        let mut bytes = [0; 64];
        bytes[..4].copy_from_slice(b"Xcur");
        for (offset, value) in [(4, 16u32), (12, 1), (16, 0xfffd0002), (24, u32::MAX)] {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        assert!(decode(&bytes, 24).is_none());
        bytes[24..28].copy_from_slice(&28u32.to_le_bytes());
        bytes[44..48].copy_from_slice(&1025u32.to_le_bytes());
        assert!(decode(&bytes, 24).is_none());
    }

    #[test]
    fn default_cursor_pixels_fill_64x64_plane_with_arrow_origin() {
        let mut pixels = vec![0u8; (CURSOR_SIZE * CURSOR_SIZE * 4) as usize];
        render_cursor_pixels(&mut pixels);

        assert_eq!(&pixels[0..4], &[20, 20, 20, 255]);
        let inner = ((4 * CURSOR_SIZE + 2) * 4) as usize;
        assert_eq!(&pixels[inner..inner + 4], &[255, 255, 255, 255]);
        let padding = ((CURSOR_SIZE - 1) * CURSOR_SIZE * 4) as usize;
        assert_eq!(&pixels[padding..padding + 4], &[0, 0, 0, 0]);
    }
}
