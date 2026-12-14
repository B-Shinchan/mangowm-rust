---
title: Installation
description: Build, test, and install Mango Rust on NixOS or from source with Cargo on Linux.
---

This guide covers building, testing, and installing **Mango Rust** ([`B-Shinchan/mangowm-rust`](https://github.com/B-Shinchan/mangowm-rust)). Distribution packages for upstream C `mangowm` / `mangowc` (Meson + `wlroots` + `scenefx`) do not install Mango Rust.

> [!WARNING]
> **Mango Rust is experimental (`0.1.0-alpha.1`) and not production-ready.**
> Start with a nested test inside your existing desktop. Screen capture, production session locking, layer and live backdrop blur, full geometry animations, overview modes, and full multi-monitor hardware validation are still pending. See the [port inventory](port-inventory.md) and [README](../README.md#what-works-today) for current coverage.

---

## NixOS

[`flake.nix`](../flake.nix) supports `x86_64-linux` and `aarch64-linux` and provides `packages.default` (`packages.mango`), `packages.hm-options-json`, `packages.nixos-options-json`, `devShells.default`, `overlays.default`, `nixosModules.mango`, and `hmModules.mango`.

The Nix package in [`nix/default.nix`](../nix/default.nix) builds four binaries (`mango`, `mango-rust`, `mmsg`, `mangonag`), wraps `mango` and `mango-rust` with default `__EGL_VENDOR_LIBRARY_DIRS` and `xwayland` on `PATH` (when `enableXWayland = true`), and installs session, portal, systemd target, default config, icon, and manpage assets.

### Build and run a nested test

From a checkout of the revision you want to test, run these commands in a Bash terminal inside your existing graphical session using an explicit config in a temporary directory:

```bash
mango_package=$(nix build --no-link --print-out-paths .#default) &&
  mango_test_dir=$(mktemp -d)
```

The example below uses `kitty`. Replace `kitty` with your installed terminal emulator if needed:

```bash
cat >"${mango_test_dir:?Create the temporary directory first}/config.conf" <<'EOF'
bind=ALT,Return,spawn,kitty
bind=ALT,q,killclient
bind=ALT+SHIFT,q,quit
bind=CTRL,1,view,1
bind=CTRL,2,view,2
bind=ALT,f,togglefloating
bind=ALT,j,movewin,+10,+0
EOF

command -v kitty &&
  "$mango_package/bin/mango" -p -c "$mango_test_dir/config.conf" &&
  "$mango_package/bin/mango" --nested -c "$mango_test_dir/config.conf" -- kitty
```

Inside Mango, use **Alt+Enter** to open another terminal and **Alt+Shift+Q** to exit. Check that keyboard and pointer input work, both terminals open, and the compositor exits cleanly.

To run the package, login-script, unit, lint, and nested smoke checks (use `nix develop --offline` when inputs are already cached locally):

```bash
bash rust/test-package.sh "$mango_package"
bash rust/test-login-session.sh
nix flake check --no-build --no-write-lock-file
nix develop -c cargo test --locked
nix develop -c cargo test --locked --no-default-features
nix develop -c cargo clippy --locked --all-targets -- -D warnings
nix develop -c cargo fmt --all -- --check
nix develop -c env -u WAYLAND_DISPLAY LIBGL_ALWAYS_SOFTWARE=1 \
  MANGO_EXPECT_XWAYLAND=1 xvfb-run -a bash rust/smoke-test.sh \
  "$mango_package/bin/mango" "$mango_package/bin/mmsg"
```

### Verify mouse and cursor behavior in isolation

The pointer regression test starts a private Xvfb display and a fresh D-Bus session. It requires Xvfb, xdotool, Weston’s `weston-resizor`, ImageMagick’s `import`, Python 3, `dbus-run-session` and Mesa software rendering. Run it from the repository root.

```sh
cargo build --locked
bash rust/test-pointer-drag.sh target/debug/mango-rust target/debug/mmsg
```

It samples a generated cursor theme and the destination highlight from the virtual framebuffer. It also checks the window order, floating geometry and pointer position through IPC. It does not exercise physical input devices or DRM cursor planes.

### Test native hardware from a spare virtual terminal

Before adding a login session, test native DRM/KMS scanout on an unused virtual terminal while keeping your current desktop running on its VT:

1. Record your active desktop's VT number:

   ```bash
   loginctl show-session "$XDG_SESSION_ID" -p VTNr
   ```

2. Switch to a separate, unused text VT (`Ctrl+Alt+F<N>`), log in as your normal user, and set `mango_package` and `mango_test_dir` to the absolute paths from your nested test, then launch Mango Rust.

   ```bash
   "$mango_package/bin/mango" -d --native \
     -c "$mango_test_dir/config.conf" -- kitty \
     >"$mango_test_dir/native.log" 2>&1
   ```

3. Verify scanout, pointer and keyboard input, opening/closing terminals, floating (**Alt+F**) and moving (**Alt+J**), VT switching back to your primary desktop (`Ctrl+Alt+F<original-vt>`) and returning, and clean quit (**Alt+Shift+Q**). Keep `native.log` alongside the tested commit SHA if diagnosing issues.

### Add a secondary login session

Add a secondary display-manager session only after your native VT test passes and you confirm your workflow does not yet depend on missing features (such as screen capture or production session locking). Keep your working compositor installed and keep your existing default session and autologin intact.

Add the flake input pinned to a reviewed commit on `main` (and keep `flake.lock` up to date):

```nix
inputs.mango-rust.url = "github:B-Shinchan/mangowm-rust/<verified-commit>";
```

For a local build-only candidate pinned to an exact revision, see [Nix flake references](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake.html):

```nix
inputs.mango-rust.url = "git+file:///absolute/path/to/mangowm-rust?ref=main&rev=<verified-commit>";
```

In a host module that receives `inputs` through `specialArgs`, import and enable Mango.

```nix
imports = [ inputs.mango-rust.nixosModules.mango ];
programs.mango = {
  enable = true;
  addLoginEntry = true;
  manageSession = true;
};
```

Important module behavior ([`nix/nixos-modules.nix`](../nix/nixos-modules.nix), [`nix/hm-modules.nix`](../nix/hm-modules.nix), [`nix/login-session.nix`](../nix/login-session.nix)):

- **Host `pkgs` compatibility:** Both modules default `package` to `pkgs.callPackage ./. { }`, building Mango Rust with your host's `pkgs`. Overriding `package` with a standalone flake output can mix an older `glibc` with newer Mesa drivers in `/run/opengl-driver` and fail EGL loading. When pairing Home Manager with NixOS, set `home-manager.useGlobalPkgs = true`.
- **Build-only staging:** Set `addLoginEntry = false;` to build and inspect the package without adding a greeter entry.
- **Managed session wrapper (`manageSession = true`):** Imports `WAYLAND_DISPLAY`, `DISPLAY`, `MANGO_INSTANCE_SIGNATURE`, `XDG_CURRENT_DESKTOP`, `XDG_SESSION_DESKTOP`, and `XDG_SESSION_TYPE` into D-Bus and `systemd --user`, starts `mango-session.target`, and stops it on exit (guarding against interfering with an active or replacement `niri.service` / `graphical-session.target`). Attach user services with both `wantedBy` and `partOf` set to `[ "mango-session.target" ]`, and set Home Manager's `wayland.windowManager.mango.systemd.enable = false;` so only the wrapper manages session activation.
- **Fallback config:** The NixOS module installs `/etc/mango/config.conf` from `cfg.package` by default (`lib.mkDefault`). That default config binds `Alt+Return` to `foot` and `Alt+Space` to `rofi` — install those tools or provide your own `~/.config/mango/config.conf` (or `config.toml`) before logging in.
- **Portals & capture:** `nix/nixos-modules.nix` and [`assets/mango-portals.conf`](../assets/mango-portals.conf) configure `xdg-desktop-portal-wlr` and `xdg-desktop-portal-gtk`, but `ScreenCast` and `Screenshot` portals do **not** work yet because capture protocols are unimplemented.

Build first, then test activation before making it your boot default:

```bash
nixos-rebuild build --flake '/etc/nixos#<host>'
sudo nixos-rebuild test --flake '/etc/nixos#<host>'
```

With `nixos-rebuild test`, rebooting restores the previous default generation if anything goes wrong. Only run `sudo nixos-rebuild switch --flake '/etc/nixos#<host>'` after verifying login, runtime behavior, and logout. See the [NixOS manual on changing the configuration](https://nixos.org/manual/nixos/stable/#sec-changing-config).

#### DankMaterialShell in a Mango session

You can reuse an existing `dms` (DankMaterialShell) installation and preferences alongside Mango Rust. Note that a niri-specific `dms.service` starts only in niri. To launch DankMaterialShell in a standalone Mango session, configure Mango's environment and startup in your Mango config (use one startup method per session; see [DMS process management](https://duxlabs.dev/docs/dms/cli-process-management)):

```ini
env=XDG_CURRENT_DESKTOP,mango
env=XDG_SESSION_DESKTOP,mango
env=XDG_SESSION_TYPE,wayland
exec_once=env -u NIRI_SOCKET dms run
bindn=SUPER,t,spawn,kitty
bindn=SUPER,space,spawn,dms ipc call spotlight toggle
bindn=SUPER+SHIFT,e,quit
```

Validate with `mango -p -c /path/to/config.conf`, verify `dms` and `qs` are on the session `PATH`, and test nested first. For Dux Night Light, use a native session and check `dms ipc call night status`. Gamma control requires a usable DRM gamma ramp and one exclusive controller per output. Physical toggle and restoration need verification on each driver. Output management, screen capture, production session locking, and niri-specific workspace/overview controls are expected limitations right now ([DMS compositor setup](https://duxlabs.dev/docs/dms/compositors)).

---

## Building from Source with Cargo

Non-NixOS Linux distributions are supported via Cargo source builds (no distribution-specific binary packages exist for Mango Rust).

### Prerequisites

From [`Cargo.toml`](../Cargo.toml) and [`nix/default.nix`](../nix/default.nix):

- **Rust toolchain:** Rust `1.90` or newer (Edition `2024`, locked dependencies via `Cargo.lock`)
- **Build tools:** a C linker (`cc`) and `pkg-config`
- **System development libraries:** `wayland`, `wayland-protocols`, `libdrm`, `libgbm`, `libglvnd` / `mesa` (EGL and GLES), `libinput`, `seatd` (`libseat`), `udev`, `libxkbcommon`, `cairo`, `pango`, `glib`, `pixman`, `dbus`
- **Optional XWayland support (`xwayland` default feature):** `xwayland` binary plus X11/XCB headers (`libx11`, `libxcb`, `libxcursor`, `libxi`, `libxrandr`, `libxkbcommon-x11`)

### Ubuntu 24.04 build dependencies

[`.github/workflows/rust.yml`](../.github/workflows/rust.yml) builds and tests Mango Rust on Ubuntu 24.04 with these packages:

```bash
sudo apt-get update
sudo apt-get install -y \
  libcairo2-dev libdrm-dev libegl-dev libgbm-dev libgl1-mesa-dri \
  libglib2.0-dev libinput-dev libpango1.0-dev libpixman-1-dev \
  libseat-dev libudev-dev libwayland-dev libx11-xcb-dev \
  libxcb-composite0-dev libxcb-res0-dev libxkbcommon-dev \
  libxkbcommon-x11-0 pkg-config xwayland
```

To also run the nested Xvfb smoke suite (`rust/smoke-test.sh`), install `wayland-utils weston xauth xterm xclip wl-clipboard xvfb`.

### Compile and run

Clone the repository and build with `--locked`:

```bash
git clone https://github.com/B-Shinchan/mangowm-rust.git
cd mangowm-rust
cargo build --locked
```

This builds `target/debug/mango`, `target/debug/mango-rust`, `target/debug/mmsg`, and `target/debug/mangonag`. Pass `--release` for optimized binaries in `target/release/`, or `--no-default-features` to build without XWayland:

```bash
cargo build --release --locked
# Without XWayland:
cargo build --release --locked --no-default-features
```

Run tests and nested checks before installing or running natively:

```bash
cargo test --locked
cargo test --locked --no-default-features
./target/debug/mango -p -c assets/config.conf
./target/debug/mango --nested -c assets/config.conf -- kitty
```

If you install manually outside Nix, [`nix/default.nix`](../nix/default.nix) expects the following assets if you want display-manager/systemd/portal integration:

- [`assets/mango.desktop`](../assets/mango.desktop) -> `/usr/local/share/wayland-sessions/mango.desktop` (or `/usr/share/wayland-sessions/`)
- [`assets/mango-portals.conf`](../assets/mango-portals.conf) -> `/usr/local/share/xdg-desktop-portal/mango-portals.conf`
- [`assets/mango-session.target`](../assets/mango-session.target) -> systemd user unit directory
- [`assets/config.conf`](../assets/config.conf) / [`assets/config.toml`](../assets/config.toml) -> `/etc/mango/` (or `~/.config/mango/`)
- [`assets/mango.svg`](../assets/mango.svg) -> icon theme `hicolor/scalable/apps/`
- [`mmsg/mmsg.1.in`](../mmsg/mmsg.1.in) and [`mangonag/mangonag.1.in`](../mangonag/mangonag.1.in) -> `man1/` (substituting `@VERSION@`)
