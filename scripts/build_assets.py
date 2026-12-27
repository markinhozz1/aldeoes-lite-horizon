"""
Generates 100% original clean-room assets for Aldeões Lite (`aldeoes_lite`, MIT License).

No assets, textures, models, icons, recipes, or translations are extracted from any
third-party JAR. Everything is procedurally synthesized or derived from the project's
own generated icon artwork.
"""

import json
import sys
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
MOD_DIR = ROOT / "mod"
ASSETS = MOD_DIR / "assets" / "aldeoes_lite"
DATA = MOD_DIR / "data" / "aldeoes_lite"
MC_DATA = MOD_DIR / "data" / "minecraft"

DEFAULT_RAW_ICON = MOD_DIR / "icon.png"
RAW_ICON = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_RAW_ICON

BLOCKS = [
    ("balcao", "panel_balcao"),
    ("auto_balcao", "panel_auto_balcao"),
    ("horta", "panel_horta"),
    ("bercario", "panel_bercario"),
    ("purificador", "panel_purificador"),
    ("forja_ferro", "panel_forja"),
    ("incubadora", "panel_incubadora"),
    ("visor_bau", "panel_visor"),
]

MENUS = {
    "horta": 4,
    "forja_ferro": 4,
    "bercario": 8,
    "purificador": 8,
    "incubadora": 8,
    "auto_balcao": 11,
    "visor_bau": 12,
}

STANDARD_BLOCK_DISPLAY = {
    "gui": {"rotation": [30, 225, 0], "translation": [0, 0, 0], "scale": [0.625, 0.625, 0.625]},
    "ground": {"rotation": [0, 0, 0], "translation": [0, 3, 0], "scale": [0.25, 0.25, 0.25]},
    "fixed": {"rotation": [0, 0, 0], "translation": [0, 0, 0], "scale": [0.5, 0.5, 0.5]},
    "thirdperson_righthand": {"rotation": [75, 45, 0], "translation": [0, 2.5, 0], "scale": [0.375, 0.375, 0.375]},
    "firstperson_righthand": {"rotation": [0, 45, 0], "translation": [0, 0, 0], "scale": [0.4, 0.4, 0.4]},
    "firstperson_lefthand": {"rotation": [0, 225, 0], "translation": [0, 0, 0], "scale": [0.4, 0.4, 0.4]},
}

VILLAGER_ITEM_DISPLAY = {
    "gui": {"rotation": [25, 145, 0], "translation": [0, 0.5, 0], "scale": [0.95, 0.95, 0.95]},
    "ground": {"rotation": [0, 0, 0], "translation": [0, 2, 0], "scale": [0.55, 0.55, 0.55]},
    "fixed": {"rotation": [0, 180, 0], "translation": [0, 0, 0], "scale": [0.85, 0.85, 0.85]},
    "thirdperson_righthand": {"rotation": [15, 15, 0], "translation": [0, 2.5, 1], "scale": [0.65, 0.65, 0.65]},
    "firstperson_righthand": {"rotation": [0, 135, 0], "translation": [0, 2, 0], "scale": [0.7, 0.7, 0.7]},
    "firstperson_lefthand": {"rotation": [0, 135, 0], "translation": [0, 2, 0], "scale": [0.7, 0.7, 0.7]},
}


