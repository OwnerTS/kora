#!/usr/bin/env python3
"""Auto-generate kora/plugin/src/symbols.rs from Kora's source-of-truth files.

Reads:
  - src/gfx/symbol_ids.manda      -> KNOWN_SYMBOLS
  - src/tokens/color_scheme.manda -> COLOR_ROLES, LIGHT_COLOR_TOKENS, DARK_COLOR_TOKENS
  - src/tokens/type_scale.manda   -> TYPE_ROLES
  - src/md3e/primitives.manda     -> validates every ROLE_* / TYPE_* constant exists

Usage:
  python tools/gen_plugin_tables.py          # write plugin/src/symbols.rs
  python tools/gen_plugin_tables.py --check  # exit 1 if plugin/src/symbols.rs is stale
"""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SYMBOL_IDS_PATH = ROOT / "src" / "gfx" / "symbol_ids.manda"
COLOR_SCHEME_PATH = ROOT / "src" / "tokens" / "color_scheme.manda"
TYPE_SCALE_PATH = ROOT / "src" / "tokens" / "type_scale.manda"
PRIMITIVES_PATH = ROOT / "src" / "md3e" / "primitives.manda"
OUT_PATH = ROOT / "plugin" / "src" / "symbols.rs"

# Curated deprecated MD2 / Material Icons -> closest Material Symbols Rounded name.
# Every target is verified against KNOWN_SYMBOLS at generation time.
MD2_TO_SYMBOL: list[tuple[str, str]] = [
    ("expand_more", "KEYBOARD_ARROW_DOWN"),
    ("expand_less", "KEYBOARD_ARROW_UP"),
    ("expandmore", "KEYBOARD_ARROW_DOWN"),
    ("expandless", "KEYBOARD_ARROW_UP"),
    ("auto_awesome", "WAND_STARS"),
    ("autoawesome", "WAND_STARS"),
    ("arrow_back_ios", "CHEVRON_LEFT"),
    ("arrow_forward_ios", "CHEVRON_RIGHT"),
    ("navigate_before", "CHEVRON_LEFT"),
    ("navigate_next", "CHEVRON_RIGHT"),
    ("done", "CHECK"),
    ("clear", "CLOSE"),
    ("add_box", "ADD_CIRCLE"),
    ("home", "HOME"),
    ("search", "SEARCH"),
    ("settings", "SETTINGS"),
    ("favorite", "FAVORITE"),
    ("favorite_border", "FAVORITE"),
    ("star", "STAR"),
    ("star_border", "STAR"),
    ("star_outline", "STAR"),
    ("menu", "MENU"),
    ("more_vert", "MORE_VERT"),
    ("more_horiz", "MORE_HORIZ"),
    ("arrow_back", "ARROW_BACK"),
    ("arrow_forward", "ARROW_FORWARD"),
    ("arrow_upward", "ARROW_UPWARD"),
    ("arrow_downward", "ARROW_DOWNWARD"),
    ("check", "CHECK"),
    ("check_circle", "CHECK_CIRCLE"),
    ("close", "CLOSE"),
    ("cancel", "CANCEL"),
    ("add", "ADD"),
    ("remove", "REMOVE"),
    ("edit", "EDIT"),
    ("create", "EDIT"),
    ("delete", "DELETE"),
    ("delete_outline", "DELETE"),
    ("refresh", "REFRESH"),
    ("sync", "SYNC"),
    ("share", "SHARE"),
    ("send", "SEND"),
    ("save", "SAVE"),
    ("download", "DOWNLOAD"),
    ("file_download", "DOWNLOAD"),
    ("upload", "UPLOAD"),
    ("file_upload", "UPLOAD"),
    ("content_copy", "CONTENT_COPY"),
    ("content_paste", "CONTENT_PASTE"),
    ("undo", "UNDO"),
    ("redo", "REDO"),
    ("info", "INFO"),
    ("info_outline", "INFO"),
    ("help", "HELP"),
    ("help_outline", "HELP"),
    ("warning", "WARNING"),
    ("error", "ERROR"),
    ("error_outline", "ERROR"),
    ("notifications", "NOTIFICATIONS"),
    ("notifications_active", "NOTIFICATIONS_ACTIVE"),
    ("notifications_off", "NOTIFICATIONS_OFF"),
    ("person", "PERSON"),
    ("person_add", "PERSON_ADD"),
    ("group", "GROUP"),
    ("people", "GROUP"),
    ("account_circle", "ACCOUNT_CIRCLE"),
    ("mail", "MAIL"),
    ("email", "MAIL"),
    ("inbox", "INBOX"),
    ("chat", "CHAT"),
    ("message", "CHAT"),
    ("forum", "FORUM"),
    ("call", "CALL"),
    ("phone", "CALL"),
    ("lock", "LOCK"),
    ("lock_open", "LOCK_OPEN"),
    ("visibility", "VISIBILITY"),
    ("visibility_off", "VISIBILITY_OFF"),
    ("palette", "PALETTE"),
    ("color_lens", "PALETTE"),
    ("brush", "BRUSH"),
    ("dark_mode", "DARK_MODE"),
    ("nights_stay", "BEDTIME"),
    ("light_mode", "LIGHT_MODE"),
    ("wb_sunny", "WB_SUNNY"),
    ("play_arrow", "PLAY_ARROW"),
    ("pause", "PAUSE"),
    ("stop", "STOP"),
    ("skip_next", "SKIP_NEXT"),
    ("skip_previous", "SKIP_PREVIOUS"),
    ("replay", "REPLAY"),
    ("volume_up", "VOLUME_UP"),
    ("volume_off", "VOLUME_OFF"),
    ("music_note", "MUSIC_NOTE"),
    ("image", "IMAGE"),
    ("photo", "IMAGE"),
    ("photo_camera", "PHOTO_CAMERA"),
    ("camera_alt", "PHOTO_CAMERA"),
    ("folder", "FOLDER"),
    ("folder_open", "FOLDER_OPEN"),
    ("cloud", "CLOUD"),
    ("cloud_upload", "CLOUD_UPLOAD"),
    ("cloud_download", "CLOUD_DOWNLOAD"),
    ("calendar_today", "CALENDAR_TODAY"),
    ("event", "EVENT"),
    ("date_range", "DATE_RANGE"),
    ("schedule", "SCHEDULE"),
    ("access_time", "SCHEDULE"),
    ("alarm", "ALARM"),
    ("history", "HISTORY"),
    ("bolt", "BOLT"),
    ("flash_on", "BOLT"),
    ("speed", "SPEED"),
    ("code", "CODE"),
    ("bug_report", "BUG_REPORT"),
    ("build", "BUILD"),
    ("extension", "EXTENSION"),
    ("widgets", "WIDGETS"),
    ("dashboard", "DASHBOARD"),
    ("apps", "APPS"),
    ("grid_view", "GRID_VIEW"),
    ("list", "VIEW_LIST"),
    ("view_list", "VIEW_LIST"),
    ("layers", "LAYERS"),
    ("tune", "TUNE"),
    ("filter_list", "FILTER_LIST"),
    ("sort", "SORT"),
    ("bookmark", "BOOKMARK"),
    ("bookmark_border", "BOOKMARK"),
    ("thumb_up", "THUMB_UP"),
    ("thumb_down", "THUMB_DOWN"),
    ("shopping_cart", "SHOPPING_CART"),
    ("credit_card", "CREDIT_CARD"),
    ("location_on", "LOCATION_ON"),
    ("place", "LOCATION_ON"),
    ("map", "MAP"),
    ("wifi", "WIFI"),
    ("wifi_off", "WIFI_OFF"),
    ("bluetooth", "BLUETOOTH"),
    ("battery_full", "BATTERY_FULL"),
    ("security", "SECURITY"),
    ("shield", "SHIELD"),
    ("verified", "VERIFIED"),
    ("verified_user", "VERIFIED_USER"),
    ("key", "KEY"),
    ("vpn_key", "KEY"),
    ("fingerprint", "FINGERPRINT"),
    ("power_settings_new", "POWER_SETTINGS_NEW"),
    ("logout", "LOGOUT"),
    ("exit_to_app", "LOGOUT"),
    ("zoom_in", "ZOOM_IN"),
    ("zoom_out", "ZOOM_OUT"),
    ("fullscreen", "FULLSCREEN"),
    ("fullscreen_exit", "FULLSCREEN_EXIT"),
    ("open_in_new", "OPEN_IN_NEW"),
    ("launch", "OPEN_IN_NEW"),
    ("link", "LINK"),
    ("attach_file", "ATTACH_FILE"),
    ("flag", "FLAG"),
    ("archive", "ARCHIVE"),
    ("print", "PRINT"),
    ("qr_code", "QR_CODE"),
    ("description", "DESCRIPTION"),
    ("title", "TITLE"),
    ("keyboard", "KEYBOARD"),
    ("check_box", "CHECK_BOX"),
    ("check_box_outline_blank", "CHECK_BOX_OUTLINE_BLANK"),
    ("indeterminate_check_box", "INDETERMINATE_CHECK_BOX"),
    ("radio_button_checked", "RADIO_BUTTON_CHECKED"),
    ("radio_button_unchecked", "RADIO_BUTTON_UNCHECKED"),
    ("toggle_on", "TOGGLE_ON"),
    ("toggle_off", "TOGGLE_OFF"),
    ("drag_indicator", "DRAG_INDICATOR"),
    ("drag_handle", "DRAG_HANDLE"),
    ("swipe", "SWIPE"),
    ("touch_app", "TOUCH_APP"),
]


