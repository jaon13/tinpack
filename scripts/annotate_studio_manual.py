#!/usr/bin/env python3
"""Generate 2x-supersampled manual-style annotated PNGs for TinPack Studio."""

from __future__ import annotations

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

SCALE = 2
BORDER_COLOR = (249, 115, 22, 245)       # #F97316 vivid orange
FILL_COLOR = (249, 115, 22, 20)          # subtle translucent tint
BADGE_FILL = (234, 88, 12, 255)          # #EA580C
BADGE_RING = (255, 255, 255, 255)
TEXT_COLOR = (255, 255, 255, 255)
BORDER_WIDTH = 3
RADIUS = 12
BADGE_RADIUS = 16


def load_font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for candidate in (
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\malgunbd.ttf",
    ):
        p = Path(candidate)
        if p.is_file():
            return ImageFont.truetype(str(p), size=size)
    return ImageFont.load_default()


def badge_center(box: tuple[int, int, int, int], anchor: str) -> tuple[int, int]:
    x1, y1, x2, y2 = box
    if anchor == "top_left":
        return (x1 + 6, y1 + 4)
    if anchor == "top_right":
        return (x2 - 6, y1 + 4)
    if anchor == "bottom_left":
        return (x1 + 6, y2 - 4)
    if anchor == "bottom_right":
        return (x2 - 6, y2 - 4)
    if anchor == "left_mid":
        return (x1 - 12, (y1 + y2) // 2)
    if anchor == "right_mid":
        return (x2 + 12, (y1 + y2) // 2)
    if anchor == "below":
        return ((x1 + x2) // 2, y2 + 16)
    return (x2 - 6, y1 + 4)


def annotate(
    src_path: Path,
    dst_path: Path,
    items: list[tuple[int, tuple[int, int, int, int], str]],
) -> None:
    base = Image.open(src_path).convert("RGBA")
    w, h = base.size
    overlay = Image.new("RGBA", (w * SCALE, h * SCALE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay)
    font = load_font(19 * SCALE)

    for _num, box, _anchor in items:
        x1, y1, x2, y2 = (c * SCALE for c in box)
        draw.rounded_rectangle(
            (x1, y1, x2, y2),
            radius=RADIUS * SCALE,
            fill=FILL_COLOR,
            outline=BORDER_COLOR,
            width=BORDER_WIDTH * SCALE,
        )

    for num, box, anchor in items:
        cx, cy = (c * SCALE for c in badge_center(box, anchor))
        # Clamp inside canvas with a small margin
        r = BADGE_RADIUS * SCALE
        margin = r + 3 * SCALE
        cx = max(margin, min(w * SCALE - margin, cx))
        cy = max(margin, min(h * SCALE - margin, cy))

        # Soft shadow for contrast on both dark and light backgrounds
        draw.ellipse(
            (cx - r + 2, cy - r + 4, cx + r + 2, cy + r + 4),
            fill=(0, 0, 0, 95),
        )
        draw.ellipse(
            (cx - r, cy - r, cx + r, cy + r),
            fill=BADGE_FILL,
            outline=BADGE_RING,
            width=int(2.5 * SCALE),
        )
        label = str(num)
        bbox = draw.textbbox((0, 0), label, font=font)
        tw = bbox[2] - bbox[0]
        th = bbox[3] - bbox[1]
        tx = cx - tw / 2 - bbox[0]
        ty = cy - th / 2 - bbox[1]
        draw.text((tx, ty), label, font=font, fill=TEXT_COLOR)

    down = overlay.resize((w, h), resample=Image.Resampling.LANCZOS)
    combined = Image.alpha_composite(base, down)
    dst_path.parent.mkdir(parents=True, exist_ok=True)
    combined.save(dst_path, format="PNG", optimize=True)
    print(f"WROTE {dst_path} ({w}x{h})")


SPECS: list[tuple[str, str, list[tuple[int, tuple[int, int, int, int], str]]]] = [
    (
        "dark/studio_branding.png",
        "studio_branding_manual.png",
        [
            (1, (166, 8, 392, 46), "right_mid"),
            (2, (6, 60, 168, 294), "top_right"),
            (3, (184, 65, 762, 333), "top_right"),
            (4, (184, 344, 762, 622), "top_right"),
            (5, (782, 95, 1210, 680), "top_right"),
            (6, (888, 6, 1210, 48), "left_mid"),
        ],
    ),
    (
        "dark/studio_backup.png",
        "studio_backup_manual.png",
        [
            (1, (184, 65, 762, 224), "top_right"),
            (2, (184, 228, 762, 355), "top_right"),
            (3, (184, 359, 762, 424), "top_right"),
            (4, (782, 95, 1210, 680), "top_right"),
        ],
    ),
    (
        "light/studio_update.png",
        "studio_update_manual.png",
        [
            (1, (184, 65, 762, 250), "top_right"),
            (2, (184, 256, 762, 412), "top_right"),
            (3, (782, 150, 1086, 190), "right_mid"),
            (4, (782, 204, 1210, 678), "top_right"),
        ],
    ),
    (
        "dark/studio_build.png",
        "studio_build_manual.png",
        [
            (1, (184, 65, 762, 370), "top_right"),
            (2, (184, 384, 762, 680), "top_right"),
            (3, (184, 690, 762, 754), "top_right"),
            (4, (782, 95, 1210, 628), "top_right"),
            (5, (1076, 6, 1210, 48), "below"),
        ],
    ),
]


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    studio_dir = repo / "docs" / "screenshots" / "studio"
    for lang in ("ko", "en"):
        for src_rel, dst_name, items in SPECS:
            src = studio_dir / lang / src_rel
            dst = studio_dir / "annotated" / lang / dst_name
            if not src.is_file():
                raise SystemExit(f"Missing source screenshot: {src}")
            annotate(src, dst, items)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
