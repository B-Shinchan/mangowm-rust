# Mango Rust

Mango Rust is an experimental Wayland compositor built with [Smithay](https://github.com/Smithay/smithay). It brings the tag-based desktop, tiling layouts and configuration of [MangoWM](https://github.com/mangowm/mango) to native Rust. The compositor, IPC client and notification utility share one Cargo package and forbid unsafe code in first-party Rust.

**Alpha software.** Native sessions have run on NixOS with AMD graphics. The port targets Mango 0.19.15 and remains incomplete. Keep a working desktop available and start with a nested session. Screen sharing, screenshots through the portal and production session locking are unavailable.

[Installation](docs/installation.md) · [Quick start](docs/quick-start.md) · [Troubleshooting](docs/faq.md) · [Port inventory](docs/port-inventory.md) · [Documentation](docs/index.md)

## Try it inside your current desktop

Run these commands from the repository root on a Linux desktop with Nix flakes enabled. Replace `foot` with a terminal installed on your system. Review the [sample configuration](assets/config.conf) before launch, including the commands it starts.

```sh
nix develop
cargo build --locked
./target/debug/mango -p -c assets/config.conf
./target/debug/mango --nested -c assets/config.conf -- foot
```

With the nested window focused, use **Ctrl+1–9** to switch tags, **Super+N** to cycle layouts and **Super+M** to quit. Your host desktop may intercept some shortcuts.

## What works today

| Area | Available | Still in development |
| --- | --- | --- |
| Desktop | 14 selectable layouts, per-output tags, directional focus, floating, global and overlay windows, fullscreen, maximize and minimize | Exact geometry in edge cases, window groups, swallowing and overview |
| Input and configuration | Keyboard, mouse and wheel bindings, XKB, [tiled dragging, snapping and cursor themes](docs/configuration/miscellaneous.md#focus--input), configuration checks and reload | Full gesture, device and monitor rule coverage |
| Applications | Wayland, optional XWayland, layer-shell panels, primary selection and clipboard bridging | Broader X11 compatibility, capture and complete shell integration |
| Rendering | DRM/KMS and nested rendering, rounded corners, inset tiled borders, animated tiled movement and resizing, [opening slides, zooms and fades](docs/visuals/animations.md), focus transitions and [wallpaper blur](docs/visuals/effects.md#blur) | Layer and live background blur, remaining geometry transitions and multi-display hardware validation |
| Utilities | JSON queries, watches and dispatch through `mmsg`, layer-shell notifications through `mangonag` | Full CLI and IPC parity |

The [source inventory](docs/port-inventory.md) separates implemented paths from runtime evidence. See the [engineering log](docs/ENGINEERING-LOG.md) for tested revisions and hardware limits.

## Architecture

| Component | Entry points |
| --- | --- |
| Native DRM/KMS, GBM/EGL and libinput | [Native backend](rust/backend/native.rs) and [devices](rust/backend/devices.rs) |
| Nested Wayland or X11 window | [Winit backend](rust/nested.rs) |
| Shared window state and scene | [Desktop](rust/desktop.rs), [layouts](rust/layout.rs) and [render elements](rust/desktop/scene.rs) |
| Client protocols | [Wayland](rust/protocols.rs), [layer shell](rust/layer_shell.rs) and [XWayland](rust/x11.rs) |
| Configuration and commands | [Loader](rust/config/load.rs), [input](rust/input.rs), [dispatch](rust/dispatch.rs) and [IPC](rust/ipc/mod.rs) |
| Companion binaries | [mmsg](rust/mmsg.rs) and [mangonag](rust/mangonag.rs) |

## Installation and dependencies

Use Rust 1.90 or later, a linker and pkg-config. Native dependencies include Wayland, libxkbcommon, libinput, libseat, udev, DRM, GBM, EGL, Pixman, Cairo, Pango and X11/XCB libraries. The default build enables XWayland. Install its runtime separately for Cargo builds.

**NixOS.** Build the package without activating it. The [NixOS module guide](docs/installation.md#add-a-secondary-login-session) explains how to add Mango alongside your existing session and use the host graphics stack.

```sh
pkg=$(nix build --no-link --print-out-paths .#default)
bash rust/test-package.sh "$pkg"
```

**Other Linux distributions.** The [source build guide](docs/installation.md#building-from-source-with-cargo) lists the Ubuntu 24.04 dependencies used by CI. On distributions with equivalent libraries, use `cargo build --locked` and run the binaries from `target/debug/`. Native hardware support varies.

## Configuration

Use `-c FILE` to select a configuration explicitly. Otherwise Mango checks the user configuration directory (`$XDG_CONFIG_HOME/mango` or `~/.config/mango`) and then `/etc/mango`. Within each directory `config.conf` takes precedence over `config.toml`. See the [conf](assets/config.conf) and [TOML](assets/config.toml) examples.

Validate changes with `mango -p -c FILE`. Fix reported errors before reloading with **Super+R**. A warning about an unapplied option means it has no runtime effect yet. The [quick start](docs/quick-start.md) includes a minimal profile.

### Layout shortcuts

The example profile uses **Super+N** to cycle layouts on the current tag. A custom profile needs its own `bind=SUPER,n,switch_layout`. Check for another action on that chord first. With only one tiled client, several layouts occupy the same rectangle. Open three tiled windows on one tag to see the differences. Use `mmsg get all-monitors` to check the active symbol and `mmsg get layouts` for the ordered list.

For direct selection in a conf profile, copy [layout-bindings.conf](assets/layout-bindings.conf) alongside your config and add `source=./layout-bindings.conf` once. The Nix package includes the file under `etc/mango`. Omit any duplicate bindings.

| Hold | Keys and layouts |
| --- | --- |
| Super+Ctrl | T tile, S scroller, G grid, M monocle, D deck |
| Super+Ctrl | C center tile, R right tile, W dwindle, F fair |
| Super+Ctrl+Shift | S vertical scroller, T vertical tile, G vertical grid, D vertical deck, F vertical fair |

## Utilities

From a terminal launched by Mango, use the following commands. For Cargo builds add the absolute path to the build directory to your PATH or invoke the binaries by path.

```sh
mmsg get version
mmsg get all-monitors
mmsg get all-clients
mmsg dispatch setlayout,monocle
mangonag --message 'Mango is running' --type info --timeout 2500
```

Use `mmsg watch tags MANGO-NESTED-1` to subscribe to tag changes in a nested session. Substitute the output name from `mmsg get all-monitors` on hardware.

## Troubleshooting

- If commands cannot connect, check that the terminal inherited `MANGO_INSTANCE_SIGNATURE` from the intended session.
- If a launcher shortcut does nothing, check that its command is installed. The sample uses `foot` and `rofi`.
- If EGL initialization fails on NixOS, check that the package and system graphics drivers use compatible Mesa and glibc versions.
- For portal errors, native recovery and configuration differences, see the [FAQ](docs/faq.md).

## Contributing

Contributors and prospective maintainers are welcome. Useful areas include testing real hardware, reproducing layout differences, reviewing protocols and improving installation guides. Open an [issue](https://github.com/B-Shinchan/mangowm-rust/issues) to coordinate a larger change or offer ongoing maintenance.

Start with [AGENTS.md](AGENTS.md) and the [port inventory](docs/port-inventory.md). Keep patches focused, include regression tests and explain which upstream behavior you compared. Run the checks below in the development shell and include the relevant [isolated integration tests](docs/installation.md#build-and-run-a-nested-test) in your pull request.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --no-default-features
```

### Bug reports and feature requests

Include the commit, distribution, backend, GPU and driver, minimal configuration, reproduction steps, and expected and observed behavior. For a feature request, describe the workflow and link the relevant upstream action or option. Remove credentials, window titles, personal paths and clipboard data before posting logs.

## License and upstream credit

Mango Rust is licensed under [GPL-3.0-or-later](LICENSE). It derives from [Mango](https://github.com/mangowm/mango), copyright © 2025 DreamMaoMao, and acknowledges the upstream work of wlroots, dwl, sway, SceneFX, mwc, dwm and tinywl. The nested backend draws on Smithay’s Smallvil example. Its [MIT notice](rust/LICENSE-SMALLVIL) credits Victor Berger and Victoria Brekenfeld.