def camel_to_screaming(name: str) -> str:
    return re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name).upper()


def parse_symbols(path: pathlib.Path) -> list[str]:
    text = path.read_text(encoding="utf-8")
    return re.findall(r"^\s+const\s+([A-Z0-9_]+)\s*:\s*i32\s*=", text, re.M)


def parse_primitive_consts(path: pathlib.Path) -> tuple[set[str], set[str]]:
    text = path.read_text(encoding="utf-8")
    roles = set(re.findall(r"static const (ROLE_[A-Z0-9_]+)\s*:\s*i32", text))
    types = set(re.findall(r"static const (TYPE_[A-Z0-9_]+)\s*:\s*i32", text))
    return roles, types


def parse_scheme_hexes(text: str, fn_name: str) -> dict[str, int]:
    m = re.search(rf"static fn {fn_name}\(\) -> ColorScheme:\n(.*?)(?=\n    static fn |\n    fn |\Z)", text, re.S)
    if not m:
        raise RuntimeError(f"Could not find {fn_name}() in color_scheme.manda")
    out: dict[str, int] = {}
    for field, hex_val in re.findall(r"^\s+s\.(\w+)\s*=\s*(0x[0-9A-Fa-f]{8})\b", m.group(1), re.M):
        out[field] = int(hex_val, 16)
    return out


