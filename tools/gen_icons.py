#!/usr/bin/env python3
"""Download official Google Material Symbols Rounded SVGs (FILL=0 and FILL=1)
from @material-symbols/svg-400 via jsDelivr CDN, convert every SVG path
into compact absolute M/L/C/Q/Z command streams quantized to u16 [0..2400],
and write:
  1. d:\\AntiCompose\\kora\\assets\\bin\\icons.bin
  2. d:\\AntiCompose\\kora\\src\\gfx\\symbol_ids.manda

Binary format (little-endian):
  Header (8 bytes):
    magic:       b"KICO" (4 bytes)
    version:     u16 = 1
    symbolCount: u16 = N
  Directory (N * 12 bytes):
    outlinedOffset:  u32
    outlinedByteLen: u16
    filledOffset:    u32
    filledByteLen:   u16
  Command stream:
    0x01 + x:u16 y:u16                            (moveTo)
    0x02 + x:u16 y:u16                            (lineTo)
    0x03 + x1:u16 y1:u16 x2:u16 y2:u16 x:u16 y:u16 (cubicTo)
    0x04 + x1:u16 y1:u16 x:u16 y:u16              (quadTo)
    0x05                                          (close)
  Quantization:
    px = u16 / 2400.0f  (maps viewBox [vx..vx+vw] x [vy..vy+vh] to [0..2400])
"""

from __future__ import annotations

import concurrent.futures
import math
import os
import re
import struct
import tempfile
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Dict, List, Optional, Tuple

ROOT = Path(__file__).resolve().parent.parent
CDN_BASE = "https://cdn.jsdelivr.net/npm/@material-symbols/svg-400@0.51.0/rounded"
CACHE_DIR = os.environ.get("KORA_ICON_CACHE", os.path.join(tempfile.gettempdir(), "kora_sym_cache"))
OUT_BIN = str(ROOT / "assets" / "bin" / "icons.bin")
OUT_MANDA = str(ROOT / "src" / "gfx" / "symbol_ids.manda")
QUANT_MAX = 2400

# Curated 212 modern Material Symbols Rounded UI icons (zero legacy MD2 names)
SYMBOL_NAMES_RAW: List[str] = [
    # Navigation & Shell (18)
    "home", "explore", "menu", "menu_open", "more_vert", "more_horiz",
    "apps", "grid_view", "view_list", "dashboard", "space_dashboard", "widgets",
    "layers", "category", "wand_stars", "rocket_launch", "extension", "workspaces",
    # Arrows & Chevrons (16)
    "arrow_back", "arrow_forward", "arrow_upward", "arrow_downward",
    "chevron_left", "chevron_right", "keyboard_arrow_down", "keyboard_arrow_up",
    "unfold_more", "unfold_less", "swap_horiz", "swap_vert",
    "open_in_new", "fullscreen", "fullscreen_exit", "sync_alt",
    # Core Actions (26)
    "add", "remove", "close", "check", "done_all", "search", "refresh", "sync",
    "edit", "delete", "save", "share", "download", "upload",
    "content_copy", "content_paste", "undo", "redo",
    "send", "archive", "print", "qr_code", "link", "attach_file", "flag", "logout",
    # Selection, Toggles & Favorites (24)
    "favorite", "star", "stars", "bookmark", "thumb_up", "thumb_down",
    "radio_button_checked", "radio_button_unchecked",
    "check_box", "check_box_outline_blank", "indeterminate_check_box",
    "toggle_on", "toggle_off", "keep", "label", "sell",
    "visibility", "visibility_off", "lock", "lock_open", "key", "shield",
    "verified", "verified_user",
    # Settings, Theme, Motion & Dev (27)
    "settings", "tune", "sliders", "filter_list", "filter_alt", "sort",
    "palette", "format_paint", "brush", "colorize", "contrast",
    "light_mode", "dark_mode", "gradient", "blur_on", "animation",
    "motion_photos_on", "speed", "bolt", "timer", "memory",
    "code", "terminal", "bug_report", "build", "science", "analytics",
    # Text & Formatting (14)
    "format_bold", "format_italic", "format_underlined", "format_strikethrough",
    "format_align_left", "format_align_center", "format_align_right",
    "format_list_bulleted", "format_list_numbered", "checklist",
    "title", "text_fields", "description", "keyboard",
    # Communication & People (16)
    "person", "person_add", "group", "account_circle", "face",
    "mail", "inbox", "drafts", "chat", "chat_bubble", "forum",
    "call", "videocam", "mic", "mic_off", "notifications",
    # Notifications & Status (11)
    "notifications_active", "notifications_off", "campaign",
    "info", "help", "warning", "error", "check_circle", "cancel",
    "add_circle", "do_not_disturb_on",
    # Time & Calendar (8)
    "schedule", "alarm", "calendar_today", "calendar_month",
    "event", "date_range", "history", "update",
    # Media & Files (20)
    "play_arrow", "pause", "stop", "skip_next", "skip_previous", "replay",
    "volume_up", "volume_off", "music_note", "headphones",
    "image", "photo_camera", "movie", "folder", "folder_open",
    "cloud", "cloud_upload", "cloud_download", "stacks", "deployed_code",
    # System, Interaction & Device (32)
    "wifi", "wifi_off", "bluetooth", "signal_cellular_alt", "battery_full",
    "location_on", "map", "shopping_cart", "credit_card", "payments", "wallet",
    "store", "eco", "wb_sunny", "bedtime", "water_drop", "local_fire_department",
    "diamond", "circle", "square", "drag_indicator", "drag_handle",
    "swipe", "touch_app", "zoom_in", "zoom_out",
    "tablet", "laptop_mac", "database", "security", "fingerprint",
    "power_settings_new",
]

