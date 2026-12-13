---
title: Introduction
description: Documentation hub for Mango Rust, a safe-Rust port of the Mango Wayland compositor.
---

**Mango Rust** ([`B-Shinchan/mangowm-rust`](https://github.com/B-Shinchan/mangowm-rust)) is an experimental, safe-Rust (`#![forbid(unsafe_code)]`) port of the [Mango Wayland compositor](https://github.com/mangowm/mango) built on [Smithay](https://github.com/Smithay/smithay). It targets upstream Mango `0.19.15` semantics (`da23e6ce9eb0a3f13ceb0c609824fe19c815d638` plus follow-ups [`b9406ce`](https://github.com/mangowm/mango/commit/b9406ce4e5d32e4adad23188b1ac53ce6a4a6379) and [`24fbf2e`](https://github.com/mangowm/mango/commit/24fbf2e47652b088f2ea106b9a0cc8648352938b)).

> [!WARNING]
> **Pre-release alpha (`0.1.0-alpha.1`) — not production-ready.**
> Mango Rust is not yet at feature parity with upstream C Mango `0.19.15`. Screen capture, production session locking, layer and live backdrop blur, full animations, overview modes, and full multi-monitor hardware validation are still incomplete or unimplemented. Start with a nested test before trying a native session.

## Public Guides

- **[Project README](../README.md)** — Purpose, architecture with module links, feature status, dependencies, safety, and contribution guide.
- **[Installation Guide](installation.md)** — NixOS flake and modules (`programs.mango`, `wayland.windowManager.mango`), DankMaterialShell notes, and Cargo source builds.
- **[Quick Start](quick-start.md)** — Config file lookup, validation (`mango -p`), first nested run, keybindings, `mmsg`, and `mangonag`.
- **[FAQ & Troubleshooting](faq.md)** — Answers on current limitations, strict config checks, NixOS Mesa/EGL matching, and VT recovery.

## Current Scope at a Glance

- **Working in unit and nested tests:** All 14 layouts (`tile`, `scroller`, `grid`, `monocle`, `deck`, `center_tile`, `right_tile`, `vertical_scroller`, `vertical_tile`, `vertical_grid`, `vertical_deck`, `dwindle`, `fair`, `vertical_fair`), up to 31 per-output isolated tags, `.conf`/`.toml` configs with `-p` validation, key/mouse/axis/gesture/switch bindings, `wlr-layer-shell` panels, rounded corners, borders, dimming, opening fades and focus transitions, `mmsg` IPC, `mangonag`, and optional XWayland.
- **Partial / under verification:** Native DRM/KMS/GBM/EGL/`libseat`/`libinput` hardware scanout, VT resume, hotplug, multi-output scaling, XWayland clipboard bridging, and `window_rule` coverage.
- **Missing / pending:** Screen capture/screenshots (`ext-image-copy-capture-v1`, `zwlr-screencopy-manager-v1`), production session locking (`ext-session-lock-v1` is gated behind `MANGO_TEST_SESSION_LOCK=1` for disposable tests only), layer and live backdrop blur, open/close/tag geometry animations, overview/workspace overview/switcher, window tabs/swallowing, named scratchpads, `inotify` config auto-reload, and DPMS/gamma/HDR protocols.

## Engineering & Status Records

- **[Port Inventory](port-inventory.md)** — Subsystem-by-subsystem mapping against Mango `0.19.15`
- **[Project State](PROJECT-STATE.md)** — Latest host and CI checkpoints
- **[Engineering Log](ENGINEERING-LOG.md)** — Detailed chronological build and test logs
- **[Handoff](HANDOFF.md)** & **[Host Verification](host-verification.md)** — Verification procedures and open hardware items

## Acknowledgements & License

- **License:** [GNU General Public License v3.0 or later (`GPL-3.0-or-later`)](../LICENSE).
- **Upstream Mango:** Ported from [mangowm/mango](https://github.com/mangowm/mango) (Copyright © 2025 DreamMaoMao), which built upon `wlroots`, `dwl`, `sway`, `scenefx`, `mwc`, `dwm`, and `tinywl`.
- **Smithay & Smallvil:** Built on [Smithay](https://github.com/Smithay/smithay), with the nested Winit backend derived from Smallvil ([MIT notice](../rust/LICENSE-SMALLVIL), Copyright (c) 2017 Victor Berger and Victoria Brekenfeld).
