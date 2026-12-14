#!/usr/bin/env bash
# Send synthetic input only to a fresh, private X server.
set -euo pipefail
tmp=$(mktemp -d)
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET MANGO_INSTANCE_SIGNATURE
export HOME="$tmp" XDG_CONFIG_HOME="$tmp/config" XDG_RUNTIME_DIR="$tmp" LIBGL_ALWAYS_SOFTWARE=1
Xvfb -displayfd 3 -screen 0 1500x1000x24 -nolisten tcp 3>"$tmp/display" &
server=$!
trap 'kill "$server" || true; wait "$server" || true; rm -rf "$tmp"' EXIT
for _ in {1..100}; do
    [[ -s "$tmp/display" ]] && break
    sleep .05
done
read -r number <"$tmp/display"
[[ "$number" =~ ^[0-9]+$ ]]
export DISPLAY=":$number"
cat >"$tmp/test.conf" <<'CONF'
animations=0
cursor_theme=Fixture
cursor_size=16
mousebind=SUPER,btn_left,moveresize,curmove
mousebind=SUPER,btn_right,moveresize,curresize
enable_floating_snap=1
snap_distance=30
drop_color=0xff00ffff
CONF
dbus-run-session -- python3 - "$1" "$2" "$tmp/test.conf" <<'PY'
import json, os, pathlib, struct, subprocess as sp, sys, time
binary, mmsg, config = sys.argv[1:]
children = []

def call(*args):
    return json.loads(sp.check_output([mmsg, *args], timeout=3))

def dispatch(action):
    assert call("dispatch", action)["success"], action
    time.sleep(.15)

def clients():
    return sorted(call("get", "all-clients")["clients"], key=lambda c: c["x"])

def mouse(*args):
    sp.run(["xdotool", *map(str,args)], check=True, timeout=3)
    time.sleep(.15)

def drag(x, y, dx, dy, check_preview=False):
    mouse("mousemove", x, y)
    mouse("keydown", "Super_L")
    mouse("mousedown", 1)
    mouse("mousemove", x+dx, y+dy)
    if check_preview:
        # Read the private host framebuffer, including the preview above the card.
        pixel = framebuffer()
        magenta = bytes((255, 0, 255))
        assert pixel(1010, 300) == magenta, pixel(1010, 300)
        assert pixel(250, 300) != magenta
    mouse("mouseup", 1)
    mouse("keyup", "Super_L")

def framebuffer():
    pixels = sp.check_output(["import", "-window", "root", "-depth", "8", "rgb:-"], timeout=5)
    def pixel(x, y):
        start = (1500 * y + x) * 3
        return pixels[start:start+3]
    return pixel

# A 16px cyan Xcursor with its hotspot at (4, 2). Restrict only Mango's lookup.
theme = pathlib.Path(config).parent / "Fixture" / "cursors"
theme.mkdir(parents=True)
header = struct.pack("<4s15I", b"Xcur", 16, 0x10000, 1, 0xfffd0002, 16, 28,
                     36, 0xfffd0002, 16, 1, 16, 16, 4, 2, 0)
(theme / "left_ptr").write_bytes(header + bytes((255,255,0,255)) * 256)

try:
    with open(config+".log", "w") as log:
        wm = sp.Popen([binary, "-c", config], stdout=log, stderr=log,
                      env=dict(os.environ, XCURSOR_PATH=str(theme.parent.parent)))
    children.append(wm)
    for _ in range(100):
        for line in open(config+".log"):
            name, _, value = line.strip().partition("=")
            if name in ("WAYLAND_DISPLAY", "MANGO_INSTANCE_SIGNATURE"):
                os.environ[name] = value
        if "MANGO_INSTANCE_SIGNATURE" in os.environ:
            break
        time.sleep(.05)
    assert "WAYLAND_DISPLAY" in os.environ and "MANGO_INSTANCE_SIGNATURE" in os.environ
    dispatch("setlayout,tile")
    mouse("search", "--onlyvisible", "--name", ".", "windowfocus")
    mouse("mousemove", 500, 200)
    cyan = bytes((0, 255, 255))
    for size in (16, 32):
        if size == 32:
            dispatch("setoption,cursor_size,32")
        pixel = framebuffer()
        x, y = 500 - size // 4, 200 - size // 8
        assert pixel(x,y) == pixel(x+size-1,y+size-1) == cyan, (size, pixel(x,y))
        assert pixel(x-1,y) != cyan and pixel(x+size,y) != cyan
    dispatch("setoption,cursor_hide_on_keypress,1")
    mouse("key", "a")
    assert framebuffer()(500,200) != cyan
    mouse("mousemove", 510, 200)
    assert framebuffer()(510,200) == cyan
    dispatch("setoption,cursor_hide_timeout,1")
    time.sleep(1.15)
    assert framebuffer()(510,200) != cyan
    mouse("mousemove", 520, 200)
    assert framebuffer()(520,200) == cyan
    dispatch("setoption,cursor_hide_timeout,0")
    dispatch("setoption,cursor_hide_on_keypress,0")
    print("Cursor size, hotspot, keypress hiding, timeout and motion restore passed")
    for count in (1,2):
        children.append(sp.Popen(["weston-resizor"]))
        for _ in range(100):
            if len(clients()) == count:
                break
            time.sleep(.05)
    time.sleep(.3)
    left, right = clients()
    drag(250, 300, 820, 0, check_preview=True)
    assert [c["id"] for c in clients()] == [right["id"], left["id"]]
    assert not any(c["is_floating"] for c in clients())
    dispatch("togglefloating")
    dispatch("resizewin,300,230")
    dispatch("movewin,100,100")
    drag(200,200,-85,-85)
    floating, = [c for c in clients() if c["is_floating"]]
    assert floating["x"] == floating["y"] == 0, floating
    dispatch("setoption,enable_floating_snap,0")
    drag(100, 100, 15, 15)
    floating, = [c for c in clients() if c["is_floating"]]
    assert floating["x"] == floating["y"] == 15, floating
    for corner, warp, expected in [(3, 1, (15,15,320,250)), (0, 0, (35,35,300,230))]:
        dispatch(f"setoption,drag_corner,{corner}")
        dispatch(f"setoption,drag_warp_cursor,{warp}")
        mouse("mousemove", 100, 100)
        mouse("keydown", "Super_L")
        mouse("mousedown", 3)
        pos = call("get", "cursorpos")
        assert (pos["x"],pos["y"]) == ((315,245) if warp else (100,100)), pos
        mouse("mousemove", 120, 120)
        mouse("mouseup", 3)
        mouse("keyup", "Super_L")
        floating, = [c for c in clients() if c["is_floating"]]
        assert tuple(floating[k] for k in ("x","y","width","height")) == expected, floating
    print("Floating resize anchors and pointer warp passed")
    dispatch("togglefloating")
    dispatch("setoption,drag_tile_to_tile,0")
    drag(250, 300, 200, 0)
    assert sum(c["is_floating"] for c in clients()) == 1, clients()
    print("Tiled drag and floating snap passed with both settings enabled and disabled")
except Exception:
    print(open(config+".log").read())
    raise
finally:
    for proc in reversed(children):
        proc.terminate()
        proc.wait(timeout=3)
PY
