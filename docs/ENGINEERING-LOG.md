# Engineering log

## 12 December 2026 · Recovery

The initial search found no matching Codex rollout or thread in the CLI history database. See the later desktop recovery entry. Recovered the original assignment from the saved project brief, relevant conversation excerpts, workspace handoff and Antigravity report. Verified local 08b73cb and GitHub/detached 6f8e26c share tree 36c496886c75879e4166d8293ca477cf79263fa5. Local origin tracking at ff95995 was stale. No replay or reset required.

The parent workspace holds ANTIGRAVITY-TEST-REPORT.md and logs/verify-6f8e26c/. The build log records passing host tests. The followup3 runner records five passes. Live Niri timed out in weston-resizor (exit 124) and the separate configured-geometry log shows a two-second all-clients timeout. Configure gaps correlate with throttling. No direct swap timing established causality.

## 12 December 2026 · Nested rendering and test environment

Smithay 0.7 calls pre_present_notify on submit. Winit delays requested Wayland redraws while a frame callback is outstanding. Disarm the frame deadline after a Wayland submit and request redraw. Continue polling IPC, input, repeats and idle deadlines. X11 and no-submit frames retain timed scheduling. This limits queued swaps but cannot guarantee a driver call never blocks.

Added D-Bus and libXtst to development shells. In the external workspace runner, remove LD_LIBRARY_PATH for Xvfb and D-Bus, specify the private bus config and restore libraries for Python. Corrected two tag moves to view changes in verify_assignments_2_3.py. These two external files are outside Git.

Cached Rust 1.95 with local linker paths was used because the Nix daemon socket was denied. Cargo fmt, locked offline build, Clippy with warnings denied, login wrapper, Nix parsing and formatting, external shell syntax and Python compilation passed. Both local VT profiles passed mango -p. Each locked suite passed 109 core, one mangonag and three mmsg tests. XDG, panel, clipboard and mmsg watch tests failed with EPERM. The frame clock regression passed in both suites. Clean Xvfb and D-Bus attempts failed at socket binding. No test assertions were relaxed.

## 12 December 2026 · Desktop conversation recovered

A second read-only search found the ChatGPT desktop catalog entry for “Rust Port Continuation” and two matching cached conversation responses. The earlier session-file search missed them. The snapshots include the original engineering assignment and final handoff but have no overlapping message IDs. Treat coverage between them as incomplete. Keep private transcripts and identifiers out of Git.

