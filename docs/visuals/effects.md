---
title: Window Effects
description: Add visual polish with blur, shadows, and opacity.
---

## Blur

Mango Rust can blur the background wallpaper behind translucent windows. Start a wallpaper client that uses the background layer, such as `swaybg`. An opaque application covers the effect. For a temporary check, use a terminal with a transparent background.

```ini
blur=1
blur_optimized=1
blur_params_radius=5
```

Use `mmsg dispatch setoption,blur,1` to enable it for the current session and `mmsg dispatch setoption,blur,0` to turn it off. A window rule with `no_blur:1` excludes that application.

The current GLES implementation filters the background surface with one 5×5 weighted sample kernel. It clips to the window corners. A wallpaper drawn by another application, a bottom-layer panel or a live window behind a floating client is outside this path.

| Setting | Default | Description |
| :--- | :--- | :--- |
| `blur` | `0` | Enable blur for windows. |
| `blur_layer` | `0` | Pending layer-surface blur. |
| `blur_optimized` | `1` | Select the wallpaper path. With `0`, the unimplemented live backdrop path leaves blur off. |
| `blur_params_radius` | `5` | The strength (radius) of the blur. |
| `blur_params_num_passes` | `1` | Configurable multi-pass filtering is pending. |
| `blur_params_noise` | `0.02` | Blur noise level. |
| `blur_params_brightness` | `0.9` | Blur brightness adjustment. |
| `blur_params_contrast` | `0.9` | Blur contrast adjustment. |
| `blur_params_saturation` | `1.2` | Blur saturation adjustment. |

Blur increases GPU work. Set `blur=0` to disable it. Hardware costs depend on the output size, wallpaper updates and visible transparent area.

---

## Shadows

Drop shadows help distinguish floating windows from the background.

| Setting | Default | Description |
| :--- | :--- | :--- |
| `shadows` | `0` | Enable shadows. |
| `layer_shadows` | `0` | Enable shadows for layer surfaces. |
| `shadow_only_floating` | `1` | Only draw shadows for floating windows (saves performance). |
| `shadows_size` | `10` | Size of the shadow. |
| `shadows_blur` | `15` | Shadow blur amount. |
| `shadows_position_x` | `0` | Shadow X offset. |
| `shadows_position_y` | `0` | Shadow Y offset. |
| `shadows_color` | `0x000000ff` | Color of the shadow. |

```ini
# Example shadows configuration
shadows=1
layer_shadows=1
shadow_only_floating=1
shadows_size=12
shadows_blur=15
shadows_position_x=0
shadows_position_y=0
shadows_color=0x000000ff
```

---

## Opacity & Corner Radius

Control the transparency and roundness of your windows.

| Setting | Default | Description |
| :--- | :--- | :--- |
| `border_radius` | `0` | Window corner radius in pixels. |
| `no_radius_when_single` | `0` | Disable radius if only one window is visible. |
| `focused_opacity` | `1.0` | Opacity for the active window (0.0 - 1.0). |
| `unfocused_opacity` | `1.0` | Opacity for inactive windows (0.0 - 1.0). |

```ini
# Window corner radius in pixels
border_radius=0

# Disable radius if only one window is visible
no_radius_when_single=0

# Opacity for the active window (0.0 - 1.0)
focused_opacity=1.0

# Opacity for inactive windows
unfocused_opacity=1.0
```

---

## Dim Overlay

Draws a translucent layer over the content of a window, so it can be shaded
without changing the opacity of the application itself. The layer never takes
pointer input: clicks and drags always go to the window below it. Its corners
follow `border_radius`, and it is resized together with the window, including
while windows are being animated.

Colors use the usual `0xRRGGBBAA` format, so the last two digits set the
transparency of the overlay.

| Setting | Default | Description |
| :--- | :--- | :--- |
| `dim_enable` | `0` | Enable the dim overlay on windows. |
| `dim_focused_color` | `0x00000000` | Dim color of the focused window. |
| `dim_unfocused_color` | `0x00000055` | Dim color of the unfocused windows. |

With just `dim_enable=1` the focused window stays untouched and the unfocused
windows are shaded with `0x55` (about a third) black.

```ini
dim_enable=1
dim_focused_color=0x00000000
dim_unfocused_color=0x0000004d
```
