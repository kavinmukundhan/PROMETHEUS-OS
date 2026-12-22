#!/usr/bin/env python3
"""Build the OMNIS wallpaper from the owner's own desktop mockup.

Pixels outside the UI overlays are kept untouched at native resolution.
Areas hidden behind windows/panels are rebuilt from neighbouring artwork.
"""
from pathlib import Path
import cv2
import numpy as np

HERE = Path(__file__).resolve().parent
src = cv2.imread(str(HERE / "source" / "mockup-desktop.png"))
H, W = src.shape[:2]
out = src.astype(np.float32)


def pingpong(strip, width):
    """Mirror-tile `strip` leftwards until it covers `width` columns."""
    parts, flip, total = [], True, 0
    while total < width:
        parts.insert(0, strip[:, ::-1] if flip else strip)
        total += strip.shape[1]
        flip = not flip
    return np.concatenate(parts, axis=1)[:, -width:]


def blend(layer, mask, feather):
    global out
    k = feather * 2 + 1
    soft = cv2.GaussianBlur(mask, (k, k), feather / 2)
    soft = np.maximum(soft, mask)[..., None]  # overlay stays fully covered
    out = out * (1 - soft) + layer * soft


def box(x0, y0, x1, y1):
    m = np.zeros((H, W), np.float32)
    m[y0:y1, x0:x1] = 1
    return m


# 1. Left side (terminal + app menu): extend the sky/city leftwards.
upper, lower = out.copy(), out.copy()
upper[:, :708] = pingpong(out[:, 708:890], 708)

# The railing slopes, so level it, mirror-tile, then restore the slope;
# that keeps it one straight line instead of a zig-zag.
SLOPE, X0 = 0.205, 536
xs, ys = np.meshgrid(np.arange(W, dtype=np.float32), np.arange(H, dtype=np.float32))
weight = np.clip((ys - 450) / 110, 0, 1)
tilt = SLOPE * (xs - X0) * weight


def warp(img, offset):
    return cv2.remap(img, xs, ys + offset.astype(np.float32), cv2.INTER_LINEAR,
                     borderMode=cv2.BORDER_REFLECT)


# Replace the taskbar with reflection first so the warp can't sample it.
clean = out.copy()
clean[874:] = out[874 - (H - 874):874][::-1] * 0.8
level = warp(clean, tilt)
level[:, :X0] = pingpong(level[:, X0:X0 + 190], X0)
lower[:, :X0] = warp(level, -tilt)[:, :X0]

ramp = np.clip((ys - 440) / 70, 0, 1)[..., None]
fill = upper * (1 - ramp) + lower * ramp
shade = np.clip(0.3 + 0.7 * np.arange(W) / 708, 0, 1)[None, :, None]
fill = fill * shade
blend(fill, np.maximum(box(0, 76, 708, 464), box(0, 464, 536, H)), 26)

# 2. System monitor panel (top right): smooth night sky, lightly grained.
img = np.clip(out, 0, 255).astype(np.uint8)
panel = (box(1340, 62, 1664, 362) * 255).astype(np.uint8)
fill = cv2.inpaint(img, panel, 12, cv2.INPAINT_TELEA).astype(np.float32)
fill = cv2.GaussianBlur(fill, (0, 0), 7)
fill += np.random.default_rng(7).normal(0, 1.6, (H, W, 1))
blend(fill, box(1341, 62, 1664, 362), 14)

# 3. Welcome toast (bottom right): reflect the city above it into the floor.
top = 772
fill = out.copy()
fill[top:] = out[top - (H - top):top][::-1] * np.linspace(0.9, 0.45, H - top)[:, None, None]
blend(fill, box(1324, top + 2, W, H), 10)

# 4. Top bar text and status icons only (blossoms and beam stay original).
img = np.clip(out, 0, 255).astype(np.uint8)
mask = np.zeros((H, W), np.uint8)
for x0, y0, x1, y1 in [(24, 6, 244, 44), (1382, 8, 1656, 42)]:
    mask[y0:y1, x0:x1] = 255
out = cv2.inpaint(img, mask, 6, cv2.INPAINT_TELEA).astype(np.float32)

# 5. Taskbar: continue the wet-floor reflection downwards.
edge = 874
fill = out.copy()
fill[edge:] = out[edge - (H - edge):edge][::-1] * np.linspace(0.95, 0.6, H - edge)[:, None, None]
blend(fill, box(0, edge + 2, W, H), 5)

result = np.clip(out, 0, 255).astype(np.uint8)
for name in ("omnis-wallpaper.png", "omnis-wallpaper-greeter.png"):
    cv2.imwrite(str(HERE / name), result)
print(f"wrote {W}x{H}")
