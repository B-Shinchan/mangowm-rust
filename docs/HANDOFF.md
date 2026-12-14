# Continuation

14 December 2026. Continue from `7e7eaef3` or its documentation successor on `parity/native-runtime`. Keep the fallback session. Review `src/manage/client.c` and `src/ipc/ipc.c` for group membership, group focus and the two swallowing relationships. Implement lifecycle transitions and map, destroy, focus and tag tests before exposing those four missing client fields. Recheck cross-output tiled drops, mixed-scale animated cursors, cursor planes, saved float sizes and X11 title-bar resizing on hardware. Test commands are in [installation](installation.md#verify-mouse-and-cursor-behavior-in-isolation). Overview, capture, lock, monitor controls and the larger Nix build are still open.

14 December 2026. Resume from ef1bcd26 or its documentation successor on parity/native-runtime. Keep the working fallback session. Exercise physical multi-output scratchpad transfers and X11 client title-bar grabs. Compare the remaining seven client IPC fields with src/ipc/ipc.c. They depend on groups, swallowing, global and overlay window behavior. Screen capture, overview, monitor controls and lock validation remain open.

14 December 2026. Resume on `parity/native-runtime` at cadfd9b2 or its documentation successor. Compare against upstream ab8446d9. Reproduce the deferred settings with `target/debug/mango-rust -c assets/config.conf -p`. Check cross-monitor exchange focus and sizing, fullscreen requests from applications, scratchpad custom window rules and physical touchpad toggles. Test the Nix package on a larger store. Preserve the current fallback and do not enable experimental locking on a live session.

14 December 2026. Generation 226 runs b739780. Keep generation 226 and Niri available. The next build applies startup Num Lock, synchronizes native keyboard LEDs and fixes Grid and Fair sizing across drags and client changes. Check physical keypad output and indicator after login, keyboard hotplug and VT resume. Compare the affected layout with at least three tiled clients. Master swaps, full tag ratio lifecycle, close animations and hardware pacing still need verification.

Earlier checkpoints follow.

13 December 2026. Generation 224 is active. Preserve the current session and Niri. Super+N now cycles layouts in the local profile, Super+Alt+N opens notifications and Super+backslash remains available. Local Home Manager sources contain the changes. The current process loaded a temporary copy under XDG_RUNTIME_DIR. Confirm the generated profile on the next boot. Rebuild with the updated revision because the old host pin predates these fixes.

Earlier checkpoints follow.

Latest source checkpoint is e8c2327. The earlier NixOS candidate built for 1d53350 predates the shader. Use the verified main revision as the flake input for a new build. No system switch was performed. Test the native GPU with a background-layer wallpaper, a translucent terminal and blur enabled before reporting hardware success. Live backdrop and layer blur, configurable passes and non-wallpaper shell backgrounds still need work.

Latest checkpoint, 13 December 2026. Preserve the active Mango session on generation 223 and the Niri fallback. The host flake still selects 336e71c. Rebuilding that pin cannot deploy 869d665. Verify the candidate package before an attended switch. Test physical multi-output frame callbacks, motion under rapid layout changes, input while resizing and clean VT release. Remaining priorities include real background blur, full tag and open/close transitions, layout-specific resize weights and pending dispatcher actions. See the latest engineering entry for evidence. Earlier notes are historical.

Preserve Niri on generation 222. Do not reinstall acef5f5. The last Mango shutdown reported DRM restore permission denied. Recheck shutdown, VT return, device release and hotplug with the newer lifetime changes only in an attended hardware test. See logs/seat-suite.log and seat-smoke.log in the parent workspace.

The pending capture work needs lock and capture-shield isolation before publishing a capture global. The current portal backend failed at startup. Keep validation on synthetic surfaces. The acef5f5 detached candidate excludes the later layer fades. Layer pixel checks are in verified-acef5f5-*/extra/layer-final against the newer development binary.

See timer-suite.log, timer-smoke.log and deadline-flake.log. Before activation verify the detached system outputs and retain the booted generation 221. Test VT handoff, retries and quiet operation on an attended native login.

The latest isolated development validation includes focus, opening fade and radius rules. See logs/open-suite.log, open-smoke.log and verified-9c6c1e4-*/extra/open-*/check.log in the workspace. The latter directories use the new debug binary, separate from the earlier system build.

The workspace host validation script pins the Nix system to its starting commit but runs cargo test and smoke scripts from the current checkout. Distinguish these results when HEAD advances. Use a detached checkout for exact-source reruns. The 4de3038 host candidate excludes later IPC optimizations and synchronized tag dispatch.
Check logs/native-<revision>-*/run.log against HEAD before repeating builds. Use logs/move-suite.log and move-trace.log for the latest full development run. Verify clipboard replacement repeatedly under load.

Latest checkpoint supersedes the older instructions below. The previous host verification already passed for 0ef1daf. Keep the existing native session and fallback intact. Verify the replacement system before an attended transition. The temporary mango-x11-text user unit is for the old session only. Never run it alongside the new built-in selection bridge. Test repeated copying, monitor focus and movement on hardware after login.

Run the workspace verify-native-update.sh on the host. It tests the local main revision without installing it. Keep the live session intact. Check both Xvfb runs and build results before proposing a boot change.
13 December · Keep the live session running. Confirm Super+Space and Kitty Ctrl+Shift+V. Rebuild the host service PATH fix for next boot. Test the local bridge using rust/smoke-test.sh with xterm, xclip and wl-clipboard in isolated Xvfb before updating the host pin. Recheck both selection directions, focus transitions and clipboard history. Keep Niri available. No delegation requested.

## Historical checks

Read AGENTS.md and PROJECT-STATE.md. Compare local HEAD and GitHub branch trees before integrating. Use main only. Both local checkouts were synchronized with GitHub. Use a clean detached checkout of the current remote for independent testing. Preserve the existing reference, candidate and previous logs.

The previous desktop conversation ended at 6f8e26c. Its Antigravity report has already been reconciled in PROJECT-STATE.md. See the desktop recovery entry in ENGINEERING-LOG.md for the historical DRM failure. Use these records first, since desktop cache entries can expire.

## Earlier host test list

1. Record SHA and tree, then follow host-verification.md. Run locked tests with and without default features (124 expected each), strict Clippy, login helper and flake checks. Build the package and both options outputs. Save logs outside Git under logs/verify-<sha>.
2. From the detached checkout run the updated workspace acceptance-tests/run-isolated-regression.sh under nix develop with MANGO_PKG set to the new package. Check the private bus, Xtst loading and wheel sequence 1→2→2→1 with client axis delivery. Repeat both packaged Xvfb orientations.
3. On Niri use the original nested smoke command with packaged mango and mmsg, private config and no host input injection. Exercise visible, obscured and restored windows. Time all-clients calls during animation. Require the existing two-second IPC and 15-second resizor limits, all four geometry cases and resumed rendering. If stalled, timestamp bind, render, submit and host redraw separately. Return sanitized logs and failures.
4. Check the external candidate pin against main before running. Run `bash ../verify-mango-candidate.sh` from the active checkout to build the base and nixos-mango variants without activation. Record the exact input. If later code changes require a different revision, refresh the pin and lock together. Check the selected executable, GPU library paths, shell units and Niri fallback. Return exact store paths. Avoid reusing stale result links.

## Native milestone

After host checks arrange a user-attended spare VT test following installation.md. Record the actual fallback VT. Use the verified host package and isolated profile. Confirm first frame, keyboard, pointer, kitty, bindings, output changes, VT return and clean exit. Diagnose the first failing stage from native logs. Only then arrange controlled greeter testing with rollback. Keep experimental lock disabled. Continue the behavioral inventory with evidence after each fix.