# Deduplicate while preserving order
SYMBOL_NAMES: List[str] = []
_seen = set()
for _n in SYMBOL_NAMES_RAW:
    if _n not in _seen:
        _seen.add(_n)
        SYMBOL_NAMES.append(_n)


def fetch_svg(name: str, filled: bool) -> Optional[str]:
    os.makedirs(CACHE_DIR, exist_ok=True)
    fname = f"{name}-fill.svg" if filled else f"{name}.svg"
    cache_path = os.path.join(CACHE_DIR, fname)
    if os.path.exists(cache_path):
        with open(cache_path, "r", encoding="utf-8") as f:
            data = f.read()
        return data if "<svg" in data else None
    url = f"{CDN_BASE}/{fname}"
    req = urllib.request.Request(url, headers={"User-Agent": "kora-gen-icons/1.0"})
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            if resp.status != 200:
                return None
            data = resp.read().decode("utf-8")
        with open(cache_path, "w", encoding="utf-8") as f:
            f.write(data)
        return data
    except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError):
        return None


TOKEN_RE = re.compile(r"[MmLlHhVvCcSsQqTtAaZz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")


def arc_to_cubics(
    x1: float, y1: float, rx: float, ry: float, phi_deg: float,
    large_arc: int, sweep: int, x2: float, y2: float,
) -> List[Tuple[float, float, float, float, float, float]]:
    """W3C SVG 1.1 Appendix F.6.5/F.6.6 endpoint-to-center arc conversion."""
    if x1 == x2 and y1 == y2:
        return []
    rx = abs(rx)
    ry = abs(ry)
    if rx == 0.0 or ry == 0.0:
        return [(x1, y1, x2, y2, x2, y2)]

    phi = math.radians(phi_deg % 360.0)
    cos_p = math.cos(phi)
    sin_p = math.sin(phi)

    dx2 = (x1 - x2) * 0.5
    dy2 = (y1 - y2) * 0.5
    x1p = cos_p * dx2 + sin_p * dy2
    y1p = -sin_p * dx2 + cos_p * dy2

    rx_sq = rx * rx
    ry_sq = ry * ry
    x1p_sq = x1p * x1p
    y1p_sq = y1p * y1p

    lam = x1p_sq / rx_sq + y1p_sq / ry_sq
    if lam > 1.0:
        s = math.sqrt(lam)
        rx *= s
        ry *= s
        rx_sq = rx * rx
        ry_sq = ry * ry

    sign = -1.0 if (large_arc == sweep) else 1.0
    num = max(0.0, rx_sq * ry_sq - rx_sq * y1p_sq - ry_sq * x1p_sq)
    den = max(1e-12, rx_sq * y1p_sq + ry_sq * x1p_sq)
    coef = sign * math.sqrt(num / den)

    cxp = coef * (rx * y1p) / ry
    cyp = coef * -(ry * x1p) / rx

    cx = cos_p * cxp - sin_p * cyp + (x1 + x2) * 0.5
    cy = sin_p * cxp + cos_p * cyp + (y1 + y2) * 0.5

    def vec_angle(ux: float, uy: float, vx: float, vy: float) -> float:
        dot = ux * vx + uy * vy
        n = math.hypot(ux, uy) * math.hypot(vx, vy)
        c = max(-1.0, min(1.0, dot / max(1e-12, n)))
        ang = math.acos(c)
        return -ang if (ux * vy - uy * vx) < 0.0 else ang

    ux = (x1p - cxp) / rx
    uy = (y1p - cyp) / ry
    vx = (-x1p - cxp) / rx
    vy = (-y1p - cyp) / ry

    theta1 = vec_angle(1.0, 0.0, ux, uy)
    dtheta = vec_angle(ux, uy, vx, vy)
    if sweep == 0 and dtheta > 0.0:
        dtheta -= 2.0 * math.pi
    elif sweep == 1 and dtheta < 0.0:
        dtheta += 2.0 * math.pi

    segs = max(1, int(math.ceil(abs(dtheta) / (math.pi * 0.5))))
    dt = dtheta / segs
    alpha = math.sin(dt) * (math.sqrt(4.0 + 3.0 * math.tan(dt * 0.5) ** 2) - 1.0) / 3.0

    cubics: List[Tuple[float, float, float, float, float, float]] = []
    t = theta1
    for _ in range(segs):
        t_next = t + dt
        ct, st = math.cos(t), math.sin(t)
        cn, sn = math.cos(t_next), math.sin(t_next)

        ex1 = rx * ct
        ey1 = ry * st
        dex1 = -rx * st
        dey1 = ry * ct

        ex2 = rx * cn
        ey2 = ry * sn
        dex2 = -rx * sn
        dey2 = ry * cn

        def to_world(px: float, py: float) -> Tuple[float, float]:
            return (cos_p * px - sin_p * py + cx, sin_p * px + cos_p * py + cy)

        c1 = to_world(ex1 + alpha * dex1, ey1 + alpha * dey1)
        c2 = to_world(ex2 - alpha * dex2, ey2 - alpha * dey2)
        p2 = to_world(ex2, ey2)
        cubics.append((c1[0], c1[1], c2[0], c2[1], p2[0], p2[1]))
        t = t_next
    return cubics


