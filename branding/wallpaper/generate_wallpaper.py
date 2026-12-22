#!/usr/bin/env python3
"""
Generates the OMNIS OS default desktop wallpaper.

Original artwork only: a geometric planet/moon disc, a simple silhouette
figure standing on a horizon line, radiating glow lines, and the OMNIS
wordmark + tagline. No copyrighted characters, logos, or third-party art
are referenced or reproduced.

Output: branding/wallpaper/omnis-wallpaper.png (1920x1080, scales cleanly
down to the ASUS X553MA's native 1366x768 via LightDM/IceWM).

Palette (branding/themes/omnis/theme):
  obsidian  #0D0D0D
  charcoal  #1A1A1A
  crimson   #8B0000
  scarlet   #FF2400
"""
import math
import random
from PIL import Image, ImageDraw, ImageFont, ImageFilter

W, H = 1920, 1080

OBSIDIAN = (13, 13, 13)
CHARCOAL = (26, 26, 26)
CRIMSON = (139, 0, 0)
SCARLET = (255, 36, 0)
WHITE = (240, 235, 232)

FONT_DIR_JB = "/usr/share/fonts/truetype/jetbrains-mono"
FONT_DIR_INTER = "/usr/share/fonts/opentype/inter"


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def vertical_gradient(w, h, top, bottom):
    img = Image.new("RGB", (w, h), top)
    px = img.load()
    for y in range(h):
        t = y / (h - 1)
        c = lerp(top, bottom, t)
        for x in range(w):
            px[x, y] = c
    return img


def radial_glow(size, color, intensity=1.0):
    glow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    cx = cy = size / 2
    r = size / 2
    steps = 160
    for i in range(steps, 0, -1):
        frac = i / steps
        rad = r * frac
        alpha = int(255 * intensity * (1 - frac) ** 2.2)
        gd.ellipse(
            [cx - rad, cy - rad, cx + rad, cy + rad],
            fill=(color[0], color[1], color[2], alpha),
        )
    return glow