def parse_content_color_map(primitives_text: str) -> dict[str, str]:
    m = re.search(r"static fn contentColorFor\(role: i32\) -> i32:\n(.*?)(?=\n    static fn |\Z)", primitives_text, re.S)
    out: dict[str, str] = {}
    if not m:
        return out
    for k, v in re.findall(r"(ROLE_[A-Z0-9_]+)\s*->\s*return\s+(ROLE_[A-Z0-9_]+)", m.group(1)):
        out[k] = v
    return out


def parse_color_roles(
    color_scheme_path: pathlib.Path,
    primitives_path: pathlib.Path,
    valid_roles: set[str],
) -> tuple[list[tuple[str, str, str, int, int]], list[tuple[str, str, int]], list[tuple[str, str, int]]]:
    cs_text = color_scheme_path.read_text(encoding="utf-8")
    prim_text = primitives_path.read_text(encoding="utf-8")
    fields = re.findall(r"^\s+var\s+(\w+)\s*:\s*i32\s*=\s*(0x[0-9A-Fa-f]{8})", cs_text, re.M)
    light_map = parse_scheme_hexes(cs_text, "lightBaseline")
    dark_map = parse_scheme_hexes(cs_text, "darkBaseline")
    on_map = parse_content_color_map(prim_text)

    roles: list[tuple[str, str, str, int, int]] = []
    seen: set[str] = set()
    for field, default_hex in fields:
        role_const = "ROLE_" + camel_to_screaming(field)
        if role_const not in valid_roles or role_const in seen:
            continue
        seen.add(role_const)
        on_const = on_map.get(role_const, "ROLE_ON_SURFACE")
        lh = light_map.get(field, int(default_hex, 16))
        dh = dark_map.get(field, lh)
        roles.append((field, f"Md3eStyle.{role_const}", f"Md3eStyle.{on_const}", lh, dh))

    # Add transparent pseudo-role if present in Md3eStyle.
    if "ROLE_TRANSPARENT" in valid_roles and "ROLE_TRANSPARENT" not in seen:
        roles.append(("transparent", "Md3eStyle.ROLE_TRANSPARENT", "Md3eStyle.ROLE_ON_SURFACE", 0x00000000, 0x00000000))

    # Light & dark token lists for nearest-token color suggestions (skip transparent/none).
    light_tokens = [(f, f"colors.{f}", lh) for (f, _, _, lh, _) in roles if f != "transparent"]
    dark_tokens = [(f, f"colors.{f}", dh) for (f, _, _, _, dh) in roles if f != "transparent"]
    return roles, light_tokens, dark_tokens


