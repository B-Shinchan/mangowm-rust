---
title: Quick Start
description: Configuration lookup, validation, nested testing, default bindings, and IPC basics for Mango Rust.
---

For your first run, start **nested** inside an existing Wayland or X11 desktop using an explicit config file before attempting a native TTY session. See the [Installation Guide](installation.md) if you have not built Mango Rust yet.

## 1. Choose or Create a Configuration File

Mango Rust loads the first configuration file found in this order:

1. Explicit `-c FILE` / `--config FILE`
2. `$XDG_CONFIG_HOME/mango/config.conf` then `$XDG_CONFIG_HOME/mango/config.toml` (falling back to `~/.config/mango/config.{conf,toml}`)
3. `/etc/mango/config.conf` then `/etc/mango/config.toml`

If no file exists (and `-c` / `-p` is not used), Mango Rust starts with built-in upstream defaults.

Both `.conf` and `.toml` formats are supported. You can copy the shipped reference [`assets/config.conf`](../assets/config.conf) or [`assets/config.toml`](../assets/config.toml), or start with a minimal test config in `~/.config/mango/config.conf` (or a temporary directory):

```ini
# Minimal starter config (adjust terminal to kitty, foot, alacritty, etc.)
bind=ALT,Return,spawn,foot
bind=ALT,q,killclient
bind=SUPER,m,quit
bind=CTRL,1,view,1
bind=CTRL,2,view,2
bind=ALT,1,tag,1
bind=ALT,2,tag,2
bind=SUPER,n,switch_layout
mousebind=SUPER,btn_left,moveresize,curmove
mousebind=SUPER,btn_right,moveresize,curresize
```

> [!NOTE]
> Mango Rust validates values strictly. Unlike upstream C Mango `0.19.13`, invalid numbers, out-of-range values, unknown keysyms, or empty binding actions cause `-p` validation to fail with exact `file:line` diagnostics. Recognized upstream options whose subsystems are not yet implemented are accepted and listed under `unapplied_options`.

## 2. Validate Your Configuration

Always check your config syntax before launching:

```bash
mango -p -c ~/.config/mango/config.conf
```

(`mango` and `mango-rust` share the same CLI; if running from a source build, invoke `./target/debug/mango` or `cargo run --locked --bin mango --`.)

## 3. Launch a Nested Test Session

Inside an existing graphical session, `--nested` is selected automatically whenever `WAYLAND_DISPLAY` or `DISPLAY` is set (you can also pass `--nested` explicitly):

```bash
mango --nested -c ~/.config/mango/config.conf -- foot
```

Replace `foot` with any installed Wayland terminal (such as `kitty` or `alacritty`). Omit `-- foot` to start an empty nested desktop.

At startup, Mango Rust prints environment values to stdout/stderr, including:

- `WAYLAND_DISPLAY=...` — pass this to launch more Wayland clients from another terminal (for example `WAYLAND_DISPLAY=wayland-2 foot`)
- `MANGO_INSTANCE_SIGNATURE=...` — IPC Unix socket path used by `mmsg`
- `DISPLAY=...` — X11 display when compiled with the default `xwayland` feature and `Xwayland` is installed

For native hardware testing from an unused virtual terminal, follow [Test native hardware from a spare virtual terminal](installation.md#test-native-hardware-from-a-spare-virtual-terminal) and pass `--native`.

## 4. Essential Default Keybindings (`assets/config.conf`)

If you use the shipped [`assets/config.conf`](../assets/config.conf) (or [`assets/config.toml`](../assets/config.toml)):

| Key / Mouse Combination | Action | Notes |
| --- | --- | --- |
| `Alt` + `Return` | Spawn `foot` | Requires `foot` installed (or change the binding) |
| `Alt` + `Space` | Spawn `rofi -show drun` | Requires `rofi` installed (or change the binding) |
| `Alt` + `Q` | Close focused window (`killclient`) | — |
| `Super` + `M` | Quit Mango (`quit`) | — |
| `Super` + `R` | Reload configuration (`reload_config`) | Keeps prior working config if reload fails |
| `Alt` + Arrow keys | Focus window by direction (`focusdir`) | — |
| `Super` + `Shift` + Arrow keys | Move tiled window (`move_client`) | — |
| `Super` + `N` | Cycle layouts (`switch_layout`) | Cycles through enabled/default layouts |
| `Ctrl` + `1`–`9` | Switch to tag 1–9 (`view`) | — |
| `Alt` + `1`–`9` | Move window to tag 1–9 (`tag`) | — |
| `Alt` + `F` / `Alt` + `A` | Toggle fullscreen / maximize | — |
| `Alt` + `\` | Toggle floating (`togglefloating`) | — |
| `Super` + Left drag | Move window (`moveresize,curmove`) | — |
| `Super` + Right drag | Resize window (`moveresize,curresize`) | — |
| `Super` + Wheel Up/Down | Visit previous/next occupied tag | — |

> [!NOTE]
> Shipped [`assets/config.conf`](../assets/config.conf) also includes bindings for upstream features that are still pending in Mango Rust (such as `Super+Tab` `toggleworkspaceoverview`, `Alt+Tab` `overcircle`, `Super+G` `toggleglobal`, `Super+O` `toggleoverlay`, and `Alt+Shift+F` `togglefakefullscreen`). Those parse cleanly without error, and dispatch logs/ignores them until implemented.

## 5. Control Mango Rust with `mmsg` and `mangonag`

Export the `MANGO_INSTANCE_SIGNATURE` printed at startup (it is already set automatically for processes started via `mango -- PROGRAM` or keybindings):

```bash
mmsg get version
mmsg get all-monitors
mmsg get all-clients
mmsg get all-layers
mmsg get layouts
mmsg dispatch setlayout,dwindle
mmsg dispatch view,2
```

Inside a running Mango session, display a layer-shell notification banner with `mangonag`:

```bash
mangonag --message 'Mango Rust is running' --type info --timeout 2500
```

Run `mmsg --help` and `mangonag --help` (or check [`mmsg/mmsg.1.in`](../mmsg/mmsg.1.in) and [`mangonag/mangonag.1.in`](../mangonag/mangonag.1.in)) for full options.

## Next Steps

- [Installation Guide](installation.md) — NixOS modules, DankMaterialShell setup, and source builds
- [FAQ & Troubleshooting](faq.md) — Strict config diagnostics, XWayland/clipboard notes, NixOS EGL issues, and VT recovery
- [Port Inventory](port-inventory.md) — Detailed feature matrix against upstream Mango `0.19.13`
- [Project README](../README.md) — Architecture module map and contribution guidelines
