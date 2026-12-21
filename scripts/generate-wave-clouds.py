#!/usr/bin/env python3
"""Generate diffuse full-screen Wave cloud frames from the embedded organism art.

The frames are committed under assets/wave; this script documents and reproduces
that offline composition step. Requires Pillow.
"""

import math
from pathlib import Path

from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "assets" / "wave"
WIDTH = 960
HEIGHT = 540
QUALITY = 84

MOODS = {
    "energy": "organism-",
    "calm": "organism-calm-",
    "happy": "organism-happy-",
    "electro": "organism-electro-",
}


def paste_sprite(canvas, sprite, center, scale, alpha, angle=0, flip_x=False, flip_y=False, blur=0):
    image = sprite.copy()
    if flip_x:
        image = image.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    if flip_y:
        image = image.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    width = max(1, int(image.width * scale))
    height = max(1, int(image.height * scale))
    image = image.resize((width, height), Image.Resampling.LANCZOS)
    if angle:
        image = image.rotate(angle, expand=True, resample=Image.Resampling.BICUBIC)
    if alpha < 1:
        image.putalpha(image.getchannel("A").point(lambda value: int(value * alpha)))
    if blur:
        image = image.filter(ImageFilter.GaussianBlur(blur))
    x = int(center[0] - image.width / 2)
    y = int(center[1] - image.height / 2)
    canvas.alpha_composite(image, (x, y))


def make_frame(prefix, frame_index):
    sprites = [
        Image.open(SOURCE / f"{prefix}{index}.webp").convert("RGBA")
        for index in (1, 2, 3)
    ]
    canvas = Image.new("RGBA", (WIDTH, HEIGHT), (0, 0, 0, 0))
    shift = frame_index
    configs = [
        ((0.42 + 0.025 * math.sin(shift * 2.1)) * WIDTH, (0.48 + 0.025 * math.cos(shift * 1.7)) * HEIGHT, 1.32 + 0.08 * shift, 0.56, shift * 13, False, False, 0.4),
        ((0.70 - 0.02 * shift) * WIDTH, (0.34 + 0.025 * shift) * HEIGHT, 0.92 + 0.05 * shift, 0.43, -18 + shift * 9, True, False, 0.8),
        ((0.19 + 0.025 * shift) * WIDTH, (0.68 - 0.018 * shift) * HEIGHT, 0.88 + 0.04 * shift, 0.39, 22 - shift * 7, False, True, 0.8),
        ((0.86 - 0.018 * shift) * WIDTH, (0.74 - 0.02 * shift) * HEIGHT, 0.68 + 0.04 * shift, 0.31, 35 + shift * 5, True, True, 1.2),
        ((0.11 + 0.016 * shift) * WIDTH, (0.22 + 0.018 * shift) * HEIGHT, 0.62 + 0.03 * shift, 0.29, -32 + shift * 8, False, False, 1.2),
    ]
    for copy_index, config in enumerate(configs):
        paste_sprite(
            canvas,
            sprites[(frame_index + copy_index) % 3],
            (config[0], config[1]),
            config[2],
            config[3],
            config[4],
            config[5],
            config[6],
            config[7],
        )
    return canvas.filter(ImageFilter.GaussianBlur(0.45))


def main():
    written = []
    for mood, prefix in MOODS.items():
        for frame_index in range(3):
            target = SOURCE / f"cloud-{mood}-{frame_index + 1}.webp"
            make_frame(prefix, frame_index).save(target, quality=QUALITY, method=6)
            written.append(target)
    for target in written:
        print(f"{target.relative_to(ROOT)} {target.stat().st_size / 1024:.1f} KiB")


if __name__ == "__main__":
    main()
