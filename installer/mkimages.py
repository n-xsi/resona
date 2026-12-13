"""Draws the installer's wizard images from the app icon: the tall welcome-page image (the icon
on the app's dark background) and the small corner image (the icon alone), each at 100% and 200%.

    python installer/mkimages.py
"""
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
BG = (19, 19, 23, 255)  # the app's background colour


def main() -> None:
    icon = Image.open(HERE.parent / "assets" / "icon.png").convert("RGBA")
    for scale in (1, 2):
        w, h = 164 * scale, 314 * scale
        tall = Image.new("RGBA", (w, h), BG)
        s = 96 * scale
        mark = icon.resize((s, s), Image.LANCZOS)
        tall.alpha_composite(mark, ((w - s) // 2, int(h * 0.36) - s // 2))
        tall.save(HERE / f"wizard-{scale}x.png")

        s = 58 * scale
        small = icon.resize((s, s), Image.LANCZOS)
        small.save(HERE / f"wizard-small-{scale}x.png")


if __name__ == "__main__":
    main()