def parse_svg_path_d(d: str) -> List[Tuple]:
    """Parse SVG path d string into absolute commands:
    ('M', x, y), ('L', x, y), ('C', x1, y1, x2, y2, x, y), ('Q', x1, y1, x, y), ('Z',)
    Drops degenerate empty subpaths (M x y Z with zero drawing commands).
    """
    tokens = TOKEN_RE.findall(d)
    cmds: List[Tuple] = []
    i = 0
    n = len(tokens)
    cmd = ""
    cx = cy = 0.0
    sx = sy = 0.0
    last_ctrl: Optional[Tuple[str, float, float]] = None

    def is_cmd(tok: str) -> bool:
        return len(tok) == 1 and tok.isalpha()

    def next_num() -> float:
        nonlocal i
        v = float(tokens[i])
        i += 1
        return v

    while i < n:
        if is_cmd(tokens[i]):
            cmd = tokens[i]
            i += 1
        elif not cmd:
            raise ValueError(f"Path does not start with command: {d[:40]}")

        if cmd in ("M", "m"):
            first = True
            is_rel = (cmd == "m")
            while i < n and not is_cmd(tokens[i]):
                x = next_num()
                y = next_num()
                if is_rel:
                    x += cx
                    y += cy
                if first:
                    cmds.append(("M", x, y))
                    sx, sy = x, y
                    first = False
                    cmd = "l" if is_rel else "L"
                else:
                    cmds.append(("L", x, y))
                cx, cy = x, y
                last_ctrl = None
        elif cmd in ("L", "l"):
            while i < n and not is_cmd(tokens[i]):
                x = next_num()
                y = next_num()
                if cmd == "l":
                    x += cx
                    y += cy
                cmds.append(("L", x, y))
                cx, cy = x, y
                last_ctrl = None
        elif cmd in ("H", "h"):
            while i < n and not is_cmd(tokens[i]):
                x = next_num()
                if cmd == "h":
                    x += cx
                cmds.append(("L", x, cy))
                cx = x
                last_ctrl = None
        elif cmd in ("V", "v"):
            while i < n and not is_cmd(tokens[i]):
                y = next_num()
                if cmd == "v":
                    y += cy
                cmds.append(("L", cx, y))
                cy = y
                last_ctrl = None
        elif cmd in ("C", "c"):
            while i < n and not is_cmd(tokens[i]):
                x1, y1, x2, y2, x, y = (next_num() for _ in range(6))
                if cmd == "c":
                    x1 += cx; y1 += cy
                    x2 += cx; y2 += cy
                    x += cx; y += cy
                cmds.append(("C", x1, y1, x2, y2, x, y))
                last_ctrl = ("C", x2, y2)
                cx, cy = x, y
        elif cmd in ("S", "s"):
            while i < n and not is_cmd(tokens[i]):
                x2, y2, x, y = (next_num() for _ in range(4))
                if cmd == "s":
                    x2 += cx; y2 += cy
                    x += cx; y += cy
                if last_ctrl and last_ctrl[0] == "C":
                    x1 = 2.0 * cx - last_ctrl[1]
                    y1 = 2.0 * cy - last_ctrl[2]
                else:
                    x1, y1 = cx, cy
                cmds.append(("C", x1, y1, x2, y2, x, y))
                last_ctrl = ("C", x2, y2)
                cx, cy = x, y
        elif cmd in ("Q", "q"):
            while i < n and not is_cmd(tokens[i]):
                x1, y1, x, y = (next_num() for _ in range(4))
                if cmd == "q":
                    x1 += cx; y1 += cy
                    x += cx; y += cy
                cmds.append(("Q", x1, y1, x, y))
                last_ctrl = ("Q", x1, y1)
                cx, cy = x, y
        elif cmd in ("T", "t"):
            while i < n and not is_cmd(tokens[i]):
                x, y = next_num(), next_num()
                if cmd == "t":
                    x += cx; y += cy
                if last_ctrl and last_ctrl[0] == "Q":
                    x1 = 2.0 * cx - last_ctrl[1]
                    y1 = 2.0 * cy - last_ctrl[2]
                else:
                    x1, y1 = cx, cy
                cmds.append(("Q", x1, y1, x, y))
                last_ctrl = ("Q", x1, y1)
                cx, cy = x, y
        elif cmd in ("A", "a"):
            while i < n and not is_cmd(tokens[i]):
                rx = next_num()
                ry = next_num()
                rot = next_num()
                laf = int(next_num())
                sf = int(next_num())
                x = next_num()
                y = next_num()
                if cmd == "a":
                    x += cx; y += cy
                for (c1x, c1y, c2x, c2y, ex, ey) in arc_to_cubics(cx, cy, rx, ry, rot, laf, sf, x, y):
                    cmds.append(("C", c1x, c1y, c2x, c2y, ex, ey))
                cx, cy = x, y
                last_ctrl = None
        elif cmd in ("Z", "z"):
            cmds.append(("Z",))
            cx, cy = sx, sy
            last_ctrl = None
            cmd = ""
        else:
            raise ValueError(f"Unsupported SVG command '{cmd}'")

    # Filter out degenerate subpaths (e.g. Material Symbols anchor markers like 'm320-293Z')
    cleaned: List[Tuple] = []
    sub: List[Tuple] = []
    for c in cmds:
        if c[0] == "M":
            if sub and any(x[0] in ("L", "C", "Q") for x in sub):
                cleaned.extend(sub)
            sub = [c]
        else:
            sub.append(c)
            if c[0] == "Z":
                if any(x[0] in ("L", "C", "Q") for x in sub):
                    cleaned.extend(sub)
                sub = []
    if sub and any(x[0] in ("L", "C", "Q") for x in sub):
        cleaned.extend(sub)
    return cleaned


