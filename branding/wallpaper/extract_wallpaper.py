#!/usr/bin/env python3
"""Build the OMNIS wallpapers from the owner's own desktop mockups.

Everything outside the UI overlays keeps the original pixels. Areas hidden
behind windows and panels are reconstructed with the LaMa inpainting model
(big-lama.pt from github.com/enesmsahin/simple-lama-inpainting, v0.1.0).

Usage: extract_wallpaper.py /path/to/big-lama.pt   (needs torch, opencv, PIL)
The PNGs are committed, so the ISO build itself does not run this.
"""
import sys
from pathlib import Path

import cv2
import numpy as np
import torch

HERE = Path(__file__).resolve().parent

# x0, y0, x1, y1 of every UI overlay, in the 1672x941 mockups
MASKS = {
    "blossom": [(22, 5, 245, 45), (1380, 6, 1658, 44), (28, 78, 704, 460),
                (20, 484, 534, 866), (1342, 66, 1658, 356),
                (1324, 774, 1660, 862), (0, 874, 1672, 941)],
    "mountain": [(17, 14, 669, 424), (1110, 28, 1655, 464),
                 (14, 450, 483, 892), (0, 876, 1672, 941)],
    "eclipse": [(0, 0, 306, 54), (16, 56, 471, 341), (1068, 17, 1454, 368),
                (1484, 16, 1662, 323), (16, 532, 420, 871),
                (0, 883, 1672, 941)],
    "redmoon": [(0, 0, 462, 40), (1386, 6, 1660, 38), (16, 55, 625, 391),
                (17, 427, 523, 848), (1437, 56, 1657, 387),
                (1178, 448, 1656, 842), (0, 877, 1672, 941)],
}


def inpaint(model, img, boxes):
    h, w = img.shape[:2]
    mask = np.zeros((h, w), np.uint8)
    for x0, y0, x1, y1 in boxes:
        mask[y0:y1, x0:x1] = 255
    ph, pw = (-h) % 8, (-w) % 8
    pad = ((0, ph), (0, pw))
    x = np.pad(cv2.cvtColor(img, cv2.COLOR_BGR2RGB), pad + ((0, 0),), "symmetric")
    m = np.pad(mask, pad, "symmetric")
    with torch.inference_mode():
        y = model(torch.from_numpy(x).permute(2, 0, 1)[None].float() / 255,
                  torch.from_numpy(m)[None, None].gt(0).float())
    y = (y[0].permute(1, 2, 0).numpy() * 255).clip(0, 255).astype(np.uint8)
    y = cv2.cvtColor(y[:h, :w], cv2.COLOR_RGB2BGR)
    soft = np.maximum(cv2.GaussianBlur(mask, (9, 9), 0), mask)[..., None] / 255.0
    return (img * (1 - soft) + y * soft).round().astype(np.uint8)


def fix_eclipse_tagline(model, img):
    """The mockup's tagline has garbled letters; redraw it cleanly."""
    from PIL import Image, ImageDraw, ImageFont
    img = inpaint(model, img, [(478, 450, 786, 472)])
    pil = Image.fromarray(cv2.cvtColor(img, cv2.COLOR_BGR2RGB))
    draw = ImageDraw.Draw(pil)
    font = ImageFont.truetype("/usr/share/fonts/opentype/inter/Inter-Medium.otf", 13)
    text, x0, x1 = "THE ART OF ESSENTIAL.", 489, 773
    widths = [draw.textlength(c, font=font) for c in text]
    gap = (x1 - x0 - sum(widths)) / (len(text) - 1)
    x = x0
    for c, cw in zip(text, widths):
        draw.text((x, 461), c, font=font, fill=(205, 170, 170), anchor="lm")
        x += cw + gap
    return cv2.cvtColor(np.array(pil), cv2.COLOR_RGB2BGR)


def main():
    model = torch.jit.load(sys.argv[1], map_location="cpu").eval()
    for name, boxes in MASKS.items():
        img = cv2.imread(str(HERE / "source" / f"mockup-{name}.png"))
        out = inpaint(model, img, boxes)
        if name == "eclipse":
            out = fix_eclipse_tagline(model, out)
        # the model leaves a speck in the extreme corner of dark images
        out[:24, :36] = cv2.GaussianBlur(out[30:54, :36], (9, 9), 0)
        cv2.imwrite(str(HERE / f"omnis-{name}.png"), out)
        print("wrote", name)


if __name__ == "__main__":
    main()
