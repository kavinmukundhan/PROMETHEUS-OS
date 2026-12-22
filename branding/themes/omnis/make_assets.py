#!/usr/bin/env python3
"""Regenerate the OMNIS IceWM button pixmaps and start-button logo.

The outputs are committed; the ISO build only copies them.
"""
from pathlib import Path
from PIL import Image, ImageDraw

HERE = Path(__file__).parent
W = H = 28          # one button state; matches TitleBarHeight
SS = 4              # supersampling for smooth glyphs

BG = (20, 10, 12)
RED = (176, 14, 28)
HOT = (255, 45, 60)
ON = (232, 232, 232)
OFF = (110, 100, 102)


def glyph(name, bg, fg):
    im = Image.new("RGB", (W * SS, H * SS), BG)
    d = ImageDraw.Draw(im)
    s = lambda *v: [x * SS for x in v]
    if bg != BG:
        d.rounded_rectangle(s(3, 4, 25, 24), radius=4 * SS, fill=bg)
    lw = int(1.6 * SS)
    if name == "close":
        d.line(s(10, 10, 18, 18), fill=fg, width=lw)
        d.line(s(18, 10, 10, 18), fill=fg, width=lw)
    elif name == "minimize":
        d.line(s(9, 17, 19, 17), fill=fg, width=lw)
    elif name == "maximize":
        d.rectangle(s(9, 9, 19, 19), outline=fg, width=lw)
    elif name == "restore":
        d.rectangle(s(12, 8, 20, 16), outline=fg, width=lw)
        d.rectangle(s(8, 12, 16, 20), outline=fg, fill=bg, width=lw)
    return im.resize((W, H), Image.LANCZOS)


def write_xpm(path, im):
    colors = sorted(set(im.getdata()))
    chars = ".#abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+@$%&*=-;:<>,"
    keys = [a + b for a in chars for b in chars]
    table = dict(zip(colors, keys))
    rows = [f'"{im.width} {im.height} {len(colors)} 2",']
    rows += [f'"{table[c]} c #{c[0]:02x}{c[1]:02x}{c[2]:02x}",' for c in colors]
    px = list(im.getdata())
    for y in range(im.height):
        line = "".join(table[c] for c in px[y * im.width:(y + 1) * im.width])
        rows.append(f'"{line}",')
    path.write_text("/* XPM */\nstatic char *b[] = {\n" + "\n".join(rows)[:-1] + "\n};\n")


def button(name, state):
    """Stack the normal (top) and pressed (bottom) images."""
    fg = ON if state == "A" else OFF
    normal_bg = RED if (name == "close" and state == "A") else BG
    out = Image.new("RGB", (W, H * 2))
    out.paste(glyph(name, normal_bg, fg), (0, 0))
    out.paste(glyph(name, HOT, (255, 255, 255)), (0, H))
    write_xpm(HERE / f"{name}{state}.xpm", out)


def logo(size=32):
    """Red OMNIS chevron for the start button."""
    k = size * SS / 100
    im = Image.new("RGBA", (size * SS, size * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    p = lambda pts: [(x * k, y * k) for x, y in pts]
    d.polygon(p([(50, 6), (96, 92), (74, 92), (50, 46), (26, 92), (4, 92)]), fill=(225, 25, 40, 255))
    d.polygon(p([(50, 60), (68, 84), (50, 76), (32, 84)]), fill=(150, 10, 22, 255))
    return im.resize((size, size), Image.LANCZOS)


for n in ("close", "minimize", "maximize", "restore"):
    for st in "AI":
        button(n, st)
(HERE / "taskbar").mkdir(exist_ok=True)
for n in ("start.png", "icewm.png"):
    logo().save(HERE / "taskbar" / n)