def encode_svg_to_bytes(svg_text: str) -> bytes:
    root = ET.fromstring(svg_text)
    vb_str = root.attrib.get("viewBox", "0 -960 960 960")
    vx, vy, vw, vh = [float(p) for p in vb_str.replace(",", " ").split()]

    def qx(x: float) -> int:
        v = round((x - vx) / vw * QUANT_MAX)
        return 0 if v < 0 else (QUANT_MAX if v > QUANT_MAX else v)

    def qy(y: float) -> int:
        v = round((y - vy) / vh * QUANT_MAX)
        return 0 if v < 0 else (QUANT_MAX if v > QUANT_MAX else v)

    buf = bytearray()
    for elem in root.iter():
        tag = elem.tag.split("}")[-1]
        if tag == "path":
            d = elem.attrib.get("d", "")
            if not d:
                continue
            for c in parse_svg_path_d(d):
                op = c[0]
                if op == "M":
                    buf.extend(struct.pack("<BHH", 0x01, qx(c[1]), qy(c[2])))
                elif op == "L":
                    buf.extend(struct.pack("<BHH", 0x02, qx(c[1]), qy(c[2])))
                elif op == "C":
                    buf.extend(struct.pack("<BHHHHHH", 0x03, qx(c[1]), qy(c[2]), qx(c[3]), qy(c[4]), qx(c[5]), qy(c[6])))
                elif op == "Q":
                    buf.extend(struct.pack("<BHHHH", 0x04, qx(c[1]), qy(c[2]), qx(c[3]), qy(c[4])))
                elif op == "Z":
                    buf.append(0x05)
        elif tag == "circle":
            cx = float(elem.attrib["cx"])
            cy = float(elem.attrib["cy"])
            r = float(elem.attrib["r"])
            k = 0.5522847498 * r
            buf.extend(struct.pack("<BHH", 0x01, qx(cx + r), qy(cy)))
            buf.extend(struct.pack("<BHHHHHH", 0x03, qx(cx + r), qy(cy + k), qx(cx + k), qy(cy + r), qx(cx), qy(cy + r)))
            buf.extend(struct.pack("<BHHHHHH", 0x03, qx(cx - k), qy(cy + r), qx(cx - r), qy(cy + k), qx(cx - r), qy(cy)))
            buf.extend(struct.pack("<BHHHHHH", 0x03, qx(cx - r), qy(cy - k), qx(cx - k), qy(cy - r), qx(cx), qy(cy - r)))
            buf.extend(struct.pack("<BHHHHHH", 0x03, qx(cx + k), qy(cy - r), qx(cx + r), qy(cy - k), qx(cx + r), qy(cy)))
            buf.append(0x05)
        elif tag == "rect":
            x = float(elem.attrib.get("x", 0))
            y = float(elem.attrib.get("y", 0))
            w = float(elem.attrib["width"])
            h = float(elem.attrib["height"])
            buf.extend(struct.pack("<BHH", 0x01, qx(x), qy(y)))
            buf.extend(struct.pack("<BHH", 0x02, qx(x + w), qy(y)))
            buf.extend(struct.pack("<BHH", 0x02, qx(x + w), qy(y + h)))
            buf.extend(struct.pack("<BHH", 0x02, qx(x), qy(y + h)))
            buf.append(0x05)
    return bytes(buf)


