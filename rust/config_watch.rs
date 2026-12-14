//! Watch parent directories so an editor's atomic rename does not lose the watch.
use crate::desktop::Desktop;
use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
use smithay::reexports::calloop::{
    Interest, LoopHandle, Mode, PostAction, RegistrationToken, generic::Generic,
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    ffi::OsString,
    mem::MaybeUninit,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant},
};

const DEBOUNCE: Duration = Duration::from_millis(150);
type Stamp = (u64, u64, u64, i64, i64);
fn stamp(path: &Path) -> Option<Stamp> {
    let m = path.metadata().ok()?;
    Some((m.dev(), m.ino(), m.len(), m.mtime(), m.mtime_nsec()))
}

#[derive(Default)]
pub(crate) struct Watcher {
    generation: Option<u64>,
    token: Option<RegistrationToken>,
    deadline: Rc<Cell<Option<Instant>>>,
    files: Vec<(PathBuf, Option<Stamp>)>,
}

impl Watcher {
    pub(crate) fn timeout<S: 'static>(
        &mut self,
        desktop: &Desktop,
        handle: &LoopHandle<'_, S>,
        now: Instant,
    ) -> Option<Duration> {
        let enabled = desktop.config.layout.auto_reload_config;
        if self.generation != enabled.then_some(desktop.config_generation) {
            if let Some(token) = self.token.take() {
                handle.remove(token);
            }
            self.deadline.set(None);
            self.files.clear();
            self.generation = enabled.then_some(desktop.config_generation);
            if enabled
                && !desktop.config.loaded_files.is_empty()
                && let Err(err) = self.install(&desktop.config.loaded_files, handle)
            {
                tracing::warn!("cannot watch configuration: {err}");
            }
        }
        self.deadline
            .get()
            .map(|d| d.saturating_duration_since(now))
    }

    fn install<S: 'static>(
        &mut self,
        paths: &[PathBuf],
        handle: &LoopHandle<'_, S>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let fd = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?;
        let flags = WatchFlags::CLOSE_WRITE
            | WatchFlags::MODIFY
            | WatchFlags::ATTRIB
            | WatchFlags::CREATE
            | WatchFlags::DELETE
            | WatchFlags::MOVE
            | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF;
        let mut names: HashMap<i32, HashSet<OsString>> = HashMap::new();
        for path in paths {
            self.files.push((path.clone(), stamp(path)));
            for target in std::iter::once(path.clone()).chain(path.canonicalize().ok()) {
                let Some(name) = target.file_name() else {
                    continue;
                };
                let dir = target
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                match inotify::add_watch(&fd, dir, flags) {
                    Ok(wd) => {
                        names.entry(wd).or_default().insert(name.to_owned());
                    }
                    Err(err) => tracing::warn!("cannot watch {}: {err}", dir.display()),
                }
            }
        }
        let deadline = self.deadline.clone();
        self.token = Some(handle.insert_source(
            Generic::new(fd, Interest::READ, Mode::Level),
            move |_, fd, _| {
                // Bound work per dispatch even if a directory is under continuous churn.
                let mut buf = [MaybeUninit::uninit(); 8192];
                let mut reader = inotify::Reader::new(&**fd, &mut buf);
                loop {
                    let event = match reader.next() {
                        Ok(e) => e,
                        Err(rustix::io::Errno::AGAIN) => break,
                        Err(e) => {
                            tracing::warn!("configuration watcher: {e}");
                            return Ok(PostAction::Remove);
                        }
                    };
                    if event.events().contains(ReadFlags::QUEUE_OVERFLOW)
                        || event.file_name().is_none_or(|n| {
                            names.get(&event.wd()).is_some_and(|set| {
                                set.contains(std::ffi::OsStr::from_bytes(n.to_bytes()))
                            })
                        })
                    {
                        deadline.set(Some(Instant::now() + DEBOUNCE));
                    }
                    if reader.is_buffer_empty() {
                        break;
                    }
                }
                Ok(PostAction::Continue)
            },
        )?);
        Ok(())
    }

    pub(crate) fn apply(&mut self, desktop: &mut Desktop, now: Instant) -> bool {
        if !self.deadline.get().is_some_and(|d| now >= d) {
            return false;
        }
        self.deadline.set(None);
        if !desktop.config.layout.auto_reload_config
            || self.generation != Some(desktop.config_generation)
        {
            return false;
        }
        let mut changed = false;
        for (path, prev) in &mut self.files {
            let next = stamp(path);
            changed |= *prev != next;
            *prev = next;
        }
        if !changed {
            return false;
        }
        match desktop.reload_config(None) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("keeping last working configuration: {e}");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
    use std::fs;

    #[test]
    fn included_file_atomic_replace_failure_recovery_and_disable() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("config.conf");
        let child = tmp.path().join("keys.conf");
        let other = tmp.path().join("temp");
        fs::write(&root, "source=./keys.conf\n").unwrap();
        fs::write(&child, "repeat_rate=23\n").unwrap();
        let display = Display::<Desktop>::new().unwrap();
        let config = crate::config::MangoConfig::load_for_check(Some(&root)).unwrap();
        let mut desktop = Desktop::new_with_config(display.handle(), config).unwrap();
        let mut event_loop = EventLoop::<()>::try_new().unwrap();
        let handle = event_loop.handle();
        let mut watcher = Watcher::default();
        watcher.timeout(&desktop, &handle, Instant::now());
        fs::write(&other, "repeat_rate=42\n").unwrap();
        event_loop
            .dispatch(Duration::from_millis(10), &mut ())
            .unwrap();
        assert!(watcher.deadline.get().is_none());
        fs::rename(&other, &child).unwrap();
        event_loop
            .dispatch(Duration::from_secs(1), &mut ())
            .unwrap();
        let due = watcher.deadline.get().unwrap();
        assert!(!watcher.apply(&mut desktop, due - Duration::from_millis(1)));
        assert!(watcher.apply(&mut desktop, due));
        assert_eq!(desktop.config.keyboard.repeat_rate, 42);
        for (text, ok) in [
            ("repeat_rate=bad\n", false),
            ("repeat_rate=27\nauto_reload_config=0\n", true),
        ] {
            watcher.timeout(&desktop, &handle, Instant::now());
            fs::write(&child, text).unwrap();
            event_loop
                .dispatch(Duration::from_secs(1), &mut ())
                .unwrap();
            assert_eq!(
                watcher.apply(&mut desktop, watcher.deadline.get().unwrap()),
                ok
            );
            assert_eq!(
                desktop.config.keyboard.repeat_rate,
                if ok { 27 } else { 42 }
            );
        }
        watcher.timeout(&desktop, &handle, Instant::now());
        assert!(watcher.token.is_none());
    }
}
