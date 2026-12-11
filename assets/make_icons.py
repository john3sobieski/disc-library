"""Regenerates the logo files from the geometry below: python3 assets/make_icons.py

Writes icon.svg (mark on a dark rounded square), logo.svg (mark only, for the README),
icon.png (256 px, embedded in the app as the window icon) and icon.ico (for the exe and installer).
Needs Pillow. The same bars are drawn in src/chrome.rs (`LOGO_BARS`): keep both in sync.
"""
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).parent
SIZE = 256
BG = "#0B0B0C"
BG_RADIUS = 58
# x, y, width, height, corner radius, colour (the tab accents: music, movies, books)
BARS = [
    (84, 45, 112, 34, 10, "#917DD2"),
    (52, 91, 128, 46, 12, "#50A5AF"),
    (60, 149, 144, 62, 14, "#CD8C55"),
]


def svg(with_background: bool) -> str:
    rects = []
    if with_background:
        rects.append(f'  <rect width="{SIZE}" height="{SIZE}" rx="{BG_RADIUS}" fill="{BG}"/>')
    for x, y, w, h, r, c in BARS:
        rects.append(f'  <rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{c}"/>')
    body = "\n".join(rects)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SIZE} {SIZE}" width="{SIZE}" height="{SIZE}">\n'
        f"  <title>Stacklog</title>\n{body}\n</svg>\n"
    )


def render(px: int) -> Image.Image:
    """Draws at 4x and scales down for smooth edges."""
    k = 4
    big = Image.new("RGBA", (SIZE * k, SIZE * k), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle([0, 0, SIZE * k - 1, SIZE * k - 1], radius=BG_RADIUS * k, fill=BG)
    for x, y, w, h, r, c in BARS:
        d.rounded_rectangle([x * k, y * k, (x + w) * k - 1, (y + h) * k - 1], radius=r * k, fill=c)
    return big.resize((px, px), Image.LANCZOS)


if __name__ == "__main__":
    (HERE / "icon.svg").write_text(svg(True), encoding="utf-8")
    (HERE / "logo.svg").write_text(svg(False), encoding="utf-8")
    render(256).save(HERE / "icon.png")
    sizes = [16, 24, 32, 48, 64, 128, 256]
    render(256).save(HERE / "icon.ico", format="ICO", sizes=[(s, s) for s in sizes])
    print("written")
