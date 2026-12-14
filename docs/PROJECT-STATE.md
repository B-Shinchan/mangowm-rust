# Project state · 14 December 2026

14 December 2026. Development revision `7e7eaef3` adds global and overlay windows, tiled dragging, floating snap and resize, Xcursor themes and cursor visibility settings. Both 210-test suites passed. The private Xvfb pointer test and landscape and portrait software-rendered runs with XWayland passed. See the [engineering log](ENGINEERING-LOG.md) for limits. The schema still defers 112 global keys and the dispatcher lists 26 pending names including the mouse-specific moveresize path. The shipped CONF and TOML each report 45 unapplied entries. These counts overlap.

14 December 2026. Rust development code ef1bcd26 implements automatic reload, named scratchpads, XDG activation policy, X11 drag requests and two additional client IPC fields. Both 203-test suites and two nested runs passed. 124 global options remain deferred, 28 general dispatcher names remain pending and each example reports 54 unapplied entries. These counts overlap.

14 December 2026. The development branch `parity/native-runtime` at cadfd9b2 adds trackpad toggling, fake fullscreen, scratchpad ratios and slot-preserving exchanges. Both locked suites and two nested runs passed. The shipped CONF still reports 55 unapplied option keys. Keep the existing fallback session. Native GPU, VT, physical input, locking and portal workflows remain unverified or incomplete.

14 December 2026. Generation 226 runs b739780. Keep generation 226 and Niri available. The next build applies startup Num Lock, synchronizes native keyboard LEDs and fixes Grid and Fair sizing across drags and client changes. Check physical keypad output and indicator after login, keyboard hotplug and VT resume. Compare the affected layout with at least three tiled clients. Master swaps, full tag ratio lifecycle, close animations and hardware pacing still need verification.

Earlier checkpoints follow.

13 December 2026. Generation 224 runs 77f6507. The live profile accepted a shortcut update through load_config_file. A separate nested test exercised all 14 direct selections and both cycle keys with three windows. Hardware keystrokes and the new geometry changes still require native validation.

Earlier checkpoints follow.

13 December 2026, later update. The 0.19.15 target includes nested verification of optimized wallpaper blur at e8c2327. The running hardware session still uses 336e71c. Keep both build identities separate.

Current checkpoint, 13 December 2026. Generation 223 is booted. Native Mango runs the jg6zbfn0 package associated with 336e71c. The newer geometry implementation at 869d665 has passed nested tests only. Earlier generation and session notes below are historical.

Generation 222 booted the acef5f5 system. Niri is active. Mango previously ran on this boot and logged a DRM state restore failure during shutdown. The later layer and DRM lifetime changes are outside this system.

The active wlroots portal backend failed at startup because both capture protocols are absent. Main now supports upper-layer opening fades and ordered namespace rules. The system candidate at acef5f5 predates these layer changes.

The source loop now uses explicit deadlines instead of periodic 16 ms wakeups. Physical idle behavior, VT resume, hotplug and presentation timing require the new binary.

The native test candidate is 4de3038. Main also includes the native queue and watcher changes at 125f461 and synchronized monitor views. Do not attribute newer changes to that candidate. See the latest log entries.
13 December movement checkpoint. Both nested orientations and the two 132-test suites passed after the fullscreen movement fix. One earlier clipboard transfer failed. See the log before assessing reliability.

13 December, later host check. Live NixOS and the running executable still use 336e71c. GitHub main advanced to 0ef1daf after the earlier host log confirmed its package, 130 tests and both nested screens. The old session had different X11 and Wayland clipboard contents. A session-only X11 text relay runs outside the repository. No activation. See the newest engineering entry for the navigation fixes.

User confirmed DMS wallpaper, launcher and workspace changes. Click-focus controls loaded live. The Rust update requires a new build before assessing visible rounding, layout behavior or performance.
Generation 219 runs 336e71c on native Mango. The user launched Kitty and another application. Live IPC reported HDMI-A-2 at 1920×1080 and three visible tiled clients. DMS started after a runtime PATH repair. The corresponding /etc/nixos edit still needs a rebuild. The new XWayland selection bridge is local and unverified on hardware. Earlier pre-login reports below are historical.

**Pre-release.** Work only on `main` in B-Shinchan/mangowm-rust. The five other GitHub branches were merged and retired. Read the exact isolated host candidate pin from the workspace candidate flake.lock. See [handoff](HANDOFF.md) and [engineering log](ENGINEERING-LOG.md).

| Scope | Evidence | Limit |
|---|---|---|
| Baseline 6f8e26c | Host ran 116 passing tests per feature set, login helper, three flake outputs, landscape and portrait Xvfb with XWayland | Live Niri timed out |
| Isolated behavior at baseline | Pixel checks, primary selection, confinement, idle inhibition, decorations, single-output test lock, mouse bindings and 10 wheel iterations passed in separate probes | Original combined wheel test failed. DMS registered a layer but reported missing gamma control and an empty output list |
| NixOS candidates at baseline | Host built managed sessions with and without a greeter entry, preserving Niri | Neither activated. No proof of login, GPU scanout, physical hotplug or VT recovery |
| Merged main at aff4d3c | [Rust CI passed](https://github.com/B-Shinchan/mangowm-rust/actions/runs/48989585189) for both feature suites, Clippy, formatting and nested XWayland in both orientations. Local run passed 118 of 122 per suite | Four local socket failures per suite. Native display and live Niri require host tests |
| Managed login at f0b1c0d | Login mock covers replacement session and failed ownership lookup. Isolated module evaluation lists Niri for the base and Mango alongside Niri for the secondary entry | Full host build, activation, login and logout pending |
| Native startup | Both delayed-seat regressions passed in both builds. Local builds passed 120 of 124 tests per feature set. The extracted candidate Home Manager profile parsed without warnings | Four socket tests blocked per suite locally. Physical seat and GPU access require a real VT |

The [inventory](port-inventory.md) is a historical subsystem map. Later evidence above supersedes older test status. Still open are hardware and multi-output validation, shell integration, production locking, screenshot and portal recording workflows, remaining configuration, window management, X11 and protocol differences, and visual effects. DMS and Dux Shell require separate acceptance.