- An early native probe at 99e6b84 reported libseat EPERM opening /dev/dri/card1 while the existing desktop was active. It stopped before scanout. This is historical evidence of denied device access, not a diagnosis of an independent greeter or spare-VT login. Record seat ownership and the first failing initialization stage on the next controlled run.
- The previous session ended at 6f8e26c after the confinement, selection, output recovery, input and login work. It cited [CI run 48980895742](https://github.com/B-Shinchan/mangowm-rust/actions/runs/48980895742) and assigned independent detached verification to Antigravity. The subsequent host report covers that revision. Do not repeat its baseline as a new milestone.
- The assignment prioritizes an installed native session and protects the working fallback. Production locking, portal capture, physical GPU recovery and shell login remained open. The newer nested pacing change still needs its own host evidence.

## 12 December 2026 · Consolidation on main

Merged 88bc723 and 48c61f8 as aff4d3c. Resolved 15 conflicts, retaining the native backend and bringing window rules, per-tag borders, keyboard layout cycling, input aliases, swipe and lid bindings, sloppy focus and shadow rendering into the shared implementation. Preserved duplicate local history with the local archive tag. Verified ancestry of all five secondary GitHub heads and deleted them with exact tip checks in 349e38d. Removed the temporary workflow in f0b1c0d. Both local repositories now track main only.

The merged tree passed GitHub Rust CI. Locally, configuration checks passed for both examples, the isolated profile and the Niri-style profile. Both examples report 85 unapplied keys. Socket restrictions still affect four local tests per suite.

## 12 December 2026 · Installation checks

f0b1c0d protects the shared activation environment if the replacement desktop check fails during cleanup. The mock login test passed. Added an installed-package check and a Nix CI job. The workspace candidate uses the Git archive NAR hash and commit timestamp. Its second target uses extendModules to enable the Mango entry without changing the base. Cached NixOS module evaluation confirmed the expected session lists and Niri greeter. Full host builds remain blocked here by daemon access. No generation was activated.

The workspace launcher now checks for an active text VT, resolves the host package directly, validates the profile and isolates HOME. Graphical and non-VT rejection checks passed. Physical DRM and input devices were unavailable.

## 12 December 2026 · Native seat startup

The previous startup assigned libinput before confirming seat activation and ignored the outcome of a single 150 ms dispatch. The native loop now waits up to five seconds for libseat before enumerating input and opening DRM devices. It propagates dispatch errors, honors termination and gives a separate timeout diagnostic. The deadline is an engineering choice awaiting real login measurements. This does not override permissions or establish the cause of the historical DRM denial.

Delayed activation, interruption, timeout and error tests passed in both feature sets. Each restricted run passed 120 of 124 tests with the same four EPERM failures. Build, formatting, strict Clippy and login mocks passed. The candidate Home Manager extraConfig evaluated separately and passed the compositor config check. Test the pinned package from a spare VT before using the secondary greeter option.

## 13 December 2026 · Native login and clipboard

Generation 219 booted. The service PATH excluded qs, so DMS repeatedly exited. The runtime drop-in restored DMS at 00:42:47 IST and host configuration now includes system and user binaries. Monitor and geometry evidence is in the workspace desktop-repair log. DMS still reported empty output management and missing background effects.

Added focused X11 selection requests and Wayland forwarding for clipboard and primary on main. Strict Clippy and feature-off check passed. Default suite passed 120 tests with four socket EPERM failures, including the clipboard test. New two-way Xvfb checks await a socket-capable host. Installed 336e71c lacks these changes.

### 13 December · Native controls and rendering

User confirmed wallpaper, launcher and workspace switching. The controls log captured one X11 and two Wayland windows. Home Manager source now sets sloppy_focus=0 and binds layout switching. The loaded runtime overlay is temporary. DMS requested border_radius=14. Implemented shared physical-pixel clipping of content, dim and border, preserving separate popup trees. Added focus_window_or_workspace and skipped monitor/taskbar snapshots for ungrabbed pointer-only batches in click-focus mode.

Default tests passed 126 of 130. The four failures hit EPERM opening sockets. Strict Clippy, offline build and feature-off check passed. Layout selection and clipping math have unit coverage. Cross-protocol clipboard, visible corners, motion latency and live geometry need testing of the new binary.

## 13 December 2026 · Host navigation and clipboard regression

Recovered relevant desktop cache excerpts including the later migration handoff. The recorded 0ef1daf host run finished successfully. Verified GitHub main at 336e71c, pushed the validated successor and checked the remote tip. Live IPC showed HDMI-A-2, 1920×1080 at 60 Hz, tile on tag 1, Kitty on Wayland and an X11 client. DMS and cliphist were active. The live executable has no selection bridge. No session restart.

The previous package failed the minimized-only tag regression, returning to tag 1 despite a zero client count. Navigation now builds one occupancy mask per query, excluding hidden scratchpads as in C. IPC urgency excludes them too. Restored warp_cursor on direction, stack, window-or-workspace and monitor focus with grab, lock, drag and constraint checks. Stack focus avoids repeated full window scans.

Both locked suites passed 131 tests each, strict Clippy, formatting, login mock and flake evaluation passed. The debug binary could not use the host Mesa due to a GLIBC_2.43 dependency. The local Mesa 26.1.8 EGL vendor allowed nested Xvfb testing in landscape and portrait. Added a multiline clipboard replacement and reread with X11 unfocused. Logs outside Git under logs/nav-*. Native acceptance remains pending.

## 13 December 2026 · Directional movement

At c887164 the nested three-client test reproduced a fullscreen exchange changing the client order. Matched the C exception for scroller layouts on move and exchange. Movement tracks the original ID after reordering and warps to the new geometry if enabled. Tested Super held across tag changes, four Super+Ctrl layout shortcuts and backslash cycling through all 14 layouts on one tag.

Both feature sets passed 132 tests each, strict Clippy, format and login checks passed. One nested run failed on X11 clipboard transfer before movement. A traced rerun passed both screen orientations including protected fullscreen and maximized ordering, move right and left, cursor position and the repeated clipboard test. Keep clipboard intermittency open until reproduced and understood. See logs/move-{before,after,trace,suite}.log.

## 13 December 2026 · Native event loop

Ten nested clipboard replacement rounds passed after the earlier intermittent transfer failure. The temporary relay also passed a separate three-copy test with a long Unicode payload on disposable displays. Live 336e71c IPC samples (20 queries per topic) had medians between 0.98 and 1.64 ms for clients, monitors, tags and layers during a build. These are request timings only.

Reused the libinput and IPC event allocations, retained held keysyms until repeat deadlines and removed duplicate native watcher snapshots after IPC dispatch and on idle ticks. The click-focus shortcut remains disabled during repeats. Both locked suites passed 132 tests, including paused input and queue capacity, plus strict Clippy, format and login mocks. No physical latency improvement claimed. Host package testing targets 4de3038 separately.

## 13 December 2026 · Synchronized views and developer EGL

Compared bind_to_view, view_shift_tag and client_switch_view with dispatch parsing. Rust validated the trailing integer and discarded it. View and tag actions now carry Active or All through IPC and bindings. Resolve the destination once on the active monitor, including previous-view navigation. Other mapped outputs follow without acquiring focus. A direct tag command on an empty output changes view as in upstream tag_client. Both feature configurations passed 133 tests each, including two synthetic monitors, binding and IPC parsing, and range checks. Strict Clippy, login mock and formatting passed. Physical multi-monitor testing is outstanding.

The standalone Nix build uses older glibc than the native shell's exported Mesa. LD_DEBUG confirmed a failed GLIBC_2.43 lookup. The dev shell now selects its paired driver when inheriting a single Nix Mesa path. Non-Mesa paths and explicit vendor lists remain untouched. The standalone package built from the navigation source passed the package checks. With inherited EGL cleared it also passed isolated keyboard tests using the host bindings and DMS styling with startup and spawn actions removed, three Wayland clients, direct layout keys, a full cycle and movement between tags. See logs/profile-check/nav3.log. This did not exercise the live GPU or DMS process.

Flake evaluation and both nested Xvfb orientations passed using the development shell without a manual Mesa override. See logs/scope-{suite,nix,smoke}.log.

## 13 December 2026 · Detached native build and stack navigation

Built NixOS from 9c6c1e4e9f981987c0abeb7960b77540a046ba69. System h50x68gbhnq5mnk3n59l9iz0wfvs0p66, package lzbls0b21sv6l3hgikny5chg3ay34742. No activation. Both packaged Xvfb orientations passed. The host binding profile with startup commands removed cycled 14 layouts with three clients and switched and moved tags. Pixel sampling verified four rounded corners, focus colors and dimming. These checks do not measure KMS or establish geometry parity. CI passed.

Development checks included ten repeated UTF-8 transfers and three isolated cliphist round trips. The external regression runner clipped a 1280×800 surface on its small default Xvfb screen. Specifying 1600×1000 fixed the affected checks, including pointer confinement, focus, decorations, primary selection and experimental single-output lock. Keep production locking gated. DMS still reports missing gamma control and background effects.

Upstream cec51465 adds stack-only focus navigation. Count visible tiled masters before sorting by scroller position, allow floating targets and preserve focus when no other target qualifies. Tested forward, reverse, wrap and two master slots after 9c6c1e4. Both feature sets passed 133 tests each, formatting, strict lint, login checks and both nested smoke screens. See stack-suite.log and stack-smoke.log in workspace logs. The installed session has none of these new changes.

## 13 December 2026 · Live generation 221 and focus transitions

Booted and current system h50x68gbhnq5mnk3n59l9iz0wfvs0p66 matches running package lzbls0b21sv6l3hgikny5chg3ay34742 (9c6c1e4). DMS active, temporary relay inactive. Read-only IPC reported two tiled Wayland clients, widths 1054 and 854, height 1038. Startup logged a DRM master warning, old mode blob cleanup failure and XWM GetGeometry BadDrawable. No causal link to input lag established. No live clipboard data or synthetic input used.

Added focus opacity, border and dim transitions. Native outputs continue after a flip or schedule one wake on an unchanged first sample. Nested drawing honors host throttling. Compared 32,032 samples with C common.c (maximum absolute difference below 0.000002). Nested 600 ms linear transitions showed intermediate and final pixel values with rounded corners intact. Both smoke orientations passed. First suite exposed an obsolete expectation for shipped curves. Both assets specify final Y 1.0 while the built-in default is 0.99. Retained both values and updated the explicit fixture. See workspace logs/focus-compare, focus-retest.log and focus-smoke.log. Default focus duration remains zero.

## 13 December 2026 · Opening fades and decoration rules

Match C opening opacity by capping fade progress at the current focus opacity. Reset on map and respect no_animation, no_fade_in and no_radius. Count visible ordinary and floating clients separately for single-client and monocle behavior. Both feature sets passed 136 tests each, strict Clippy, formatting, login mocks and both smoke screens. Isolated 1400 ms linear opening showed red channel 101, 169 then 255 on a white client. Both suppression rules produced immediate white. Changing single and monocle radius options through IPC changed all four corners. Focus transitions still passed after enabling fades. No changes applied to the active generation.

## 13 December 2026 · Event deadlines and IPC cleanup

An isolated partial request remained connected after seven seconds without a second accept. Both loops now wake for the earliest request or reply expiry. Watches survive, and cleanup scans only when due. The same probe observed EOF after 5.0003 seconds. Both smoke runs exercised this and the next tag notification. Replaced native 16 ms polling with earliest input, DRM resume, connector, IPC, key repeat or idle deadline. Frame timers, page flips and session events remain calloop sources. No live performance claim. Passed 137 tests in each feature suite, strict Clippy, formatting, login wrapper, both smoke orientations and x86_64 flake evaluation.

## 13 December 2026 · Layer-shell opening fades and live portal diagnosis

Matched layer map timing and bottom/background exclusions in src/manage/layer.c and src/animation/layer.c. Both profile formats apply ordered namespace rules, no_animation and opening none or fade. Other layer effects still report unapplied. The current host profile check returned no unapplied entries. An initial probe started before linking finished and sampled the previous binary. Repeated with the new build and again after the final rebuild. Mangonag pixels showed an intermediate top layer, immediate bottom, immediate suppressed and none cases and re-enabled fade on a later matching rule. Both 138-test suites, strict Clippy, formatting, login mock and both nested smoke displays passed.

The acef5f5 development regression also passed examples, confinement, primary selection, idle, mouse routing and single-output experimental lock. No physical or multi-output lock acceptance. Live generation 221 has PipeWire and WirePlumber, but xdg-desktop-portal-wlr logged neither ext_image_copy_capture nor wlr_screencopy. Confirmed absent in registry. No real screen content captured. Smithay 0.7 mutable SHM callback supplies a raw pointer. Preserve the first-party unsafe prohibition and verify shielding before exposing a capture path.

## 13 December 2026 · Generation 222 shutdown

Booted b9miknvqgy87cscsrfjrmm674ny2an8q (acef5f5). Current desktop Niri. The Mango journal recorded a permission failure restoring atomic state just before logout. Smithay retains the DRM device through its event notifier. The old exit path cleared backends without unregistering the notifier, and the libseat descriptor never went through Session::close. Teardown now removes the notifier before dropping outputs, returns the original descriptor to libseat, and unwinds render node registration on setup errors. A causal fix for the journal error requires hardware retesting. Both 140-test suites, strict Clippy, formatting, login mocks and two nested orientations passed. No system activation.

Assigned independent Hydrogen jobs in detached local clones of 89a69ab. The first headless README run could not prompt for command permission. Retried using file edits and Codex-owned verification. Integration remains on main.

## 13 December 2026 · Input and tiled rendering through 869d665

The active machine changed from Niri to native Mango on generation 223. Read-only IPC returned HDMI-A-2 with tag 1 and tile selected. The running jg6zbfn0 executable matches the earlier 336e71c verification record. Startup logged DRM master and old mode blob warnings. No host modification, session transition or live input injection.

Hydrogen delivered ten of twelve scoped assignments. The scroller and Dwindle jobs returned quota errors. The prompts and reports remain in the parent workspace under hydrogen. Reviewed and adapted docs, variables, colors, CLI and package checks. Reduced the lifecycle harness, corrected the proposed unequal-grid-gap behavior from the C source and retained dependencies pending stronger evidence. The Winit backend filters host repeats already. The old package failed direct group selection and the old pointer path failed the unbound wheel and mid-click release cases. The replacements at 53eddcc and ef730af passed three private Xvfb runs.

Compared upstream ab8446d with da23e6c. See port-inventory.md. The first motion prototype moved origins while widths jumped. Pixel sampling exposed it. The revised version scales subsurfaces and keeps the outer border anchored through a reversal. The first config test expected the default move curve instead of the explicit curve in both assets. Updated that fixture, retaining the independent equality check. Both locked configurations passed 148 library, 7 mangonag and 11 mmsg tests each, strict Clippy, formatting and login mocks. Three clients cycled all 14 layouts via configured shortcuts. Nested smoke passed at 1280×800 and 954×1038. With animations disabled, toggled borders and exercised widths up to 200 in six layouts. Logs in the parent workspace include final-motion.log, final-motion-smoke.log, motion-frames.log, motion-off.log and profile-active.log. These runs used the development build. No hardware performance or parity claim.

## 13 December 2026 · Wallpaper blur at e8c2327

Rechecked profile shortcuts in a private nested session. Forward and reverse focus cycling passed in all 14 layouts, as did all nine tag keys, relative tag changes, directional navigation, movement, master resizing, minimize/restore, maximize, fullscreen and floating toggles. See profile-keys.log. The earlier 1d53350 Nix package passed asset and nested lifecycle checks. The NixOS build with a temporary override also completed and retained Niri. The active generation stayed unchanged.

Implemented single-pass optimized wallpaper blur in the shared GLES path for native and nested rendering. The first fixed-delay test sampled before presentation. A contrast-only test could mistake a black fill for blur. Added a broad edge, outside-window and restoration checks. Fixed Smithay 0.7's exact shader variant marker and bound the nested EGL surface after preparation. The final software-rendered probe measured stripe standard deviation 81.5 → 0.59 → 81.5, retained an intensity gradient from 0 to 163 and kept the exterior at 127.5. This measures synthetic pixel values, not frame rate.

Verification logs in the parent workspace include blur-debug2.log, blur-life2.log, blur-suite.log and blur-smoke.log. Both feature configurations passed 149 library, 7 mangonag and 11 mmsg tests each. To repeat the optional pixel regression, put swaybg and weston-resizor on the development shell PATH and set MANGO_TEST_BLUR=1 when running rust/test-nested-lifecycle.sh with the two built binaries. An attempt to include swaybg in the offline development shell triggered unrelated dependency builds. Reverted that shell change and used a separately cached swaybg. Native GPU and real shell blur still require verification.

## 13 December 2026 — Layout selection on generation 224

Confirmed the native process matches the 77f6507 candidate. One tiled terminal occupied the active tag. Its Home Manager profile bound upstream Super+N to a shell action and supplied four direct layout keys. Restored the upstream chord locally, retained Super+backslash, moved notifications to Super+Alt+N and loaded the validated profile via IPC without restarting. Tested the packaged 77f6507 input path on a private Xvfb display with a sanitized copy of the updated configuration, three Wayland clients, all 14 direct selections, both complete cycles and tag transfers. No synthetic input was sent to hardware.

Compared 0.19.15 arrange.c, horizontal.c, vertical.c and bind.c. Corrected Deck symbols and multi-master geometry, the centered lone stack and Grid margins. Added a packaged optional shortcut file, held-modifier regression and expanded IPC geometry and cycle tests. Both feature suites passed 151 library, 7 mangonag and 11 mmsg tests each. Formatting, strict Clippy and login mocks passed. The first debug smoke launch lost its EGL vendor path. Retaining the development shell EGL setting passed both 1280×800 and 954×1038. See parent logs layout-direct.log, layout-suite.log and layout-smoke2.log. The new binary still needs physical verification.

## 13 December 2026 — Native gamma control and client opening transitions

The 87ebf5c host build passed package checks, both smoke sizes and direct layout selection. Three color-coded Kitty clients passed 40 rendered position samples and 42 focused-window checks in isolation. Switching the sanitized configuration in a running nested session retained the current tag, per-tag layouts and a custom cycle.

Dux Shell 2.1.2 on generation 224 reported no gamma control. A read-only DRM query found 256 entries on the active CRTC. Implemented the native wlr gamma manager with same-UID access, exclusive ownership, bounded positional reads and restoration on release, pause and removal. The first compile found a misplaced resume call, corrected before testing. A real Wayland client exercised a test ramp sink. No physical gamma write was attempted.

Compared open geometry against 0.19.15 src/animation/client.c and the defaults in option_defs.c. Opening now has its own timing, slide and centered zoom geometry, per-window overrides and immediate mode. In an isolated display, sampled Kitty pixels moved from the upper edge, expanded around the center, or stayed fixed with animations disabled. Both feature suites passed 156 library, 7 mangonag and 11 mmsg tests each. Strict Clippy, formatting, login mocks and both nested orientations passed. See open-suite.log, open-smoke.log, opening-pixels.log and gamma-test.log in the parent logs. Native assessment remains pending. Twelve independent follow-up assignments are prepared for Hydrogen, with no new launch this round.

### 13 December 2026 · Tiled resize and directional floating commands

Compared the C resize paths in arrange.c, pointer.c and bind.c against Rust. The previous bound resize converted a tiled client into a float and keyboard resize skipped static layouts. Route both through per-tag geometry, retain Dwindle split grabs and support smart floating commands. Reviewed the Scroller, Dwindle, tag and mmsg work in 4c3b3a3, followed by mangonag and installed package tests.

Strict Clippy, formatting, 191 tests per feature configuration, login wrapper tests and XWayland smoke at 1280×800 and 954×1038 passed. An initial pointer run used an older binary during compilation. The completed binary passed isolated three-client resize dispatch and pointer checks for all layouts including Monocle invariance. Installed checks accepted the previous package and rejected a fixture missing its desktop entry. No physical input or frame pacing acceptance on the new binary yet.

### 13 December 2026 · Primary tag motion

Compared src/animation/tag.c with the scene and arrangement paths. Each output remembers its last arranged view. Leaving windows lose input immediately and remain renderable for the slide. Incoming windows start offscreen and rapid reversals use the last displayed geometry. Shared windows bypass tag motion. Config now applies the axis, duration and curve. A regression initially expected built-in defaults instead of the shipped 350 ms and custom curve. Corrected the fixture and retained the CONF/TOML equality assertion.

Both locked suites passed 192 tests each, along with formatting, strict Clippy, login isolation, and landscape and portrait nested smoke. Sampled horizontal and vertical border positions under Xvfb through departure, arrival and reversal. Physical frame pacing, overview, close snapshots and forced opening directions still need work.

### 14 December 2026 · Keyboard locks and Grid/Fair sizing

Verified generation 226 running b739780. Its Deck view had two tiled windows. Compared upstream keyboard.c, arrange.c, horizontal.c and vertical.c. Gemini 4 Hydrogen independently confirmed the asymmetric Fair and Grid divider discrepancies in a detached read-only comparison. Native LED updates now follow seat changes, device additions and resume. Per-client physical track weights restore Grid heads and Fair survivors on reorder.

Formatting, strict Clippy, 195 tests in each feature configuration, login wrapper and two nested smoke resolutions passed. Isolated Kitty received digit 1, End and digit 1 on successive Num Lock states. Tested three-client layout bindings and resize. A seven-client fixture first used 792 usable pixels instead of the reference 784. Matching the usable area gave exactly 329/450, 329/450 and 230/315/230 after a 40-pixel resize. Physical keyboard LEDs, VT recovery and broader layout parity require further verification.

### 14 December 2026 · Cloud development branch

Branch parity/native-runtime starts at 58bf413a. Upstream ab8446d9 through a91b7667 differs only in installation documentation. Retained Smithay and the existing native backend. Compared bind.c, client.c and option_defs.c. Commits 82268f78, 8b2a62e0 and cadfd9b2 cover live trackpad toggling, fake fullscreen, ratio ownership on exchange and scratchpad sizing. Also changed gamma parsing to use fixed-size chunks and created test logs before polling. No independent agent verification.

Rust 1.100.1 on Debian 13. Locked build, formatting, strict all-target Clippy, 201 tests each with and without default features, Nix login wrapper, x86_64 flake check --no-build and actionlint 1.7.7 on rust.yml passed. The full Nix dependency closure required 3737 MiB unpacked before compilation. No package build, hosted Actions run or physical seat test.

Initial Weston client lacked its data directory. Set WESTON_DATA_DIR to the extracted Weston data and used a disposable HOME and private D-Bus. Initial software-rendered runs timed out in the 22-second IPC section. After compilation finished, unmodified deadlines passed at both 1280x800 and 954x1038 with LP_NUM_THREADS=2, LIBGL_ALWAYS_SOFTWARE=1, Xvfb and MANGO_EXPECT_XWAYLAND=1. Included xterm, xprop, wl-clipboard, xclip and weston-resizor. Missing dnd-copy and dnd-none cursor warnings remain. These checks do not establish frame pacing under load.

### 14 December 2026 · Config reload, scratchpads and client integration

Compared upstream a91b7667 with development code ef1bcd26. Verified remote trees for 746495a5, 1d3e64b1 and ef1bcd26. The file inventory covered 204 upstream and 160 Rust repository paths, with 69 shared paths and 45 identical blobs. This comparison does not establish semantic equivalence.

Both locked feature suites passed 203 tests each. Formatting, strict all-target Clippy, actionlint on rust.yml, Nix login helper and x86_64 flake evaluation passed. Xvfb software rendering passed at 1280x800 and 954x1038 with XWayland, xprop, xterm, clipboard tools and weston-resizor. The cursor theme still lacks dnd-copy and dnd-none. No physical tests, hosted CI run, full Nix package build or independent agent review. The new X11 drag path compiled without an interactive grab test.

## 14 December 2026 · Window state, drag placement and cursors

Compared C 0.19.15 at `ab8446d9` with C main `a91b7667`. Only installation documentation changed. On the Rust development branch, `6ef6c886` covers global and overlay state, `941e3562` implements tile drops and snapping, `18bf4302` adds shared cursor rendering and `7e7eaef3` honors floating resize corners and warps. The nested backend keeps absolute motion relative to the logical grab without warping the host mouse.

On x86_64 Linux, the final locked default and no-default-feature suites each passed 210 tests. Formatting, strict all-target Clippy, the locked build, login wrapper, actionlint and x86_64 flake evaluation passed. The private pointer fixture sampled actual framebuffer pixels and checked IPC geometry. Both 1280×800 and 954×1038 Xvfb smoke runs passed with software rendering, Wayland clients and XWayland. An earlier smoke run timed out during compilation. Final runs were sequential with the original timeouts. Weston reported missing drag-and-drop cursor aliases.

Hosted CI was not run. The Nix dry run listed 3737 MiB of store downloads after unpacking, more than the available space before building. No physical GPU, VT, live login, touchpad, hardware hotplug or desktop-shell acceptance was performed. No external test assignment was delivered.
