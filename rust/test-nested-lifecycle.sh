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
xvfb-run -a -s "-screen 0 1920x1080x24" dbus-run-session -- bash -seu -o pipefail -- "$compositor" "$mmsg" <<'TEST'
cd "$XDG_RUNTIME_DIR"
printf 'border_radius=6\nxkb_rules_layout=us,de,fr\nbindr=SUPER,Super_L,setlayout,grid\naxisbind=SUPER,UP,setlayout,monocle\n' > test.conf
printf '[global]\nborder_radius=6\nxkb_rules_layout="us,de,fr"\n' > test.toml
for format in conf toml; do
    timeout -k 2 45 "$1" --nested -c "$PWD/test.$format" -r 3 3>ready >session.log 2>&1 &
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
    if [[ $format == conf ]]; then
        # Only inject into the private Xvfb created above. Focus its sole
        # nested window before delivering keyboard and wheel events.
        WAYLAND_DISPLAY="$display" timeout 32 python3 - "$2" <<'INPUT'
import ctypes as c
import json, os, subprocess, sys, time

x = c.CDLL("libX11.so.6")
xt = c.CDLL("libXtst.so.6")
x.XOpenDisplay.restype = c.c_void_p
display = c.c_void_p(x.XOpenDisplay(None))
assert display
x.XKeysymToKeycode.restype = c.c_ubyte
super_key = x.XKeysymToKeycode(display, c.c_ulong(0xffeb))  # Super_L
assert super_key
xt.XTestFakeMotionEvent(display, -1, 100, 100, c.c_ulong(0))
x.XDefaultRootWindow.restype = c.c_ulong
root = c.c_ulong(x.XDefaultRootWindow(display))
parent, child = c.c_ulong(), c.c_ulong()
coords = [c.c_int() for _ in range(4)]
assert x.XQueryPointer(display, root, c.byref(parent), c.byref(child),
                       *(c.byref(n) for n in coords), c.byref(c.c_uint()))
assert child.value
x.XSetInputFocus(display, child, 2, c.c_ulong(0))
x.XSync(display, 0)
time.sleep(0.1)

def ipc(*args):
    return json.loads(subprocess.check_output([sys.argv[1], *args], timeout=2))

for name, events, expected in [
    ("tap", [1, -1], 2),
    ("unbound scroll", [1, 5, -5, -1], 2),
    ("bound scroll", [1, 4, -4, -1], 3),
    ("mouse release", [2, 1, -2, -1], 0),
]:
    assert ipc("dispatch", "setlayout,tile")["success"]
    for event in events:
        # Signed tokens distinguish down/up. 1 is Super, 2 is left click.
        token = abs(event)
        if token == 1:
            xt.XTestFakeKeyEvent(display, super_key, int(event > 0), c.c_ulong(0))
        else:
            button = 1 if token == 2 else token
            xt.XTestFakeButtonEvent(display, button, int(event > 0), c.c_ulong(0))
        x.XSync(display, 0)
        time.sleep(0.05)
    actual = ipc("get", "all-monitors")["monitors"][0]["layout_index"]
    assert actual == expected, (name, actual, expected)

if os.environ.get("MANGO_TEST_BLUR") == "1":
    import statistics, struct, zlib

    def wait_for(check):
        deadline = time.monotonic() + 6
        while not check():
            if time.monotonic() > deadline:
                raise AssertionError("timed out waiting for wallpaper or window pixels")
            time.sleep(.05)

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    # Fine stripes followed by a single broad edge. A solid fill can remove
    # stripes but must fail the independent edge and outside-window checks.
    monitor = ipc("get", "all-monitors")["monitors"][0]
    w, h = monitor["width"], monitor["height"]
    assert w >= 1024 and h >= 400
    line = bytes([0]) + bytes(255 * ((i // 4) % 2 if i < 650 else i > 900)
                             for i in range(w) for _ in range(3))
    with open("pattern.png", "wb") as image:
        image.write(bytes.fromhex("89504e470d0a1a0a"))
        image.write(chunk(b"IHDR", struct.pack(">IIBBBBB", w,h,8,2,0,0,0)))
        image.write(chunk(b"IDAT", zlib.compress(line*h)) + chunk(b"IEND", b""))

    x.XGetImage.restype = c.c_void_p
    x.XGetPixel.restype = c.c_ulong
    def row(y):
        image = c.c_void_p(x.XGetImage(display, root, 0, y, 960, 1, c.c_ulong(-1), 2))
        assert image
        try:
            return [(x.XGetPixel(image, i, 0) >> 16) & 255 for i in range(960)]
        finally:
            x.XDestroyImage(image)

    def contrast(y):
        return statistics.pstdev(row(y)[200:600])

    def dispatch(action):
        assert ipc("dispatch",action)["success"], action

    dispatch("setlayout,tile")
    for option in ("animations,0","gap_outer_vertical,20","focused_opacity,0.45",
                   "unfocused_opacity,0.45","blur_params_radius,8","blur_params_noise,0",
                   "blur_params_brightness,1","blur_params_contrast,1","blur_params_saturation,1"):
        dispatch("setoption,"+option)
    processes = []
    try:
        processes.append(subprocess.Popen(["swaybg","-i",os.path.abspath("pattern.png"),"-m","stretch"]))
        wait_for(lambda: contrast(8)>100 and contrast(200)>100)
        processes.append(subprocess.Popen(["weston-resizor"]))
        wait_for(lambda: 20 < contrast(200) < 100)
        baseline = contrast(200)
        dispatch("setoption,blur,1")
        wait_for(lambda: contrast(200)<baseline*.65)
        edge = row(200)[885:916]
        assert contrast(8)>100 and edge[-1]-edge[0]>100 and len(set(edge))>=4, edge
        dispatch("setoption,blur,0")
        wait_for(lambda: abs(contrast(200)-baseline)<1)
        print("Wallpaper blur, edge retention and restoration passed")
    finally:
        for proc in reversed(processes):
            proc.terminate()
            proc.wait(timeout=2)
x.XCloseDisplay(display)
INPUT
    fi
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