def parse_type_roles(type_scale_path: pathlib.Path, valid_types: set[str]) -> list[tuple[str, str]]:
    text = type_scale_path.read_text(encoding="utf-8")
    m = re.search(r"class TypeScale:\n(.*?)(?=\n    init\(|\Z)", text, re.S)
    if not m:
        raise RuntimeError("Could not find class TypeScale in type_scale.manda")
    fields = re.findall(r"^\s+var\s+(\w+)\s*:\s*TextStyleDef\b", m.group(1), re.M)
    entries: list[tuple[str, str]] = []
    seen_dsl: set[str] = set()
    for field in fields:
        if field.endswith("Emphasized"):
            base = field[: -len("Emphasized")]
            const_name = "TYPE_" + camel_to_screaming(base) + "_EMP"
            if const_name not in valid_types:
                continue
            short_alias = base + "Emp"
            if short_alias not in seen_dsl:
                seen_dsl.add(short_alias)
                entries.append((short_alias, f"Md3eStyle.{const_name}"))
            if field not in seen_dsl:
                seen_dsl.add(field)
                entries.append((field, f"Md3eStyle.{const_name}"))
        else:
            const_name = "TYPE_" + camel_to_screaming(field)
            if const_name not in valid_types:
                continue
            if field not in seen_dsl:
                seen_dsl.add(field)
                entries.append((field, f"Md3eStyle.{const_name}"))
    return entries


