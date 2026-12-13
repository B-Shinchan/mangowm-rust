#!/usr/bin/env bash
# Exercise orderly shutdown twice in the same private runtime and X server.
set -euo pipefail
compositor=$(realpath "${1:?path to mango-rust required}")
mmsg=$(realpath "${2:?path to mmsg required}")
test -x "$compositor" && test -x "$mmsg" || exit 1
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
mkdir -m700 "$sandbox/runtime" "$sandbox/config"
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET XAUTHORITY NIRI_SOCKET MANGO_INSTANCE_SIGNATURE
unset DBUS_SESSION_BUS_ADDRESS DBUS_STARTER_ADDRESS DBUS_STARTER_BUS_TYPE
export HOME=$sandbox XDG_RUNTIME_DIR=$sandbox/runtime XDG_CONFIG_HOME=$sandbox/config
export XDG_CACHE_HOME=$sandbox/cache XDG_STATE_HOME=$sandbox/state XDG_DATA_HOME=$sandbox/data
export LIBGL_ALWAYS_SOFTWARE=1
xvfb-run -a dbus-run-session -- bash -seu -o pipefail -- "$compositor" "$mmsg" <<'TEST'
cd "$XDG_RUNTIME_DIR"
printf 'border_radius=6\nxkb_rules_layout=us,de,fr\n' > test.conf
printf '[global]\nborder_radius=6\nxkb_rules_layout="us,de,fr"\n' > test.toml
for format in conf toml; do
    timeout -k 2 20 "$1" --nested -c "$PWD/test.$format" -r 3 3>ready >session.log 2>&1 &
    pid=$!
    cleanup() {
        cat session.log >&2
        kill "$pid" 2>/dev/null || true
        wait "$pid" || true
    }
    trap cleanup EXIT
    for _ in {1..200}; do
        kill -0 "$pid"
        ipc=$(sed -n 's/^MANGO_INSTANCE_SIGNATURE=//p' session.log)
        display=$(sed -n 's/^WAYLAND_DISPLAY=//p' session.log)
        if [[ -s ready && -S "$ipc" && -S "$PWD/$display" ]]; then break; fi
        sleep 0.05
    done
    [[ "$ipc" == "$PWD"/mango-*.sock && -S "$ipc" && -S "$PWD/$display" ]]
    cmp ready <(printf '\n')
    export MANGO_INSTANCE_SIGNATURE="$ipc"
    timeout 3 "$2" get all-clients | python3 -c 'import json,sys; assert json.load(sys.stdin)["clients"]==[]'
    for step in 3:fr 3:fr 1:us 99:de 0:fr; do
        timeout 3 "$2" dispatch "switch_keyboard_layout,${step%:*}" |
            python3 -c 'import json,sys; assert json.load(sys.stdin)["success"]'
        timeout 3 "$2" get keyboardlayout |
            python3 -c 'import json,sys; assert json.load(sys.stdin)["layout"] == sys.argv[1]' "${step#*:}"
    done
    timeout 3 "$2" dispatch quit | python3 -c 'import json,sys; assert json.load(sys.stdin)["success"]'
    wait "$pid"
    trap - EXIT
    [[ ! -e "$ipc" && ! -e "$PWD/$display" ]]
done
TEST
echo 'Nested readiness, IPC quit, socket cleanup and relaunch passed'