def write_json(path: Path, data: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")


def fill_rect(img: Image.Image, x0: int, y0: int, x1: int, y1: int, rgba: tuple) -> None:
    for y in range(y0, y1):
        for x in range(x0, x1):
            img.putpixel((x, y), rgba)


def make_rounded_icon(src_path: Path, out_path: Path) -> None:
    img = Image.open(src_path).convert("RGBA")
    w, h = img.size
    # Crop 4% inward cleanly to avoid any outer edge vignette/fringing
    dx, dy = int(w * 0.04), int(h * 0.04)
    img = img.crop((dx, dy, w - dx, h - dy))
    img = img.resize((256, 256), Image.Resampling.LANCZOS)
    # Supersampled 4x rounded-square alpha mask for smooth anti-aliased corners
    scale = 4
    mask_hi = Image.new("L", (256 * scale, 256 * scale), 0)
    d = ImageDraw.Draw(mask_hi)
    d.rounded_rectangle([0, 0, 256 * scale - 1, 256 * scale - 1], radius=36 * scale, fill=255)
    mask = mask_hi.resize((256, 256), Image.Resampling.LANCZOS)
    img.putalpha(mask)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    img.save(out_path, format="PNG", optimize=True)


def make_metal_frame(path: Path, base: tuple, hi: tuple, lo: tuple, rivet: tuple) -> None:
    im = Image.new("RGBA", (16, 16), base)
    for x in range(16):
        im.putpixel((x, 0), hi)
        im.putpixel((x, 15), lo)
    for y in range(16):
        im.putpixel((0, y), hi)
        im.putpixel((15, y), lo)
    # Subtle brushed grain
    for y in range(2, 14, 3):
        for x in range(1, 15):
            if (x + y) % 4 == 0:
                im.putpixel((x, y), hi)
            elif (x + y) % 5 == 0:
                im.putpixel((x, y), lo)
    for rx, ry in ((2, 2), (13, 2), (2, 13), (13, 13)):
        im.putpixel((rx, ry), rivet)
    im.save(path, format="PNG")


def make_cabinet_glass(path: Path) -> None:
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    border = (176, 224, 214, 170)
    sparkle = (224, 250, 244, 145)
    for i in range(16):
        im.putpixel((i, 0), border)
        im.putpixel((i, 15), border)
        im.putpixel((0, i), border)
        im.putpixel((15, i), border)
    # Crisp diagonal glass glare streaks (cutout friendly alpha > 128)
    for p in ((3, 2), (2, 3), (4, 2), (2, 4), (12, 13), (13, 12)):
        im.putpixel(p, sparkle)
    im.save(path, format="PNG")


def make_panel_texture(path: Path, base: tuple, accent: tuple, detail: tuple, stripe_mode: str) -> None:
    im = Image.new("RGBA", (16, 16), base)
    # Dark bevel edge
    edge = tuple(max(0, c - 26) for c in base[:3]) + (255,)
    hi = tuple(min(255, c + 22) for c in base[:3]) + (255,)
    for i in range(16):
        im.putpixel((i, 0), hi)
        im.putpixel((0, i), hi)
        im.putpixel((i, 15), edge)
        im.putpixel((15, i), edge)
    if stripe_mode == "planks":
        for y in (4, 8, 12):
            fill_rect(im, 1, y, 15, y + 1, edge)
        fill_rect(im, 5, 5, 11, 11, accent)
        fill_rect(im, 6, 6, 10, 10, detail)
    elif stripe_mode == "soil":
        for y in range(2, 14):
            for x in range(2, 14):
                if (x * 7 + y * 13) % 5 == 0:
                    im.putpixel((x, y), accent)
                elif (x * 3 + y * 11) % 7 == 0:
                    im.putpixel((x, y), detail)
    elif stripe_mode == "forge":
        fill_rect(im, 2, 2, 14, 14, detail)
        for y in range(4, 12):
            for x in range(4, 12):
                if (x + y) % 3 == 0:
                    im.putpixel((x, y), accent)
    elif stripe_mode == "cushion":
        fill_rect(im, 2, 2, 14, 14, accent)
        for i in range(4, 12, 3):
            for j in range(4, 12, 3):
                im.putpixel((i, j), detail)
    elif stripe_mode == "chest":
        fill_rect(im, 2, 7, 14, 9, edge)
        fill_rect(im, 6, 6, 10, 10, accent)
        fill_rect(im, 7, 7, 9, 9, detail)
    elif stripe_mode == "moss":
        for y in range(2, 14):
            for x in range(2, 14):
                if (x * 5 + y * 9) % 4 == 0:
                    im.putpixel((x, y), accent)
                elif (x * 11 + y * 3) % 6 == 0:
                    im.putpixel((x, y), detail)
    elif stripe_mode == "auto":
        fill_rect(im, 2, 2, 14, 14, detail)
        fill_rect(im, 3, 6, 13, 10, accent)
        for x in (4, 8, 12):
            im.putpixel((x, 4), hi)
            im.putpixel((x, 12), hi)
    else:  # "emerald"
        fill_rect(im, 3, 3, 13, 13, detail)
        fill_rect(im, 5, 5, 11, 11, accent)
        im.putpixel((7, 7), hi)
        im.putpixel((8, 7), hi)
    im.save(path, format="PNG")


def make_arrow_button_texture(path: Path) -> None:
    # 32x32 RGBA button sprite matching draw.sprite src=[0,0,14,16]
    im = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    fill_rect(im, 0, 0, 14, 16, (18, 26, 30, 255))
    fill_rect(im, 1, 1, 13, 15, (46, 104, 76, 255))
    fill_rect(im, 1, 1, 13, 2, (82, 168, 122, 255))
    fill_rect(im, 1, 14, 13, 15, (28, 64, 48, 255))
    im.save(path, format="PNG")


def generate_mini_textures(tex_dir: Path) -> None:
    tex_dir.mkdir(parents=True, exist_ok=True)

    v = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    skin = (189, 139, 114, 255)
    skin_dark = (162, 112, 88, 255)
    brow = (71, 46, 32, 255)
    eye_white = (240, 240, 240, 255)
    eye_green = (45, 130, 62, 255)
    robe = (122, 84, 54, 255)
    robe_dark = (94, 62, 38, 255)
    robe_hem = (79, 50, 30, 255)
    sash_light = (232, 232, 232, 255)
    sash_mid = (196, 196, 196, 255)
    boots = (58, 41, 30, 255)

    fill_rect(v, 0, 0, 8, 8, skin)
    fill_rect(v, 0, 0, 8, 2, skin_dark)
    fill_rect(v, 1, 2, 7, 3, brow)
    v.putpixel((1, 3), eye_white)
    v.putpixel((2, 3), eye_green)
    v.putpixel((5, 3), eye_green)
    v.putpixel((6, 3), eye_white)
    fill_rect(v, 3, 6, 5, 7, skin_dark)
    fill_rect(v, 8, 0, 16, 8, skin)
    fill_rect(v, 8, 6, 16, 8, skin_dark)
    fill_rect(v, 24, 0, 32, 8, skin)
    fill_rect(v, 24, 5, 32, 8, skin_dark)
    fill_rect(v, 0, 8, 8, 16, robe)
    fill_rect(v, 0, 14, 8, 16, robe_hem)
    fill_rect(v, 3, 8, 5, 16, robe_dark)
    fill_rect(v, 8, 8, 16, 16, robe_dark)
    fill_rect(v, 10, 10, 14, 14, robe)
    fill_rect(v, 16, 8, 24, 16, sash_mid)
    fill_rect(v, 17, 9, 23, 15, sash_light)
    fill_rect(v, 24, 8, 32, 16, boots)
    fill_rect(v, 24, 8, 32, 12, robe_hem)
    v.save(tex_dir / "villager_mini.png")

    # Pre-tinted atlas for the 3D held/GUI item icon (emerald apron, no tintindex needed)
    v_item = v.copy()
    tr, tg, tb = 0x34, 0x9A, 0x55
    for y in range(8, 16):
        for x in range(16, 24):
            r, g_ch, b_ch, a = v_item.getpixel((x, y))
            if a > 0:
                v_item.putpixel((x, y), (r * tr // 255, g_ch * tg // 255, b_ch * tb // 255, a))
    v_item.save(tex_dir / "villager_mini_item.png")

    z = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    z_skin = (100, 148, 72, 255)
    z_dark = (72, 112, 50, 255)
    z_eye = (22, 32, 18, 255)
    z_shirt = (52, 134, 148, 255)
    z_shirt_d = (38, 104, 118, 255)
    z_pants = (62, 68, 138, 255)
    fill_rect(z, 0, 0, 8, 8, z_skin)
    fill_rect(z, 1, 3, 3, 4, z_eye)
    fill_rect(z, 5, 3, 7, 4, z_eye)
    fill_rect(z, 2, 5, 6, 6, z_dark)
    fill_rect(z, 8, 0, 16, 8, z_dark)
    fill_rect(z, 0, 8, 8, 16, z_shirt)
    fill_rect(z, 3, 10, 5, 16, z_shirt_d)
    fill_rect(z, 8, 8, 16, 16, z_skin)
    fill_rect(z, 24, 8, 32, 16, z_pants)
    z.save(tex_dir / "zombie_mini.png")

    zv = v.copy()
    fill_rect(zv, 0, 0, 8, 8, z_skin)
    fill_rect(zv, 1, 2, 7, 3, z_dark)
    fill_rect(zv, 1, 3, 3, 4, (200, 52, 46, 255))
    fill_rect(zv, 5, 3, 7, 4, (200, 52, 46, 255))
    fill_rect(zv, 8, 0, 16, 8, z_dark)
    fill_rect(zv, 24, 0, 32, 8, z_skin)
    zv.save(tex_dir / "zombie_villager_mini.png")

    g = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    iron_l = (218, 210, 198, 255)
    iron_m = (182, 174, 162, 255)
    iron_d = (138, 130, 120, 255)
    vine = (76, 124, 62, 255)
    g_eye = (165, 32, 32, 255)
    fill_rect(g, 0, 0, 8, 8, iron_l)
    fill_rect(g, 0, 1, 8, 2, iron_d)
    fill_rect(g, 1, 3, 3, 4, g_eye)
    fill_rect(g, 5, 3, 7, 4, g_eye)
    fill_rect(g, 3, 4, 5, 8, iron_m)
    fill_rect(g, 8, 0, 16, 8, iron_m)
    fill_rect(g, 0, 8, 8, 16, iron_l)
    fill_rect(g, 1, 9, 3, 14, vine)
    fill_rect(g, 3, 11, 5, 13, vine)
    fill_rect(g, 8, 8, 16, 16, iron_m)
    fill_rect(g, 24, 8, 32, 16, iron_d)
    g.save(tex_dir / "iron_golem_mini.png")

    b = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    fill_rect(b, 0, 0, 8, 8, (184, 42, 42, 255))
    fill_rect(b, 0, 6, 8, 8, (144, 28, 28, 255))
    fill_rect(b, 8, 0, 16, 8, (242, 242, 238, 255))
    fill_rect(b, 0, 8, 16, 16, (162, 128, 78, 255))
    b.save(tex_dir / "bed_mini.png")


def all_faces(uv: list, tex: str, tint: int | None = None) -> dict:
    faces = {}
    for side in ("north", "south", "east", "west", "up", "down"):
        f = {"uv": uv, "texture": tex}
        if tint is not None:
            f["tintindex"] = tint
        faces[side] = f
    return faces


def make_cabinet_parent_model(out_path: Path) -> None:
    """Original Aldeões Lite 3D display cabinet: plinth base, dark-iron pillars, brass caps, cutout glass."""
    elems = [
        # Solid base plinth (y=0..2) displaying the machine-specific #panel texture
        {"name": "plinth_base", "from": [0, 0, 0], "to": [16, 2, 16], "faces": all_faces([0, 0, 16, 16], "#panel")},
        # Inner floor trim inset
        {"name": "floor_trim", "from": [1, 2, 1], "to": [15, 2.2, 15], "faces": {"up": {"uv": [1, 1, 15, 15], "texture": "#frame"}}},
        # 4 dark-iron corner pillars (y=2..14)
        {"name": "pillar_nw", "from": [0, 2, 0], "to": [1.5, 14, 1.5], "faces": all_faces([0, 0, 16, 16], "#frame")},
        {"name": "pillar_ne", "from": [14.5, 2, 0], "to": [16, 14, 1.5], "faces": all_faces([0, 0, 16, 16], "#frame")},
        {"name": "pillar_sw", "from": [0, 2, 14.5], "to": [1.5, 14, 16], "faces": all_faces([0, 0, 16, 16], "#frame")},
        {"name": "pillar_se", "from": [14.5, 2, 14.5], "to": [16, 14, 16], "faces": all_faces([0, 0, 16, 16], "#frame")},
        # Brass accent collar caps at base & top corners
        {"name": "cap_nw_lo", "from": [0, 2, 0], "to": [2, 3, 2], "faces": all_faces([0, 0, 16, 16], "#brass")},
        {"name": "cap_ne_lo", "from": [14, 2, 0], "to": [16, 3, 2], "faces": all_faces([0, 0, 16, 16], "#brass")},
        {"name": "cap_sw_lo", "from": [0, 2, 14], "to": [2, 3, 16], "faces": all_faces([0, 0, 16, 16], "#brass")},
        {"name": "cap_se_lo", "from": [14, 2, 14], "to": [16, 3, 16], "faces": all_faces([0, 0, 16, 16], "#brass")},
        # Top frame cornice (y=14..16)
        {"name": "top_n", "from": [0, 14, 0], "to": [16, 16, 1.5], "faces": all_faces([0, 0, 16, 16], "#frame")},
        {"name": "top_s", "from": [0, 14, 14.5], "to": [16, 16, 16], "faces": all_faces([0, 0, 16, 16], "#frame")},
        {"name": "top_w", "from": [0, 14, 1.5], "to": [1.5, 16, 14.5], "faces": all_faces([0, 0, 16, 16], "#frame")},
        {"name": "top_e", "from": [14.5, 14, 1.5], "to": [16, 16, 14.5], "faces": all_faces([0, 0, 16, 16], "#frame")},
        # Glass side & top panes (single-sided faces for clean cutout visibility)
        {
            "name": "glass_n",
            "from": [1.5, 2, 0.75],
            "to": [14.5, 14, 0.75],
            "faces": {
                "north": {"uv": [0, 0, 16, 16], "texture": "#glass"},
                "south": {"uv": [0, 0, 16, 16], "texture": "#glass"},
            },
        },
        {
            "name": "glass_s",
            "from": [1.5, 2, 15.25],
            "to": [14.5, 14, 15.25],
            "faces": {
                "north": {"uv": [0, 0, 16, 16], "texture": "#glass"},
                "south": {"uv": [0, 0, 16, 16], "texture": "#glass"},
            },
        },
        {
            "name": "glass_w",
            "from": [0.75, 2, 1.5],
            "to": [0.75, 14, 14.5],
            "faces": {
                "west": {"uv": [0, 0, 16, 16], "texture": "#glass"},
                "east": {"uv": [0, 0, 16, 16], "texture": "#glass"},
            },
        },
        {
            "name": "glass_e",
            "from": [15.25, 2, 1.5],
            "to": [15.25, 14, 14.5],
            "faces": {
                "west": {"uv": [0, 0, 16, 16], "texture": "#glass"},
                "east": {"uv": [0, 0, 16, 16], "texture": "#glass"},
            },
        },
        {
            "name": "glass_top",
            "from": [1.5, 15.25, 1.5],
            "to": [14.5, 15.25, 14.5],
            "faces": {
                "up": {"uv": [0, 0, 16, 16], "texture": "#glass"},
                "down": {"uv": [0, 0, 16, 16], "texture": "#glass"},
            },
        },
    ]
    write_json(
        out_path,
        {
            "parent": "block/block",
            "ambientocclusion": False,
            "render_type": "cutout",
            "textures": {
                "frame": "aldeoes_lite:block/frame_dark",
                "brass": "aldeoes_lite:block/frame_brass",
                "glass": "aldeoes_lite:block/cabinet_glass",
                "panel": "aldeoes_lite:block/panel_balcao",
                "particle": "aldeoes_lite:block/frame_dark",
            },
            "elements": elems,
        },
    )


def make_villager_elements(baby: bool = False, tinted: bool = True) -> list:
    if baby:
        return [
            {"name": "legs", "from": [6.5, 0, 6.5], "to": [9.5, 3, 9.5], "faces": all_faces([12, 4, 16, 8], "#0")},
            {"name": "robe", "from": [6, 2.5, 6], "to": [10, 6.5, 10], "faces": all_faces([0, 4, 4, 8], "#0")},
            {"name": "arms", "from": [5.5, 4, 4.8], "to": [10.5, 5.5, 6.5], "faces": all_faces([4, 4, 8, 8], "#0")},
            {
                "name": "head",
                "from": [5, 6.5, 5],
                "to": [11, 12.5, 11],
                "faces": {
                    "north": {"uv": [0, 0, 4, 4], "texture": "#0"},
                    "south": {"uv": [4, 0, 8, 4], "texture": "#0"},
                    "east": {"uv": [4, 0, 8, 4], "texture": "#0"},
                    "west": {"uv": [4, 0, 8, 4], "texture": "#0"},
                    "up": {"uv": [4, 0, 8, 4], "texture": "#0"},
                    "down": {"uv": [4, 0, 8, 4], "texture": "#0"},
                },
            },
            {"name": "nose", "from": [7.2, 6.2, 3.8], "to": [8.8, 8.8, 5.1], "faces": all_faces([12, 0, 16, 4], "#0")},
        ]
    return [
        {"name": "legs", "from": [6, 0, 6.5], "to": [10, 4.5, 9.5], "faces": all_faces([12, 4, 16, 8], "#0")},
        {"name": "robe", "from": [5.5, 4, 6], "to": [10.5, 10.5, 10], "faces": all_faces([0, 4, 4, 8], "#0")},
        {"name": "sash", "from": [5.4, 5, 5.85], "to": [10.6, 8.8, 10.15], "faces": all_faces([8, 4, 12, 8], "#0", tint=0 if tinted else None)},
        {"name": "arms", "from": [4.5, 6.8, 4.5], "to": [11.5, 9.2, 7.2], "faces": all_faces([4, 4, 8, 8], "#0")},
        {
            "name": "head",
            "from": [5.5, 10.5, 5.5],
            "to": [10.5, 16, 10.5],
            "faces": {
                "north": {"uv": [0, 0, 4, 4], "texture": "#0"},
                "south": {"uv": [4, 0, 8, 4], "texture": "#0"},
                "east": {"uv": [4, 0, 8, 4], "texture": "#0"},
                "west": {"uv": [4, 0, 8, 4], "texture": "#0"},
                "up": {"uv": [4, 0, 8, 4], "texture": "#0"},
                "down": {"uv": [4, 0, 8, 4], "texture": "#0"},
            },
        },
        {"name": "nose", "from": [7.3, 10.2, 4.3], "to": [8.7, 12.6, 5.6], "faces": all_faces([12, 0, 16, 4], "#0")},
    ]


def generate_mini_models(models_block: Path) -> None:
    write_json(
        models_block / "mini_villager.json",
        {
            "render_type": "cutout",
            "textures": {"0": "aldeoes_lite:block/villager_mini", "particle": "aldeoes_lite:block/villager_mini"},
            "elements": make_villager_elements(baby=False, tinted=True),
            "display": VILLAGER_ITEM_DISPLAY,
        },
    )
    write_json(
        models_block / "mini_villager_item.json",
        {
            "render_type": "cutout",
            "textures": {"0": "aldeoes_lite:block/villager_mini_item", "particle": "aldeoes_lite:block/villager_mini_item"},
            "elements": make_villager_elements(baby=False, tinted=False),
            "display": VILLAGER_ITEM_DISPLAY,
        },
    )
    write_json(
        models_block / "mini_baby_villager.json",
        {
            "render_type": "cutout",
            "textures": {"0": "aldeoes_lite:block/villager_mini", "particle": "aldeoes_lite:block/villager_mini"},
            "elements": make_villager_elements(baby=True),
        },
    )
    write_json(
        models_block / "mini_zombie_villager.json",
        {
            "render_type": "cutout",
            "textures": {"0": "aldeoes_lite:block/zombie_villager_mini", "particle": "aldeoes_lite:block/zombie_villager_mini"},
            "elements": make_villager_elements(baby=False, tinted=True),
        },
    )
    write_json(
        models_block / "mini_zombie.json",
        {
            "render_type": "cutout",
            "textures": {"0": "aldeoes_lite:block/zombie_mini", "particle": "aldeoes_lite:block/zombie_mini"},
            "elements": [
                {"name": "legs", "from": [6, 0, 6.8], "to": [10, 5.5, 9.2], "faces": all_faces([12, 4, 16, 8], "#0")},
                {"name": "body", "from": [5.5, 5.5, 6.5], "to": [10.5, 11, 9.5], "faces": all_faces([0, 4, 4, 8], "#0")},
                {"name": "arm_l", "from": [4, 8.8, 3.0], "to": [5.8, 10.6, 8.2], "faces": all_faces([4, 4, 8, 8], "#0")},
                {"name": "arm_r", "from": [10.2, 8.8, 3.0], "to": [12, 10.6, 8.2], "faces": all_faces([4, 4, 8, 8], "#0")},
                {
                    "name": "head",
                    "from": [5.8, 11, 5.8],
                    "to": [10.2, 15.4, 10.2],
                    "faces": {
                        "north": {"uv": [0, 0, 4, 4], "texture": "#0"},
                        "south": {"uv": [4, 0, 8, 4], "texture": "#0"},
                        "east": {"uv": [4, 0, 8, 4], "texture": "#0"},
                        "west": {"uv": [4, 0, 8, 4], "texture": "#0"},
                        "up": {"uv": [4, 0, 8, 4], "texture": "#0"},
                        "down": {"uv": [4, 0, 8, 4], "texture": "#0"},
                    },
                },
            ],
        },
    )
    write_json(
        models_block / "mini_iron_golem.json",
        {
            "render_type": "cutout",
            "textures": {"0": "aldeoes_lite:block/iron_golem_mini", "particle": "aldeoes_lite:block/iron_golem_mini"},
            "elements": [
                {"name": "leg_l", "from": [5.2, 0, 6.5], "to": [7.5, 5.5, 9.5], "faces": all_faces([12, 4, 16, 8], "#0")},
                {"name": "leg_r", "from": [8.5, 0, 6.5], "to": [10.8, 5.5, 9.5], "faces": all_faces([12, 4, 16, 8], "#0")},
                {"name": "waist", "from": [6, 5.5, 6.5], "to": [10, 7.5, 9.5], "faces": all_faces([4, 4, 8, 8], "#0")},
                {"name": "torso", "from": [3.5, 7.5, 5.5], "to": [12.5, 13, 10.5], "faces": all_faces([0, 4, 4, 8], "#0")},
                {"name": "arm_l", "from": [1.8, 2.5, 6.5], "to": [3.6, 13, 9.5], "faces": all_faces([4, 4, 8, 8], "#0")},
                {"name": "arm_r", "from": [12.4, 2.5, 6.5], "to": [14.2, 13, 9.5], "faces": all_faces([4, 4, 8, 8], "#0")},
                {
                    "name": "head",
                    "from": [6, 13, 5.2],
                    "to": [10, 17, 9.2],
                    "faces": {
                        "north": {"uv": [0, 0, 4, 4], "texture": "#0"},
                        "south": {"uv": [4, 0, 8, 4], "texture": "#0"},
                        "east": {"uv": [4, 0, 8, 4], "texture": "#0"},
                        "west": {"uv": [4, 0, 8, 4], "texture": "#0"},
                        "up": {"uv": [4, 0, 8, 4], "texture": "#0"},
                        "down": {"uv": [4, 0, 8, 4], "texture": "#0"},
                    },
                },
            ],
        },
    )
    write_json(
        models_block / "mini_bed.json",
        {
            "render_type": "cutout",
            "textures": {"0": "aldeoes_lite:block/bed_mini", "particle": "aldeoes_lite:block/bed_mini"},
            "elements": [
                {"name": "frame", "from": [3.5, 0, 2.5], "to": [12.5, 2.2, 13.5], "faces": all_faces([0, 8, 16, 16], "#0")},
                {"name": "blanket", "from": [3.5, 2.2, 5.5], "to": [12.5, 3.6, 13.5], "faces": all_faces([0, 0, 8, 8], "#0")},
                {"name": "pillow", "from": [3.5, 2.2, 2.5], "to": [12.5, 3.8, 5.5], "faces": all_faces([8, 0, 16, 8], "#0")},
            ],
        },
    )


def generate_langs(lang_dir: Path) -> None:
    pt_br = {
        "block.aldeoes_lite.balcao": "Balcão de Trocas",
        "block.aldeoes_lite.auto_balcao": "Balcão Automático",
        "block.aldeoes_lite.horta": "Gabinete de Horta",
        "block.aldeoes_lite.bercario": "Gabinete Berçário",
        "block.aldeoes_lite.purificador": "Câmara Purificadora",
        "block.aldeoes_lite.forja_ferro": "Forja de Ferro",
        "block.aldeoes_lite.incubadora": "Incubadora",
        "block.aldeoes_lite.visor_bau": "Visor de Inventário",
        "item.aldeoes_lite.aldeao": "Aldeão",
        "itemGroup.aldeoes_lite": "Aldeões Lite",
        "key.categories.aldeoes_lite": "Aldeões Lite",
        "key.aldeoes_lite.capturar": "Capturar Aldeão",
        "key.aldeoes_lite.ciclo_ofertas": "Girar Ofertas",
        "gui.aldeoes_lite.output_items": "Saída",
        "gui.aldeoes_lite.food_items": "Alimentos",
        "gui.aldeoes_lite.input_villagers": "Entrada de Aldeão",
        "gui.aldeoes_lite.output_villagers": "Saída de Aldeão",
        "gui.aldeoes_lite.input": "Entradas",
        "gui.aldeoes_lite.output": "Saídas",
        "gui.aldeoes_lite.villager_inventory": "Inventário do Aldeão",
        "gui.aldeoes_lite.villager_equipment": "Equipamento",
        "gui.aldeoes_lite.trade": "Trocar",
        "gui.aldeoes_lite.trade_max": "Máx.",
        "gui.aldeoes_lite.cycle_short": "Ciclo (C)",
        "gui.aldeoes_lite.cycle_btn": "Trocar Ofertas (C)",
        "gui.aldeoes_lite.discounted_from": "Desconto de %s",
        "tooltip.aldeoes_lite.purified": "Purificado %s×",
    }
    en_us = {
        "block.aldeoes_lite.balcao": "Trading Counter",
        "block.aldeoes_lite.auto_balcao": "Auto Counter",
        "block.aldeoes_lite.horta": "Planter Cabinet",
        "block.aldeoes_lite.bercario": "Nursery Cabinet",
        "block.aldeoes_lite.purificador": "Purifier Chamber",
        "block.aldeoes_lite.forja_ferro": "Iron Forge Cabinet",
        "block.aldeoes_lite.incubadora": "Incubator",
        "block.aldeoes_lite.visor_bau": "Inventory Viewer",
        "item.aldeoes_lite.aldeao": "Villager",
        "itemGroup.aldeoes_lite": "Aldeões Lite",
        "key.categories.aldeoes_lite": "Aldeões Lite",
        "key.aldeoes_lite.capturar": "Capture Villager",
        "key.aldeoes_lite.ciclo_ofertas": "Cycle Offers",
        "gui.aldeoes_lite.output_items": "Output",
        "gui.aldeoes_lite.food_items": "Food",
        "gui.aldeoes_lite.input_villagers": "Villager Input",
        "gui.aldeoes_lite.output_villagers": "Villager Output",
        "gui.aldeoes_lite.input": "Inputs",
        "gui.aldeoes_lite.output": "Outputs",
        "gui.aldeoes_lite.villager_inventory": "Villager Inventory",
        "gui.aldeoes_lite.villager_equipment": "Equipment",
        "gui.aldeoes_lite.trade": "Trade",
        "gui.aldeoes_lite.trade_max": "Max",
        "gui.aldeoes_lite.cycle_short": "Cycle (C)",
        "gui.aldeoes_lite.cycle_btn": "Cycle Offers (C)",
        "gui.aldeoes_lite.discounted_from": "Discounted from %s",
        "tooltip.aldeoes_lite.purified": "Purified %s×",
    }
    write_json(lang_dir / "pt_br.json", pt_br)
    write_json(lang_dir / "en_us.json", en_us)


def generate_recipes(recipe_dir: Path) -> None:
    recipes = {
        "balcao": {
            "pattern": ["GGG", "GRG", "III"],
            "key": {"G": "minecraft:glass_pane", "R": "minecraft:redstone", "I": "minecraft:iron_ingot"},
        },
        "auto_balcao": {
            "pattern": ["GGG", "GRG", "INI"],
            "key": {"G": "minecraft:glass_pane", "R": "minecraft:redstone", "I": "minecraft:iron_ingot", "N": "minecraft:netherite_ingot"},
        },
        "horta": {
            "pattern": ["GGG", "GWG", "IDI"],
            "key": {"G": "minecraft:glass_pane", "W": "minecraft:water_bucket", "I": "minecraft:iron_ingot", "D": "minecraft:dirt"},
        },
        "bercario": {
            "pattern": ["GGG", "GBG", "IWI"],
            "key": {"G": "minecraft:glass_pane", "B": "#minecraft:beds", "I": "minecraft:iron_ingot", "W": "#minecraft:planks"},
        },
        "purificador": {
            "pattern": ["GGG", "GFG", "ICI"],
            "key": {"G": "minecraft:glass_pane", "F": "minecraft:rotten_flesh", "I": "minecraft:iron_ingot", "C": "minecraft:mossy_cobblestone"},
        },
        "forja_ferro": {
            "pattern": ["GGG", "GLG", "ISI"],
            "key": {"G": "minecraft:glass_pane", "L": "minecraft:lava_bucket", "I": "minecraft:iron_ingot", "S": "minecraft:stone"},
        },
        "incubadora": {
            "pattern": ["GGG", "G G", "IWI"],
            "key": {"G": "minecraft:glass_pane", "I": "minecraft:iron_ingot", "W": "minecraft:white_wool"},
        },
        "visor_bau": {
            "pattern": ["GGG", "GCG", "III"],
            "key": {"G": "minecraft:glass_pane", "C": "minecraft:chest", "I": "minecraft:iron_ingot"},
        },
    }
    for name, spec in recipes.items():
        write_json(
            recipe_dir / f"{name}.json",
            {
                "type": "minecraft:crafting_shaped",
                "pattern": spec["pattern"],
                "key": spec["key"],
                "result": {"id": f"aldeoes_lite:{name}"},
            },
        )


def main() -> None:
    if not RAW_ICON.exists():
        raise FileNotFoundError(f"Raw generated icon not found: {RAW_ICON}")

    make_rounded_icon(RAW_ICON, MOD_DIR / "icon.png")

    tex_block = ASSETS / "textures" / "block"
    tex_gui = ASSETS / "textures" / "gui" / "container"
    tex_block.mkdir(parents=True, exist_ok=True)
    tex_gui.mkdir(parents=True, exist_ok=True)

    # Original cabinet frame/glass/base textures
    make_metal_frame(
        tex_block / "frame_dark.png",
        base=(48, 56, 64, 255),
        hi=(78, 90, 102, 255),
        lo=(28, 34, 40, 255),
        rivet=(184, 152, 86, 255),
    )
    make_metal_frame(
        tex_block / "frame_brass.png",
        base=(178, 144, 72, 255),
        hi=(222, 192, 114, 255),
        lo=(118, 90, 42, 255),
        rivet=(240, 224, 168, 255),
    )
    make_cabinet_glass(tex_block / "cabinet_glass.png")

    make_panel_texture(tex_block / "panel_balcao.png", (62, 74, 82, 255), (52, 164, 98, 255), (36, 46, 54, 255), "emerald")
    make_panel_texture(tex_block / "panel_auto_balcao.png", (42, 46, 56, 255), (186, 56, 56, 255), (28, 32, 40, 255), "auto")
    make_panel_texture(tex_block / "panel_horta.png", (112, 78, 48, 255), (86, 58, 34, 255), (138, 100, 62, 255), "soil")
    make_panel_texture(tex_block / "panel_bercario.png", (162, 124, 76, 255), (188, 66, 66, 255), (236, 232, 224, 255), "planks")
    make_panel_texture(tex_block / "panel_purificador.png", (96, 102, 96, 255), (72, 126, 68, 255), (68, 72, 68, 255), "moss")
    make_panel_texture(tex_block / "panel_forja.png", (74, 72, 78, 255), (232, 114, 34, 255), (46, 40, 44, 255), "forge")
    make_panel_texture(tex_block / "panel_incubadora.png", (214, 212, 206, 255), (234, 224, 198, 255), (174, 164, 148, 255), "cushion")
    make_panel_texture(tex_block / "panel_visor.png", (86, 64, 42, 255), (196, 166, 86, 255), (42, 34, 26, 255), "chest")

    make_arrow_button_texture(tex_gui / "arrow_button.png")
    generate_mini_textures(tex_block)

    models_block = ASSETS / "models" / "block"
    models_item = ASSETS / "models" / "item"
    items_def = ASSETS / "items"
    blockstates = ASSETS / "blockstates"

    make_cabinet_parent_model(models_block / "gabinete.json")
    generate_mini_models(models_block)

    for block_id, panel_tex in BLOCKS:
        write_json(
            blockstates / f"{block_id}.json",
            {
                "variants": {
                    "facing=north": {"model": f"aldeoes_lite:block/{block_id}"},
                    "facing=south": {"model": f"aldeoes_lite:block/{block_id}", "y": 180},
                    "facing=west": {"model": f"aldeoes_lite:block/{block_id}", "y": 270},
                    "facing=east": {"model": f"aldeoes_lite:block/{block_id}", "y": 90},
                }
            },
        )
        write_json(
            models_block / f"{block_id}.json",
            {
                "parent": "aldeoes_lite:block/gabinete",
                "textures": {"panel": f"aldeoes_lite:block/{panel_tex}"},
            },
        )
        write_json(
            models_item / f"{block_id}.json",
            {
                "parent": f"aldeoes_lite:block/{block_id}",
                "display": STANDARD_BLOCK_DISPLAY,
            },
        )
        write_json(
            items_def / f"{block_id}.json",
            {
                "model": {
                    "type": "minecraft:model",
                    "model": f"aldeoes_lite:item/{block_id}",
                }
            },
        )

    write_json(
        models_item / "aldeao.json",
        {
            "parent": "aldeoes_lite:block/mini_villager_item",
            "display": VILLAGER_ITEM_DISPLAY,
        },
    )
    write_json(
        items_def / "aldeao.json",
        {
            "model": {
                "type": "minecraft:model",
                "model": "aldeoes_lite:item/aldeao",
            }
        },
    )

    generate_langs(ASSETS / "lang")
    generate_recipes(DATA / "recipe")

    for menu_name, slots in MENUS.items():
        write_json(DATA / "horizon" / "menu" / f"{menu_name}.json", {"slots": slots})

    write_json(DATA / "tags" / "item" / "cultivos_bloqueados.json", {"replace": False, "values": []})
    write_json(
        MC_DATA / "tags" / "block" / "mineable" / "pickaxe.json",
        {
            "replace": False,
            "values": [f"aldeoes_lite:{b}" for b, _ in BLOCKS],
        },
    )

    print(
        f"Done: {len(BLOCKS)} cabinets, {len(MENUS)} menus, 8 recipes, 2 langs, "
        "original 3D textures/models, icon.png"
    )


if __name__ == "__main__":
    main()
