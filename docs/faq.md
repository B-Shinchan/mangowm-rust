---
title: FAQ
description: Frequently asked questions, limitations, and troubleshooting for Mango Rust.
---

### Is Mango Rust ready for daily or production use?

No. Mango Rust (`0.1.0-alpha.1`) is a pre-release alpha port of upstream Mango `0.19.15` and is **not** at feature parity or production-ready. Core tag/layout management, bindings, `mmsg` IPC, `mangonag`, and nested Winit execution are active, while native hardware multi-monitor/hotplug/VT recovery, capture, production session locking, blur, and full animations remain incomplete or under verification. See [Scope and Status](../README.md#what-works-today) and the [port inventory](port-inventory.md).

---

### Why do screenshots, screen sharing, blur, or session locking not work?

Those subsystems are not yet ready in Mango Rust:

- **Screen capture & portals:** `ext-image-copy-capture-v1` and `zwlr-screencopy-manager-v1` are not published yet, so `xdg-desktop-portal-wlr` fails to find a capture backend for ScreenCast and Screenshot requests.
- **Session locking:** `ext-session-lock-v1` in [`rust/protocols/lock.rs`](../rust/protocols/lock.rs) is disabled by default and gated behind `MANGO_TEST_SESSION_LOCK=1` strictly for isolated disposable testing. Do not rely on it to lock a live session.
- **Blur and animation** work for selected effects. [Wallpaper blur](visuals/effects.md#blur) needs a background-layer wallpaper and a translucent window. Tiled position and size transitions, opening slides, zooms, fades and focus changes are implemented. Layer blur, live backdrop sampling and full tag transitions remain pending.

---

### Why does `mango -p` reject my upstream Mango config or warn about `unapplied_options`?

Upstream C Mango `0.19.15` parses numbers with `atoi`/`atof` (coercing bad tokens to `0`) and silently clamps out-of-range settings. Mango Rust intentionally rejects malformed numbers, out-of-range values, unknown keysyms or modifiers, malformed `spawn` quoting, empty TOML binding actions (`"MOD+K" = ""`), and binding conflicts with exact `file:line` error diagnostics.

If a valid upstream option parses cleanly but prints in the `unapplied_options` summary, that key is recognized by the schema but its runtime subsystem is not yet wired. See the [port inventory](port-inventory.md) for current option and subsystem status.

---

### Where does Mango Rust look for configuration files, and how do `.conf`, `.toml`, and `source` work?

Mango Rust checks paths in this order:

1. `-c FILE` / `--config FILE`
2. `$XDG_CONFIG_HOME/mango/config.conf`, then `$XDG_CONFIG_HOME/mango/config.toml` (or `~/.config/mango/config.{conf,toml}` if `XDG_CONFIG_HOME` is unset)
3. `/etc/mango/config.conf`, then `/etc/mango/config.toml`

If a config file has no `.conf` or `.toml` extension, Mango Rust skips leading `#` comments and whitespace and treats it as TOML if the first non-comment character is `[` (matching upstream format sniffing). Relative `source` and `source_optional` paths resolve relative to the including file's parent directory (following symlinks up to 40 hops for Nix/Home Manager).

---

### How do I test safely without breaking my current desktop session?

1. Run **nested** first (`mango --nested -c /path/to/test.conf -- kitty`) inside your existing Wayland or X11 session, using a temporary directory or explicit `-c` config.
2. When testing **native** DRM/KMS, log in on an unused virtual terminal (`Ctrl+Alt+F<N>`), record your original VT number first (`loginctl show-session "$XDG_SESSION_ID" -p VTNr`), and redirect stderr to a log file.
3. On NixOS, keep your working compositor and fallback session intact, and run `nixos-rebuild build` and `sudo nixos-rebuild test` before `sudo nixos-rebuild switch`.
4. Never run `mango-session` ([`nix/login-session.nix`](../nix/login-session.nix)) manually inside an active desktop user bus, and never enable `MANGO_TEST_SESSION_LOCK=1` on a live session.

---

### How do I recover if a native VT test freezes or fails to start?

Switch back to your primary desktop VT with `Ctrl+Alt+F<N>` (using the VT number recorded before starting), or switch to another text VT to inspect logs and terminate `mango` / `mango-rust` if needed. On NixOS, if you used `sudo nixos-rebuild test`, rebooting returns to your previous default boot generation.

---

### Why do `Alt+Return` or `Alt+Space` do nothing in the default config?

The shipped [`assets/config.conf`](../assets/config.conf) binds `Alt+Return` to `foot` and `Alt+Space` to `rofi -show drun`. If `foot` or `rofi` is not installed, those bindings will fail to spawn. Install those tools or replace them with your preferred terminal and launcher (for example `kitty` and `fuzzel`). Bindings for unimplemented subsystems in the shipped config (such as `Super+Tab` for workspace overview) are also no-ops until those features are ported.

---

### How do I use pipes `|` or shell syntax in `spawn` commands?

`spawn` splits arguments directly without invoking a shell (expanding `~/` and `$VAR`/`${VAR}`), so shell pipes `|`, redirects, and `&&` are not interpreted by `spawn`. Use `spawn_shell` instead:

```ini
bind=SUPER,p,spawn_shell,echo "hello" | rofi -dmenu
```

---

### Why do certain key combinations fail on my keyboard layout?

`bind` resolves keysyms against the configured XKB keymap and matches by **keycode** (`bind`) rather than runtime keysym, while `binds` matches by **keysym** (`binds`) and `code:<N>` matches a raw Linux keycode directly. Run `wev` in a Wayland session to inspect the keycode or keysym your layout produces:

```ini
# Match by raw keycode (e.g., code:24 = q on US QWERTY):
bind=ALT,code:24,killclient

# Or match by keysym:
binds=ALT,q,killclient
```

---

### Why do I get EGL or `GLIBC_*` loader errors on NixOS?

Mixing a standalone flake build of Mango Rust with `/run/opengl-driver` from a different `nixpkgs` revision can fail with missing `GLIBC_*` symbols when loading Mesa. Use `programs.mango.package` or `wayland.windowManager.mango.package` built against your host's `pkgs` (the default in both modules), and set `home-manager.useGlobalPkgs = true` if using Home Manager alongside NixOS.

---

### Can I run DankMaterialShell with Mango Rust?

Partly. Mango Rust provides `zwlr_layer_shell_v1` for panels/launchers and `ext_data_control_manager_v1` / `zwlr_data_control_manager_v1` for same-UID clipboard tools, and you can start `dms` with `exec_once=env -u NIRI_SOCKET dms run` as shown in [DankMaterialShell in a Mango session](installation.md#dankmaterialshell-in-a-mango-session). Native outputs with readable DRM gamma tables support `zwlr_gamma_control_manager_v1` for same-user clients. In Dux Shell check `dms ipc call night status`. A nested instance cannot control the host monitor. Output management, screen capture, production session locking, and niri-specific controls are missing or incomplete.

---

### How do I build without XWayland?

XWayland support is controlled by the default `xwayland` Cargo feature (`Cargo.toml`) and the `enableXWayland` argument in `nix/default.nix`. Build without it using:

```bash
cargo build --locked --no-default-features
```

## Why did a variable in my include path stay literal?

Define variables before the line that uses them, for example `var=theme,dark` followed by `source=themes/${theme}.conf`. Config expansion uses previously defined Mango variables. Unknown names stay literal, and substituted values are not scanned a second time. Use braces before an underscore or another character that belongs to a variable name. Shell expansion in a spawned command is separate.