def fetch_pair(name: str) -> Tuple[str, Optional[str], Optional[str]]:
    out = fetch_svg(name, False)
    fil = fetch_svg(name, True)
    return (name, out, fil)


def main() -> None:
    print(f"Fetching {len(SYMBOL_NAMES)} Material Symbols Rounded pairs from {CDN_BASE} ...")
    results: Dict[str, Tuple[Optional[str], Optional[str]]] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=16) as pool:
        for name, out_svg, fil_svg in pool.map(fetch_pair, SYMBOL_NAMES):
            results[name] = (out_svg, fil_svg)

    kept: List[Tuple[str, bytes, bytes, bool]] = []
    missing: List[str] = []
    distinct_filled = 0
    for name in SYMBOL_NAMES:
        out_svg, fil_svg = results[name]
        if out_svg is None:
            missing.append(name)
            continue
        out_bytes = encode_svg_to_bytes(out_svg)
        if not out_bytes:
            missing.append(name)
            continue
        if fil_svg is not None:
            fil_bytes = encode_svg_to_bytes(fil_svg)
            if fil_bytes:
                has_distinct = (fil_bytes != out_bytes)
                if has_distinct:
                    distinct_filled += 1
            else:
                fil_bytes = out_bytes
                has_distinct = False
        else:
            fil_bytes = out_bytes
            has_distinct = False
        if len(out_bytes) > 65535 or len(fil_bytes) > 65535:
            raise ValueError(f"Symbol {name} exceeds u16 byte length")
        kept.append((name, out_bytes, fil_bytes, has_distinct))

    print(f"Fetched & encoded {len(kept)} symbols ({distinct_filled} with distinct filled variants), {len(missing)} missing: {missing}")

    if len(kept) < 180 or len(kept) > 220:
        print(f"WARNING: symbol count {len(kept)} outside target [180..220]")

    # Pack icons.bin
    header_size = 8
    dir_size = len(kept) * 12
    offset = header_size + dir_size
    directory = bytearray()
    payload = bytearray()
    blob_dedup: Dict[bytes, int] = {}

    for name, out_b, fil_b, _ in kept:
        if out_b in blob_dedup:
            out_off = blob_dedup[out_b]
        else:
            out_off = offset
            blob_dedup[out_b] = out_off
            payload.extend(out_b)
            offset += len(out_b)

        if fil_b in blob_dedup:
            fil_off = blob_dedup[fil_b]
        else:
            fil_off = offset
            blob_dedup[fil_b] = fil_off
            payload.extend(fil_b)
            offset += len(fil_b)

        directory.extend(struct.pack("<IH I H".replace(" ", ""), out_off, len(out_b), fil_off, len(fil_b)))

    header = struct.pack("<4sHH", b"KICO", 1, len(kept))
    bin_blob = header + directory + payload
    os.makedirs(os.path.dirname(OUT_BIN), exist_ok=True)
    with open(OUT_BIN, "wb") as f:
        f.write(bin_blob)
    print(f"Wrote {OUT_BIN}: {len(bin_blob)} bytes ({len(kept)} symbols)")

    # Emit src/gfx/symbol_ids.manda
    lines: List[str] = [
        "# GENERATED FILE - DO NOT EDIT BY HAND",
        "# Generated by tools/gen_icons.py from official @material-symbols/svg-400@0.51.0 rounded SVGs.",
        "package kora.gfx",
        "",
        "object Symbol:",
    ]
    for idx, (name, _, _, _) in enumerate(kept):
        const_name = name.upper()
        lines.append(f"    const {const_name}: i32 = {idx}")
    lines.append("")
    lines.append(f"    static fn count() -> i32 = {len(kept)}")
    lines.append("")
    lines.append("    static fn nameOf(id: i32) -> String:")
    lines.append("        when id:")
    for idx, (name, _, _, _) in enumerate(kept):
        lines.append(f'            {idx} -> return "{name}"')
    lines.append('            else -> return ""')
    lines.append("")
    lines.append("    static fn findByName(name: String) -> i32:")
    lines.append("        when name:")
    for idx, (name, _, _, _) in enumerate(kept):
        lines.append(f'            "{name}" -> return {idx}')
    lines.append("            else -> return -1")
    lines.append("")

    os.makedirs(os.path.dirname(OUT_MANDA), exist_ok=True)
    with open(OUT_MANDA, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))
    print(f"Wrote {OUT_MANDA}: {len(kept)} symbol IDs, {os.path.getsize(OUT_MANDA)} bytes")


if __name__ == "__main__":
    main()