def main():
    random.seed(42)
    base = vertical_gradient(W, H, OBSIDIAN, CHARCOAL)

    # Slight extra darkening toward the very top for depth
    top_fade = vertical_gradient(W, 260, (0, 0, 0), (0, 0, 0))
    top_fade.putalpha(90)
    base = base.convert("RGBA")
    base.alpha_composite(top_fade, (0, 0))

    draw = ImageDraw.Draw(base, "RGBA")

    # --- Starfield: faint scattered points, denser near top ---
    for _ in range(260):
        x = random.randint(0, W - 1)
        y = random.randint(0, int(H * 0.62))
        b = random.uniform(0.08, 0.5) * (1 - y / H)
        size = random.choice([1, 1, 1, 2])
        shade = int(255 * b)
        draw.ellipse([x, y, x + size, y + size], fill=(shade, shade, shade, int(180 * b)))

    # --- Planet / moon disc, upper-right, with crimson glow ---
    planet_cx, planet_cy, planet_r = int(W * 0.74), int(H * 0.30), 190

    glow = radial_glow(planet_r * 5, SCARLET, intensity=0.55)
    base.alpha_composite(
        glow, (planet_cx - glow.width // 2, planet_cy - glow.height // 2)
    )
    glow2 = radial_glow(planet_r * 3, CRIMSON, intensity=0.8)
    base.alpha_composite(
        glow2, (planet_cx - glow2.width // 2, planet_cy - glow2.height // 2)
    )

    # disc body: dark "night" base + a crimson lit crescent, built the
    # classic way (two same-size circles, one offset, intersected via masks)
    # rather than one oversized mask, which was clipping into hard edges.
    canvas = planet_r * 2
    disc = Image.new("RGBA", (canvas, canvas), (0, 0, 0, 0))
    dd = ImageDraw.Draw(disc)
    dd.ellipse([0, 0, canvas - 1, canvas - 1], fill=(8, 8, 9, 255))

    # crater-like texture rings (abstract, not a real celestial body)
    for _ in range(14):
        ang = random.uniform(0, math.tau)
        dist = random.uniform(0.1, 0.85) * planet_r
        cx2 = planet_r + dist * math.cos(ang)
        cy2 = planet_r + dist * math.sin(ang)
        rr = random.uniform(4, 16)
        shade = random.randint(0, 20)
        dd.ellipse(
            [cx2 - rr, cy2 - rr, cx2 + rr, cy2 + rr],
            fill=(shade, shade, shade, 60),
        )

    # Lit crescent: full-circle mask minus an offset full-circle mask.
    lit_mask = Image.new("L", (canvas, canvas), 0)
    lmd = ImageDraw.Draw(lit_mask)
    lmd.ellipse([0, 0, canvas - 1, canvas - 1], fill=255)
    off_x, off_y = int(planet_r * 0.62), int(-planet_r * 0.40)
    lmd.ellipse(
        [off_x, off_y, off_x + canvas - 1, off_y + canvas - 1], fill=0
    )
    lit_mask = lit_mask.filter(ImageFilter.GaussianBlur(3))

    rim = Image.new("RGBA", (canvas, canvas), (*SCARLET, 0))
    rim.putalpha(lit_mask)
    disc.alpha_composite(rim)

    base.alpha_composite(disc, (planet_cx - planet_r, planet_cy - planet_r))

    # thin orbital ring arc
    ring_bbox = [
        planet_cx - planet_r * 1.55,
        planet_cy - planet_r * 0.42,
        planet_cx + planet_r * 1.55,
        planet_cy + planet_r * 0.42,
    ]
    draw.arc(ring_bbox, start=200, end=340, fill=(*SCARLET, 140), width=2)
    draw.arc(ring_bbox, start=15, end=165, fill=(*SCARLET, 70), width=1)

    # --- Radiating thin light lines from the planet, cyberpunk accent ---
    for i in range(10):
        ang = math.radians(100 + i * 17)
        length = random.uniform(220, 520)
        x2 = planet_cx + length * math.cos(ang)
        y2 = planet_cy + length * math.sin(ang)
        a = random.randint(18, 60)
        draw.line([(planet_cx, planet_cy), (x2, y2)], fill=(*SCARLET, a), width=1)

    # --- Horizon line ---
    horizon_y = int(H * 0.775)
    draw.line([(0, horizon_y), (W, horizon_y)], fill=(*CRIMSON, 120), width=2)
    # faint reflection glow under horizon
    refl = vertical_gradient(W, 90, CRIMSON, OBSIDIAN)
    refl = refl.convert("RGBA")
    refl.putalpha(40)
    base.alpha_composite(refl, (0, horizon_y))

    # --- Silhouette figure: simple original geometric standing figure ---
    fig_x = int(W * 0.345)
    fig_base_y = horizon_y + 2
    fig_h = 300
    head_r = 22
    shoulder_w = 70
    hip_w = 46

    neck_y = fig_base_y - fig_h
    head_cy = neck_y - head_r - 4

    fig_glow = radial_glow(360, SCARLET, intensity=0.35)
    base.alpha_composite(
        fig_glow, (fig_x - fig_glow.width // 2, int(neck_y - fig_glow.height * 0.32))
    )

    silhouette = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sd = ImageDraw.Draw(silhouette)

    hem_y = fig_base_y
    waist_y = fig_base_y - 110
    shoulder_y = neck_y + 10

    # long coat body, flared at the hem, narrower at the waist
    body_poly = [
        (fig_x - shoulder_w / 2, shoulder_y),          # left shoulder
        (fig_x + shoulder_w / 2, shoulder_y),          # right shoulder
        (fig_x + hip_w / 2 + 6, waist_y),              # right waist
        (fig_x + hip_w * 1.05, hem_y),                 # right hem flare
        (fig_x + hip_w * 0.25, hem_y - 26),            # right leg slit
        (fig_x + 6, hem_y),
        (fig_x - 6, hem_y),
        (fig_x - hip_w * 0.25, hem_y - 26),            # left leg slit
        (fig_x - hip_w * 1.05, hem_y),                 # left hem flare
        (fig_x - hip_w / 2 - 6, waist_y),              # left waist
    ]
    sd.polygon(body_poly, fill=(5, 5, 6, 255))

    # one arm, held slightly away from the body
    arm_poly = [
        (fig_x + shoulder_w / 2 - 6, shoulder_y + 6),
        (fig_x + shoulder_w / 2 + 16, shoulder_y + 6),
        (fig_x + shoulder_w / 2 + 26, waist_y - 10),
        (fig_x + shoulder_w / 2 + 2, waist_y + 6),
    ]
    sd.polygon(arm_poly, fill=(5, 5, 6, 255))

    # neck + head
    sd.rectangle(
        [fig_x - 9, neck_y - 6, fig_x + 9, shoulder_y + 4], fill=(5, 5, 6, 255)
    )
    sd.ellipse(
        [fig_x - head_r, head_cy - head_r, fig_x + head_r, head_cy + head_r],
        fill=(5, 5, 6, 255),
    )

    # thin rim-light edge on the planet-facing side, catching its glow
    sd.line(
        [
            (fig_x + shoulder_w / 2, shoulder_y),
            (fig_x + hip_w / 2 + 6, waist_y),
            (fig_x + hip_w * 1.05, hem_y),
        ],
        fill=(*SCARLET, 160),
        width=2,
        joint="curve",
    )
    sd.arc(
        [fig_x - head_r, head_cy - head_r, fig_x + head_r, head_cy + head_r],
        start=-65,
        end=55,
        fill=(*SCARLET, 180),
        width=2,
    )
    base.alpha_composite(silhouette)

    # subtle long shadow from the figure toward bottom-left
    shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    shd = ImageDraw.Draw(shadow)
    shd.polygon(
        [
            (fig_x - hip_w * 0.9, fig_base_y),
            (fig_x + hip_w * 0.9, fig_base_y),
            (fig_x + hip_w * 0.9 - 260, H),
            (fig_x - hip_w * 0.9 - 300, H),
        ],
        fill=(0, 0, 0, 90),
    )
    base.alpha_composite(shadow)

    # --- Foreground vignette for focus ---
    vign = Image.new("L", (W, H), 0)
    vd = ImageDraw.Draw(vign)
    vd.ellipse([-W * 0.25, -H * 0.3, W * 1.25, H * 1.25], fill=255)
    vign = vign.filter(ImageFilter.GaussianBlur(180))
    dark_vign = Image.new("RGBA", (W, H), (0, 0, 0, 255))
    dark_vign.putalpha(Image.eval(vign, lambda a: 255 - a))
    base.alpha_composite(dark_vign)

    # --- Wordmark + tagline ---
    try:
        wordmark_font = ImageFont.truetype(f"{FONT_DIR_JB}/JetBrainsMono-Bold.ttf", 108)
        tagline_font = ImageFont.truetype(f"{FONT_DIR_INTER}/Inter-Medium.otf", 30)
    except OSError:
        wordmark_font = ImageFont.load_default()
        tagline_font = ImageFont.load_default()

    word = "OMNIS"
    tagline = "T H E   A R T   O F   E S S E N T I A L"

    wb = draw.textbbox((0, 0), word, font=wordmark_font)
    ww, wh = wb[2] - wb[0], wb[3] - wb[1]
    wx = (W - ww) / 2 - wb[0]
    wy = H * 0.40 - wh / 2 - wb[1]

    # letter glow behind wordmark
    glow_layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    gdraw = ImageDraw.Draw(glow_layer)
    gdraw.text((wx, wy), word, font=wordmark_font, fill=(*SCARLET, 255))
    glow_layer = glow_layer.filter(ImageFilter.GaussianBlur(14))
    base.alpha_composite(glow_layer)

    draw.text((wx, wy), word, font=wordmark_font, fill=WHITE)
    # thin crimson underline accent
    draw.line(
        [(wx + ww * 0.06, wy + wh + 28), (wx + ww * 0.94, wy + wh + 28)],
        fill=(*SCARLET, 200),
        width=2,
    )

    tb = draw.textbbox((0, 0), tagline, font=tagline_font)
    tw, th = tb[2] - tb[0], tb[3] - tb[1]
    tx = (W - tw) / 2 - tb[0]
    ty = wy + wh + 46
    draw.text((tx, ty), tagline, font=tagline_font, fill=(*SCARLET, 235))

    out = base.convert("RGB")
    out_path = "/home/claude/prometheus-os/branding/wallpaper/omnis-wallpaper.png"
    out.save(out_path, "PNG")

    # A matching lock/greeter variant (LightDM), identical artwork
    out.save(
        "/home/claude/prometheus-os/branding/wallpaper/omnis-wallpaper-greeter.png",
        "PNG",
    )
    print(f"Wrote {out_path} ({out.size[0]}x{out.size[1]})")


if __name__ == "__main__":
    main()