def format_symbols_rs(
    symbols: list[str],
    roles: list[tuple[str, str, str, int, int]],
    type_roles: list[tuple[str, str]],
    light_tokens: list[tuple[str, str, int]],
    dark_tokens: list[tuple[str, str, int]],
    md2_map: list[tuple[str, str]],
) -> str:
    lines: list[str] = [
        "//! GENERATED FILE - DO NOT EDIT BY HAND.",
        "//! Generated by `tools/gen_plugin_tables.py` from:",
        "//! - `src/gfx/symbol_ids.manda`",
        "//! - `src/tokens/color_scheme.manda`",
        "//! - `src/tokens/type_scale.manda`",
        "//! - `src/md3e/primitives.manda`",
        "",
        "#[derive(Clone, Copy, Debug)]",
        "#[allow(dead_code)]",
        "pub struct ColorRoleSpec {",
        "    pub dsl_name: &'static str,",
        "    pub role_const: &'static str,",
        "    pub on_const: &'static str,",
        "    pub light_argb: u32,",
        "    pub dark_argb: u32,",
        "}",
        "",
        f"/// All {len(symbols)} Material Symbols Rounded constants from `src/gfx/symbol_ids.manda`.",
        "pub const KNOWN_SYMBOLS: &[&str] = &[",
    ]
    row: list[str] = []
    for sym in symbols:
        row.append(f'"{sym}"')
        if len(row) == 5:
            lines.append("    " + ", ".join(row) + ",")
            row.clear()
    if row:
        lines.append("    " + ", ".join(row) + ",")
    lines.append("];")
    lines.append("")

    lines.append(f"/// All {len(roles)} semantic MD3e color roles from `src/tokens/color_scheme.manda`.")
    lines.append("pub const COLOR_ROLES: &[ColorRoleSpec] = &[")
    for dsl_name, role_const, on_const, lh, dh in roles:
        lines.append(
            f'    ColorRoleSpec {{ dsl_name: "{dsl_name}", role_const: "{role_const}", on_const: "{on_const}", light_argb: 0x{lh:08X}, dark_argb: 0x{dh:08X} }},'
        )
    lines.append("];")
    lines.append("")

    lines.append(f"/// All {len(type_roles)} MD3e typography role names (including `*Emp` aliases).")
    lines.append("pub const TYPE_ROLES: &[(&str, &str)] = &[")
    for dsl_name, const_name in type_roles:
        lines.append(f'    ("{dsl_name}", "{const_name}"),')
    lines.append("];")
    lines.append("")

    lines.append("/// Baseline light palette entries for nearest-token color diagnostics (KORA011).")
    lines.append("pub const LIGHT_COLOR_TOKENS: &[(&str, &str, u32)] = &[")
    for name, expr, argb in light_tokens:
        lines.append(f'    ("{name}", "{expr}", 0x{argb:08X}),')
    lines.append("];")
    lines.append("")

    lines.append("/// Baseline dark palette entries for nearest-token color diagnostics (KORA011).")
    lines.append("pub const DARK_COLOR_TOKENS: &[(&str, &str, u32)] = &[")
    for name, expr, argb in dark_tokens:
        lines.append(f'    ("{name}", "{expr}", 0x{argb:08X}),')
    lines.append("];")
    lines.append("")

    lines.append("/// Deprecated MD2 icon name -> Material Symbols Rounded replacement.")
    lines.append("pub const MD2_TO_SYMBOL: &[(&str, &str)] = &[")
    for md2, target in md2_map:
        lines.append(f'    ("{md2}", "{target}"),')
    lines.append("];")
    lines.append("")

    lines.extend([
        "pub fn is_known_symbol(name: &str) -> bool {",
        '    let norm = name.trim().strip_prefix("Symbol.").unwrap_or(name.trim());',
        "    KNOWN_SYMBOLS.iter().any(|s| *s == norm)",
        "}",
        "",
        "pub fn lookup_color_role(name: &str) -> Option<&'static ColorRoleSpec> {",
        "    let key = name.trim();",
        "    COLOR_ROLES.iter().find(|r| r.dsl_name == key)",
        "}",
        "",
        "pub fn lookup_type_role(name: &str) -> Option<&'static str> {",
        "    let key = name.trim();",
        "    TYPE_ROLES.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)",
        "}",
        "",
        "pub fn lookup_md2_replacement(raw: &str) -> Option<&'static str> {",
        "    let tail = raw.trim().rsplit('.').next().unwrap_or(raw.trim());",
        "    let norm = tail.to_ascii_lowercase();",
        "    MD2_TO_SYMBOL.iter().find(|(k, _)| *k == norm).map(|(_, v)| *v)",
        "}",
        "",
        "pub fn is_md2_icon_ref(s: &str) -> bool {",
        '    s.contains("Icons.Default")',
        '        || s.contains("Icons.Filled")',
        '        || s.contains("Icons.Rounded")',
        '        || s.contains("Icons.Outlined")',
        '        || s.contains("material-icons")',
        '        || s.contains("material.icons")',
        '        || s.contains("androidx.compose.material.icons")',
        "}",
        "",
    ])
    return "\n".join(lines)


def main() -> int:
    check_only = "--check" in sys.argv[1:]
    symbols = parse_symbols(SYMBOL_IDS_PATH)
    if not symbols:
        raise RuntimeError("No symbols parsed from symbol_ids.manda")
    sym_set = set(symbols)
    for md2, target in MD2_TO_SYMBOL:
        if target not in sym_set:
            raise RuntimeError(f"MD2_TO_SYMBOL entry '{md2}' targets unknown symbol '{target}'")

    valid_roles, valid_types = parse_primitive_consts(PRIMITIVES_PATH)
    roles, light_tokens, dark_tokens = parse_color_roles(COLOR_SCHEME_PATH, PRIMITIVES_PATH, valid_roles)
    type_roles = parse_type_roles(TYPE_SCALE_PATH, valid_types)

    rendered = format_symbols_rs(symbols, roles, type_roles, light_tokens, dark_tokens, MD2_TO_SYMBOL)
    if check_only:
        if not OUT_PATH.exists():
            print(f"MISSING: {OUT_PATH}", file=sys.stderr)
            return 1
        existing = OUT_PATH.read_text(encoding="utf-8")
        if existing != rendered:
            print(f"STALE: {OUT_PATH} differs from generated tables", file=sys.stderr)
            return 1
        print(f"OK: {OUT_PATH} up-to-date ({len(symbols)} symbols, {len(roles)} color roles, {len(type_roles)} type roles)")
        return 0

    OUT_PATH.write_text(rendered, encoding="utf-8", newline="\n")
    print(f"Generated {OUT_PATH}: {len(symbols)} symbols, {len(roles)} color roles, {len(type_roles)} type roles, {len(MD2_TO_SYMBOL)} MD2 mappings")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
