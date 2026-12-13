"""Generates the Resona icons: a speaker seen from the front (a periwinkle cone with a white
dust cap) on a near-black squircle.

Every size is drawn on its own, supersampled and then reduced, so edges stay crisp on the
taskbar. Needs Pillow.

    python assets/mkicon.py assets

Writes icon.png (256), icon128.png (window icon), icon.ico (exe icon) and logo128.png
(the mark without its tile, shown inside the app).
"""
import math
import sys

from PIL import Image, ImageDraw

INK = (22, 20, 32, 255)
EDGE = (58, 56, 80, 255)
ACCENT = (95, 108, 246, 255)
CONE = (78, 90, 224, 255)
CONE_RIM = (120, 130, 255, 255)
WHITE = (255, 255, 255, 255)
SUPERSAMPLE = 8


def squircle(n: int, inset: float = 0.0, exponent: float = 5.0) -> Image.Image:
    """Mask of a superellipse filling an n x n square, shrunk by `inset` (a fraction of n)."""
    mask = Image.new("L", (n, n), 0)
    a, c = n / 2 - inset * n, n / 2
    pts = []
    for k in range(720):
        t = 2 * math.pi * k / 720
        ct, st = math.cos(t), math.sin(t)
        pts.append((c + a * math.copysign(abs(ct) ** (2 / exponent), ct), c + a * math.copysign(abs(st) ** (2 / exponent), st)))
    ImageDraw.Draw(mask).polygon(pts, fill=255)
    return mask


def speaker(d: ImageDraw.ImageDraw, n: int, size: int, scale: float = 1.0) -> None:
    c = n / 2

    def circle(r, **kw):
        r *= scale * n
        d.ellipse((c - r, c - r, c + r, c + r), **kw)

    circle(0.32, fill=ACCENT)
    circle(0.25, fill=CONE)
    if size >= 32:  # the cone's rim only reads at larger sizes
        circle(0.25, outline=CONE_RIM, width=max(1, round(0.012 * scale * n)))
    circle(0.11, fill=WHITE)


def icon(size: int) -> Image.Image:
    n = size * SUPERSAMPLE
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    im.paste(EDGE, (0, 0), squircle(n))
    im.paste(INK, (0, 0), squircle(n, inset=0.012))
    speaker(ImageDraw.Draw(im), n, size)
    return im.resize((size, size), Image.LANCZOS)


def mark(size: int) -> Image.Image:
    """The speaker alone, filling its square, for use on the app's own dark surfaces."""
    n = size * SUPERSAMPLE
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    speaker(ImageDraw.Draw(im), n, size, scale=0.49 / 0.32)
    return im.resize((size, size), Image.LANCZOS)


def main(out: str) -> None:
    order = [256, 128, 64, 48, 32, 24, 16]
    imgs = {s: icon(s) for s in order}
    imgs[256].save(f"{out}/icon.png")
    imgs[128].save(f"{out}/icon128.png")
    imgs[256].save(
        f"{out}/icon.ico",
        format="ICO",
        sizes=[(s, s) for s in order],
        append_images=[imgs[s] for s in order[1:]],
    )
    mark(128).save(f"{out}/logo128.png")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else ".")
