#!/usr/bin/env python3
"""Parse all 132 Kotlin token files in androidx.compose.material3.tokens
(plus defaults from ScrollField.kt and InteractiveScrollbar.kt) and emit
d:\\AntiCompose\\kora\\src\\tokens\\generated_tokens.manda in canonical GL-26.

Every emitted value is a resolved primitive const literal (i32, f32, or String)
with zero cross-object initialization ordering dependencies.
"""

from __future__ import annotations

import glob
import os
import re
from typing import Dict, List, Optional, Tuple

TOKENS_DIR = r"d:\AntiCompose\androidx\compose\material3\material3\src\commonMain\kotlin\androidx\compose\material3\tokens"
SCROLL_FIELD_KT = r"d:\AntiCompose\androidx\compose\material3\material3\src\commonMain\kotlin\androidx\compose\material3\ScrollField.kt"
SCROLLBAR_KT = r"d:\AntiCompose\androidx\compose\material3\material3\src\commonMain\kotlin\androidx\compose\material3\InteractiveScrollbar.kt"
OUT_PATH = r"d:\AntiCompose\kora\src\tokens\generated_tokens.manda"

# Map each Kotlin token filename (without .kt) -> (mandaObjectName, memberPrefix)
# Prefix "" means keep property names as-is (for single-file groups).
def classify_file(stem: str) -> Tuple[str, str]:
    exact = {
        "PaletteTokens": ("PaletteVals", ""),
        "ColorLightTokens": ("ColorLightVals", ""),
        "ColorDarkTokens": ("ColorDarkVals", ""),
        "ColorSchemeKeyTokens": ("ColorRoleVals", ""),
        "ShapeTokens": ("ShapeTokenVals", ""),
        "ShapeKeyTokens": ("ShapeKeyVals", ""),
        "ElevationTokens": ("ElevationTokenVals", ""),
        "StateLayerTokens": ("StateLayerVals", ""),
        "MotionTokens": ("MotionTokenVals", ""),
        "MotionSchemeKeyTokens": ("MotionKeyVals", ""),
        "ExpressiveMotionTokens": ("ExpressiveMotionVals", ""),
        "StandardMotionTokens": ("StandardMotionVals", ""),
        "TypefaceTokens": ("TypefaceTokenVals", ""),
        "TypeScaleTokens": ("TypeScaleTokenVals", ""),
        "TypographyKeyTokens": ("TypographyKeyVals", ""),
        "TypographyTokens": ("__SKIP__", ""),
        # Single-component groups
        "SwitchTokens": ("SwitchTokenVals", ""),
        "CheckboxTokens": ("CheckboxTokenVals", ""),
        "RadioButtonTokens": ("RadioTokenVals", ""),
        "SliderTokens": ("SliderTokenVals", ""),
        "LoadingIndicatorTokens": ("LoadingTokenVals", ""),
        "DialogTokens": ("DialogTokenVals", ""),
        "SnackbarTokens": ("SnackbarTokenVals", ""),
        "BadgeTokens": ("BadgeTokenVals", ""),
        "DividerTokens": ("DividerTokenVals", ""),
        "ScrimTokens": ("ScrimTokenVals", ""),
        "MeasurementTokens": ("MeasurementTokenVals", ""),
        "OutlinedSegmentedButtonTokens": ("SegmentedButtonTokenVals", ""),
        "NavigationDrawerTokens": ("NavDrawerTokenVals", ""),
        # Sheet
        "SheetBottomTokens": ("SheetTokenVals", "Bottom"),
        "DragHandleTokens": ("SheetTokenVals", "DragHandle"),
        # Progress
        "ProgressIndicatorTokens": ("ProgressTokenVals", ""),
        "CircularProgressIndicatorTokens": ("ProgressTokenVals", "Circular"),
        "LinearProgressIndicatorTokens": ("ProgressTokenVals", "Linear"),
        # Button
        "BaselineButtonTokens": ("ButtonTokenVals", "Baseline"),
        "ButtonXSmallTokens": ("ButtonTokenVals", "XSmall"),
        "ButtonSmallTokens": ("ButtonTokenVals", "Small"),
        "ButtonMediumTokens": ("ButtonTokenVals", "Medium"),
        "ButtonLargeTokens": ("ButtonTokenVals", "Large"),
        "ButtonXLargeTokens": ("ButtonTokenVals", "XLarge"),
        "ElevatedButtonTokens": ("ButtonTokenVals", "Elevated"),
        "FilledButtonTokens": ("ButtonTokenVals", "Filled"),
        "FilledTonalButtonTokens": ("ButtonTokenVals", "FilledTonal"),
        "OutlinedButtonTokens": ("ButtonTokenVals", "Outlined"),
        "TextButtonTokens": ("ButtonTokenVals", "Text"),
        "ConnectedButtonGroupSmallTokens": ("ButtonTokenVals", "ConnectedGroupSmall"),
        "StandardButtonGroupSmallTokens": ("ButtonTokenVals", "StandardGroupSmall"),
        # IconButton
        "IconButtonTokens": ("IconButtonTokenVals", ""),
        "IconButtonXSmallTokens": ("IconButtonTokenVals", "XSmall"),
        "IconButtonSmallTokens": ("IconButtonTokenVals", "Small"),
        "IconButtonMediumTokens": ("IconButtonTokenVals", "Medium"),
        "IconButtonLargeTokens": ("IconButtonTokenVals", "Large"),
        "IconButtonXLargeTokens": ("IconButtonTokenVals", "XLarge"),
        "FilledIconButtonTokens": ("IconButtonTokenVals", "Filled"),
        "FilledTonalIconButtonTokens": ("IconButtonTokenVals", "FilledTonal"),
        "OutlinedIconButtonTokens": ("IconButtonTokenVals", "Outlined"),
        "StandardIconButtonTokens": ("IconButtonTokenVals", "Standard"),
        # SplitButton
        "SplitButtonXSmallTokens": ("SplitButtonTokenVals", "XSmall"),
        "SplitButtonSmallTokens": ("SplitButtonTokenVals", "Small"),
        "SplitButtonMediumTokens": ("SplitButtonTokenVals", "Medium"),
        "SplitButtonLargeTokens": ("SplitButtonTokenVals", "Large"),
        "SplitButtonXLargeTokens": ("SplitButtonTokenVals", "XLarge"),
        # Fab
        "FabBaselineTokens": ("FabTokenVals", "Baseline"),
        "FabSmallTokens": ("FabTokenVals", "Small"),
        "FabMediumTokens": ("FabTokenVals", "Medium"),
        "FabLargeTokens": ("FabTokenVals", "Large"),
        "FabPrimaryTokens": ("FabTokenVals", "Primary"),
        "FabPrimaryContainerTokens": ("FabTokenVals", "PrimaryContainer"),
        "FabSecondaryTokens": ("FabTokenVals", "Secondary"),
        "FabSecondaryContainerTokens": ("FabTokenVals", "SecondaryContainer"),
        "FabTertiaryTokens": ("FabTokenVals", "Tertiary"),
        "FabMenuBaselineTokens": ("FabTokenVals", "MenuBaseline"),
        "FabMenuPrimaryContainerTokens": ("FabTokenVals", "MenuPrimaryContainer"),
        "FabMenuSecondaryContainerTokens": ("FabTokenVals", "MenuSecondaryContainer"),
        "FabMenuTertiaryContainerTokens": ("FabTokenVals", "MenuTertiaryContainer"),
        "ExtendedFabSmallTokens": ("FabTokenVals", "ExtendedSmall"),
        "ExtendedFabMediumTokens": ("FabTokenVals", "ExtendedMedium"),
        "ExtendedFabLargeTokens": ("FabTokenVals", "ExtendedLarge"),
        "ExtendedFabPrimaryTokens": ("FabTokenVals", "ExtendedPrimary"),
        "ExtendedFabPrimaryContainerTokens": ("FabTokenVals", "ExtendedPrimaryContainer"),
        "ExtendedFabSecondaryContainerTokens": ("FabTokenVals", "ExtendedSecondaryContainer"),
        # Toolbar
        "DockedToolbarTokens": ("ToolbarTokenVals", "Docked"),
        "FloatingToolbarTokens": ("ToolbarTokenVals", "Floating"),
        "FloatingToolbarFabTokens": ("ToolbarTokenVals", "FloatingFab"),
        "StandardToolbarTokens": ("ToolbarTokenVals", "Standard"),
        "VibrantToolbarTokens": ("ToolbarTokenVals", "Vibrant"),
        # Chip
        "ChipsTokens": ("ChipTokenVals", ""),
        "AssistChipTokens": ("ChipTokenVals", "Assist"),
        "FilterChipTokens": ("ChipTokenVals", "Filter"),
        "InputChipTokens": ("ChipTokenVals", "Input"),
        "SuggestionChipTokens": ("ChipTokenVals", "Suggestion"),
        # NavBar
        "NavigationBarTokens": ("NavBarTokenVals", ""),
        "NavigationBarHorizontalItemTokens": ("NavBarTokenVals", "HorizontalItem"),
        "NavigationBarVerticalItemTokens": ("NavBarTokenVals", "VerticalItem"),
        # NavRail
        "NavigationRailBaselineItemTokens": ("NavRailTokenVals", "BaselineItem"),
        "NavigationRailCollapsedTokens": ("NavRailTokenVals", "Collapsed"),
        "NavigationRailColorTokens": ("NavRailTokenVals", "Color"),
        "NavigationRailExpandedTokens": ("NavRailTokenVals", "Expanded"),
        "NavigationRailHorizontalItemTokens": ("NavRailTokenVals", "HorizontalItem"),
        "NavigationRailVerticalItemTokens": ("NavRailTokenVals", "VerticalItem"),
        # List
        "ListTokens": ("ListTokenVals", ""),
        "ExpandedListTokens": ("ListTokenVals", "Expanded"),
        "ReorderListTokens": ("ListTokenVals", "Reorder"),
        "RevealListTokens": ("ListTokenVals", "Reveal"),
        # Card
        "ElevatedCardTokens": ("CardTokenVals", "Elevated"),
        "FilledCardTokens": ("CardTokenVals", "Filled"),
        "OutlinedCardTokens": ("CardTokenVals", "Outlined"),
        # Menu
        "MenuTokens": ("MenuTokenVals", ""),
        "SegmentedMenuTokens": ("MenuTokenVals", "Segmented"),
        "StandardMenuTokens": ("MenuTokenVals", "Standard"),
        "VibrantMenuTokens": ("MenuTokenVals", "Vibrant"),
        # Search
        "SearchBarTokens": ("SearchTokenVals", "Bar"),
        "SearchViewTokens": ("SearchTokenVals", "View"),
        # TextField
        "FilledTextFieldTokens": ("TextFieldTokenVals", "Filled"),
        "OutlinedTextFieldTokens": ("TextFieldTokenVals", "Outlined"),
        "FilledAutocompleteTokens": ("TextFieldTokenVals", "FilledAutocomplete"),
        "OutlinedAutocompleteTokens": ("TextFieldTokenVals", "OutlinedAutocomplete"),
        # AppBar
        "AppBarTokens": ("AppBarTokenVals", ""),
        "AppBarSmallTokens": ("AppBarTokenVals", "Small"),
        "AppBarMediumTokens": ("AppBarTokenVals", "Medium"),
        "AppBarMediumFlexibleTokens": ("AppBarTokenVals", "MediumFlexible"),
        "AppBarLargeTokens": ("AppBarTokenVals", "Large"),
        "AppBarLargeFlexibleTokens": ("AppBarTokenVals", "LargeFlexible"),
        "BottomAppBarTokens": ("AppBarTokenVals", "Bottom"),
        # Tooltip
        "PlainTooltipTokens": ("TooltipTokenVals", "Plain"),
        "RichTooltipTokens": ("TooltipTokenVals", "Rich"),
        # Tabs
        "PrimaryNavigationTabTokens": ("TabTokenVals", "Primary"),
        "SecondaryNavigationTabTokens": ("TabTokenVals", "Secondary"),
        # TimePicker
        "TimePickerTokens": ("TimePickerTokenVals", ""),
        "TimeInputTokens": ("TimePickerTokenVals", "Input"),
        # DatePicker
        "DatePickerModalTokens": ("DatePickerTokenVals", "Modal"),
        "DateInputModalTokens": ("DatePickerTokenVals", "InputModal"),
    }
    if stem in exact:
        return exact[stem]
    raise KeyError(f"Unmapped token file: {stem}")


def parse_kt_props(path: str) -> List[Tuple[str, str]]:
    """Return ordered list of (propName, rhsExpr) from a Kotlin token object file."""
    with open(path, encoding="utf-8") as f:
        lines = f.read().splitlines()
    props: List[Tuple[str, str]] = []
    i = 0
    while i < len(lines):
        s = lines[i].strip()
        if s.startswith(("val ", "inline val ", "const val ")):
            m = re.match(r"^(?:inline |const )?val\s+(\w+)(?:\s*:\s*[^=]+)?(?:\s*=\s*(.*))?$", s)
            if m:
                name = m.group(1)
                rhs = (m.group(2) or "").strip()
                if not rhs:
                    for j in range(i + 1, min(i + 4, len(lines))):
                        nxt = lines[j].strip()
                        if nxt.startswith("get() ="):
                            rhs = nxt[len("get() ="):].strip()
                            if not rhs and j + 1 < len(lines):
                                rhs = lines[j + 1].strip()
                            break
                        elif nxt and not nxt.startswith("//"):
                            break
                if rhs and not rhs.startswith("inline get()"):
                    # Strip trailing inline comment if any
                    rhs = re.sub(r"\s*//.*$", "", rhs).strip()
                    props.append((name, rhs))
        i += 1
    return props


def fmt_f32(val: float) -> str:
    s = repr(float(val))
    if "." not in s and "e" not in s and "E" not in s:
        s += ".0"
    if "e" in s or "E" in s:
        # Format small/large floats cleanly without awkward precision noise
        s = f"{float(val):.6f}".rstrip("0")
        if s.endswith("."):
            s += "0"
    return s + "f"


def fmt_argb_i32(u32_hex: str) -> str:
    # Ensure uppercase 0xAARRGGBB literal (8 hex digits)
    v = int(u32_hex, 16) & 0xFFFFFFFF
    return f"0x{v:08X}"


def sanitize_ident(name: str) -> str:
    # Never allow '$' or GL-26 reserved keywords
    name = name.replace("$", "_")
    reserved = {"in", "is", "as", "fn", "val", "var", "const", "type", "match", "when", "object", "class", "error", "return", "true", "false", "null", "void"}
    if name in reserved:
        return name + "Val"
    return name


def camel_to_upper_snake(name: str) -> str:
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    return s.upper()


def parse_args_floats(arg_str: str) -> List[float]:
    out = []
    for part in arg_str.split(","):
        p = part.strip()
        p = re.sub(r"\.(dp|sp)$", "", p)
        p = p.rstrip("fF")
        out.append(float(p))
    return out


def generate() -> None:
    files = sorted(glob.glob(os.path.join(TOKENS_DIR, "*.kt")))
    if len(files) != 132:
        raise RuntimeError(f"Expected 132 token files, found {len(files)}")

    raw_tables: Dict[str, List[Tuple[str, str]]] = {}
    for f in files:
        stem = os.path.splitext(os.path.basename(f))[0]
        raw_tables[stem] = parse_kt_props(f)

    # First pass: build lookup dictionaries for base primitives
    palette: Dict[str, str] = {}
    for k, rhs in raw_tables["PaletteTokens"]:
        m = re.match(r"^Color\((0x[0-9A-Fa-f]{8})\)$", rhs)
        if not m:
            raise ValueError(f"Unexpected PaletteTokens.{k} = {rhs}")
        palette[k] = fmt_argb_i32(m.group(1))

    color_light: Dict[str, str] = {}
    for k, rhs in raw_tables["ColorLightTokens"]:
        m = re.match(r"^PaletteTokens\.(\w+)$", rhs)
        if m:
            color_light[k] = palette[m.group(1)]
        elif rhs in color_light:
            color_light[k] = color_light[rhs]
        else:
            color_light[k] = f"__PENDING__:{rhs}"
    for k, v in list(color_light.items()):
        if v.startswith("__PENDING__:"):
            ref = v.split(":", 1)[1]
            color_light[k] = color_light[ref]

    color_dark: Dict[str, str] = {}
    for k, rhs in raw_tables["ColorDarkTokens"]:
        m = re.match(r"^PaletteTokens\.(\w+)$", rhs)
        if m:
            color_dark[k] = palette[m.group(1)]
        elif rhs in color_dark:
            color_dark[k] = color_dark[rhs]
        else:
            color_dark[k] = f"__PENDING__:{rhs}"
    for k, v in list(color_dark.items()):
        if v.startswith("__PENDING__:"):
            ref = v.split(":", 1)[1]
            color_dark[k] = color_dark[ref]

    color_roles: Dict[str, int] = {}
    for k, rhs in raw_tables["ColorSchemeKeyTokens"]:
        m = re.match(r"^ColorToken\((\d+)\)$", rhs)
        if m:
            color_roles[k] = int(m.group(1))

    shape_keys: Dict[str, int] = {}
    for k, rhs in raw_tables["ShapeKeyTokens"]:
        m = re.match(r"^ShapeToken\((\d+)\)$", rhs)
        if m:
            shape_keys[k] = int(m.group(1))

    # Shape dp map (for uniform and max-corner convenience)
    shape_dp: Dict[str, float] = {}
    shape_corners: Dict[str, Tuple[float, float, float, float]] = {}
    for k, rhs in raw_tables["ShapeTokens"]:
        if rhs == "CircleShape":
            shape_dp[k] = 9999.0
            shape_corners[k] = (9999.0, 9999.0, 9999.0, 9999.0)
        elif rhs == "RectangleShape":
            shape_dp[k] = 0.0
            shape_corners[k] = (0.0, 0.0, 0.0, 0.0)
        elif rhs.startswith("RoundedCornerShape(") and rhs.endswith(")"):
            vals = parse_args_floats(rhs[len("RoundedCornerShape("):-1])
            if len(vals) == 1:
                shape_dp[k] = vals[0]
                shape_corners[k] = (vals[0], vals[0], vals[0], vals[0])
            elif len(vals) == 4:
                shape_dp[k] = max(vals)
                shape_corners[k] = (vals[0], vals[1], vals[2], vals[3])
        elif rhs.startswith("CornerSize(") and rhs.endswith(")"):
            vals = parse_args_floats(rhs[len("CornerSize("):-1])
            shape_dp[k] = vals[0]
            shape_corners[k] = (vals[0], vals[0], vals[0], vals[0])

    elevations: Dict[str, float] = {}
    for k, rhs in raw_tables["ElevationTokens"]:
        elevations[k] = float(re.sub(r"\.dp$", "", rhs))

    state_layers: Dict[str, float] = {}
    for k, rhs in raw_tables["StateLayerTokens"]:
        state_layers[k] = float(rhs.rstrip("fF"))

    motion_keys: Dict[str, int] = {}
    for k, rhs in raw_tables["MotionSchemeKeyTokens"]:
        m = re.match(r"^MotionSchemeToken\((\d+)\)$", rhs)
        if m:
            motion_keys[k] = int(m.group(1))

    motion_durations: Dict[str, float] = {}
    motion_beziers: Dict[str, Tuple[float, float, float, float]] = {}
    for k, rhs in raw_tables["MotionTokens"]:
        if rhs.startswith("CubicBezierEasing(") and rhs.endswith(")"):
            vals = parse_args_floats(rhs[len("CubicBezierEasing("):-1])
            motion_beziers[k] = (vals[0], vals[1], vals[2], vals[3])
        else:
            motion_durations[k] = float(rhs.rstrip("fF"))

    typeface_map: Dict[str, Tuple[str, str]] = {}
    for k, rhs in raw_tables["TypefaceTokens"]:
        if rhs == "FontFamily.SansSerif":
            typeface_map[k] = ("String", '"sans-serif"')
        elif rhs == "FontWeight.Bold":
            typeface_map[k] = ("i32", "700")
        elif rhs == "FontWeight.Medium":
            typeface_map[k] = ("i32", "500")
        elif rhs == "FontWeight.Normal":
            typeface_map[k] = ("i32", "400")
        elif rhs.startswith("FontWeight(") and rhs.endswith(")"):
            w = int(rhs[len("FontWeight("):-1])
            typeface_map[k] = ("i32", str(w))
        elif rhs.startswith('"') and rhs.endswith('"'):
            typeface_map[k] = ("String", rhs)

    typo_keys: Dict[str, int] = {}
    for k, rhs in raw_tables["TypographyKeyTokens"]:
        m = re.match(r"^TypographyToken\((\d+)\)$", rhs)
        if m:
            typo_keys[k] = int(m.group(1))

    # Build lookup of all raw files for any rare cross-token reference resolution
    def resolve_token_rhs(name: str, rhs: str, depth: int = 0) -> List[Tuple[str, str, str, str]]:
        """Return list of (suffix, gl_type, gl_literal, comment)."""
        if depth > 6:
            raise RuntimeError(f"Recursion resolving {name} = {rhs}")

        # Direct primitives
        m = re.match(r"^Color\((0x[0-9A-Fa-f]{8})\)$", rhs)
        if m:
            return [("", "i32", fmt_argb_i32(m.group(1)), "")]
        m = re.match(r"^(-?[\d.]+)\.dp$", rhs)
        if m:
            return [("", "f32", fmt_f32(float(m.group(1))), "dp")]
        m = re.match(r"^(-?[\d.]+)\.sp$", rhs)
        if m:
            return [("", "f32", fmt_f32(float(m.group(1))), "sp")]
        m = re.match(r"^(-?[\d.]+)[fF]$", rhs)
        if m:
            return [("", "f32", fmt_f32(float(m.group(1))), "")]
        m = re.match(r"^(-?\d+\.\d+)$", rhs)
        if m:
            return [("", "f32", fmt_f32(float(m.group(1))), "")]
        m = re.match(r"^(-?\d+)$", rhs)
        if m:
            return [("", "i32", m.group(1), "")]
        if rhs.startswith('"') and rhs.endswith('"'):
            return [("", "String", rhs, "")]
        if rhs.startswith("RoundedCornerShape(") and rhs.endswith(")"):
            vals = parse_args_floats(rhs[len("RoundedCornerShape("):-1])
            if len(vals) == 1:
                return [("", "f32", fmt_f32(vals[0]), "dp")]
            return [
                ("", "f32", fmt_f32(max(vals)), "max corner dp"),
                ("TL", "f32", fmt_f32(vals[0]), "dp"),
                ("TR", "f32", fmt_f32(vals[1]), "dp"),
                ("BR", "f32", fmt_f32(vals[2]), "dp"),
                ("BL", "f32", fmt_f32(vals[3]), "dp"),
            ]
        if rhs.startswith("CornerSize(") and rhs.endswith(")"):
            vals = parse_args_floats(rhs[len("CornerSize("):-1])
            return [("", "f32", fmt_f32(vals[0]), "dp")]
        if rhs == "CircleShape":
            return [("", "f32", "9999.0f", "full pill")]
        if rhs == "RectangleShape":
            return [("", "f32", "0.0f", "rect")]
        if rhs.startswith("CubicBezierEasing(") and rhs.endswith(")"):
            vals = parse_args_floats(rhs[len("CubicBezierEasing("):-1])
            return [
                ("X1", "f32", fmt_f32(vals[0]), ""),
                ("Y1", "f32", fmt_f32(vals[1]), ""),
                ("X2", "f32", fmt_f32(vals[2]), ""),
                ("Y2", "f32", fmt_f32(vals[3]), ""),
            ]

        # Key tokens and references
        m = re.match(r"^(\w+)\.(\w+)$", rhs)
        if m:
            cls, prop = m.group(1), m.group(2)
            if cls == "PaletteTokens" and prop in palette:
                return [("", "i32", palette[prop], rhs)]
            if cls == "ColorLightTokens" and prop in color_light:
                return [("", "i32", color_light[prop], rhs)]
            if cls == "ColorDarkTokens" and prop in color_dark:
                return [("", "i32", color_dark[prop], rhs)]
            if cls == "ColorSchemeKeyTokens" and prop in color_roles:
                return [("", "i32", str(color_roles[prop]), rhs)]
            if cls == "ShapeKeyTokens" and prop in shape_keys:
                out = [("Key", "i32", str(shape_keys[prop]), rhs)]
                if prop in shape_dp:
                    out.insert(0, ("", "f32", fmt_f32(shape_dp[prop]), f"{rhs} dp"))
                return out
            if cls == "ShapeTokens" and prop in shape_dp:
                return [("", "f32", fmt_f32(shape_dp[prop]), rhs)]
            if cls == "ElevationTokens" and prop in elevations:
                return [("", "f32", fmt_f32(elevations[prop]), f"{rhs} dp")]
            if cls == "StateLayerTokens" and prop in state_layers:
                return [("", "f32", fmt_f32(state_layers[prop]), rhs)]
            if cls == "MotionTokens":
                if prop in motion_durations:
                    return [("", "f32", fmt_f32(motion_durations[prop]), f"{rhs} ms")]
                if prop in motion_beziers:
                    x1, y1, x2, y2 = motion_beziers[prop]
                    return [
                        ("X1", "f32", fmt_f32(x1), rhs),
                        ("Y1", "f32", fmt_f32(y1), rhs),
                        ("X2", "f32", fmt_f32(x2), rhs),
                        ("Y2", "f32", fmt_f32(y2), rhs),
                    ]
            if cls == "MotionSchemeKeyTokens" and prop in motion_keys:
                return [("", "i32", str(motion_keys[prop]), rhs)]
            if cls == "TypographyKeyTokens" and prop in typo_keys:
                return [("", "i32", str(typo_keys[prop]), rhs)]
            if cls == "TypefaceTokens" and prop in typeface_map:
                ty, lit = typeface_map[prop]
                return [("", ty, lit, rhs)]
            # Fallback: resolve from another token file (e.g. ButtonSmallTokens -> BaselineButtonTokens)
            if cls in raw_tables:
                for rk, rrhs in raw_tables[cls]:
                    if rk == prop:
                        return resolve_token_rhs(name, rrhs, depth + 1)

        raise ValueError(f"Unresolved token expression: {name} = {rhs}")

    # Preferred object order matching CONTRACT.md + remaining single-file groups
    object_order = [
        "PaletteVals",
        "ColorLightVals",
        "ColorDarkVals",
        "ColorRoleVals",
        "ShapeTokenVals",
        "ShapeKeyVals",
        "ElevationTokenVals",
        "StateLayerVals",
        "MotionTokenVals",
        "MotionKeyVals",
        "ExpressiveMotionVals",
        "StandardMotionVals",
        "TypefaceTokenVals",
        "TypeScaleTokenVals",
        "TypographyKeyVals",
        "ButtonTokenVals",
        "IconButtonTokenVals",
        "SplitButtonTokenVals",
        "FabTokenVals",
        "ToolbarTokenVals",
        "ChipTokenVals",
        "SwitchTokenVals",
        "CheckboxTokenVals",
        "RadioTokenVals",
        "SliderTokenVals",
        "ProgressTokenVals",
        "LoadingTokenVals",
        "NavBarTokenVals",
        "NavRailTokenVals",
        "NavDrawerTokenVals",
        "ListTokenVals",
        "CardTokenVals",
        "DialogTokenVals",
        "SheetTokenVals",
        "MenuTokenVals",
        "SearchTokenVals",
        "TextFieldTokenVals",
        "AppBarTokenVals",
        "SnackbarTokenVals",
        "TooltipTokenVals",
        "TabTokenVals",
        "TimePickerTokenVals",
        "DatePickerTokenVals",
        "SegmentedButtonTokenVals",
        "BadgeTokenVals",
        "DividerTokenVals",
        "ScrimTokenVals",
        "MeasurementTokenVals",
        "ScrollbarTokenVals",
        "ScrollFieldTokenVals",
    ]

    grouped: Dict[str, List[Tuple[str, str, str, str]]] = {o: [] for o in object_order}
    seen_names: Dict[str, set] = {o: set() for o in object_order}

    def add_const(obj_name: str, const_name: str, ty: str, lit: str, comment: str = "") -> None:
        cname = sanitize_ident(const_name)
        if cname in seen_names[obj_name]:
            # Check if identical; otherwise fail loudly
            for ex_n, ex_t, ex_l, _ in grouped[obj_name]:
                if ex_n == cname:
                    if ex_t == ty and ex_l == lit:
                        return
                    raise ValueError(f"Name collision in {obj_name}.{cname}: ({ex_t},{ex_l}) vs ({ty},{lit})")
        seen_names[obj_name].add(cname)
        grouped[obj_name].append((cname, ty, lit, comment))

    # Populate base core objects directly so names stay ultra-clean
    for k, lit in palette.items():
        add_const("PaletteVals", k, "i32", lit)
    for k, lit in color_light.items():
        add_const("ColorLightVals", k, "i32", lit)
    for k, lit in color_dark.items():
        add_const("ColorDarkVals", k, "i32", lit)
    for k, cid in color_roles.items():
        add_const("ColorRoleVals", camel_to_upper_snake(k), "i32", str(cid))
    for k, rhs in raw_tables["ShapeTokens"]:
        for suf, ty, lit, cmt in resolve_token_rhs(k, rhs):
            add_const("ShapeTokenVals", k + suf, ty, lit, cmt)
    for k, sid in shape_keys.items():
        add_const("ShapeKeyVals", camel_to_upper_snake(k), "i32", str(sid))
    for k, dp in elevations.items():
        add_const("ElevationTokenVals", k, "f32", fmt_f32(dp), "dp")
    for k, op in state_layers.items():
        add_const("StateLayerVals", k, "f32", fmt_f32(op))
    for k, rhs in raw_tables["MotionTokens"]:
        for suf, ty, lit, cmt in resolve_token_rhs(k, rhs):
            add_const("MotionTokenVals", k + suf, ty, lit, cmt)
    for k, mid in motion_keys.items():
        add_const("MotionKeyVals", camel_to_upper_snake(k), "i32", str(mid))
    for k, rhs in raw_tables["ExpressiveMotionTokens"]:
        for suf, ty, lit, cmt in resolve_token_rhs(k, rhs):
            add_const("ExpressiveMotionVals", k + suf, ty, lit, cmt)
    for k, rhs in raw_tables["StandardMotionTokens"]:
        for suf, ty, lit, cmt in resolve_token_rhs(k, rhs):
            add_const("StandardMotionVals", k + suf, ty, lit, cmt)
    for k, (ty, lit) in typeface_map.items():
        add_const("TypefaceTokenVals", k, ty, lit)
    for k, rhs in raw_tables["TypeScaleTokens"]:
        for suf, ty, lit, cmt in resolve_token_rhs(k, rhs):
            add_const("TypeScaleTokenVals", k + suf, ty, lit, cmt)
    for k, tid in typo_keys.items():
        add_const("TypographyKeyVals", camel_to_upper_snake(k), "i32", str(tid))

    base_stems = {
        "PaletteTokens", "ColorLightTokens", "ColorDarkTokens", "ColorSchemeKeyTokens",
        "ShapeTokens", "ShapeKeyTokens", "ElevationTokens", "StateLayerTokens",
        "MotionTokens", "MotionSchemeKeyTokens", "ExpressiveMotionTokens",
        "StandardMotionTokens", "TypefaceTokens", "TypeScaleTokens", "TypographyKeyTokens",
        "TypographyTokens",
    }

    parsed_files = len(base_stems)
    for f in files:
        stem = os.path.splitext(os.path.basename(f))[0]
        if stem in base_stems:
            continue
        obj_name, prefix = classify_file(stem)
        if obj_name == "__SKIP__":
            continue
        parsed_files += 1
        for k, rhs in raw_tables[stem]:
            # Avoid duplicating prefix if property name already starts with prefix
            full_k = k if (not prefix or k.startswith(prefix)) else prefix + k
            for suf, ty, lit, cmt in resolve_token_rhs(full_k, rhs):
                add_const(obj_name, full_k + suf, ty, lit, cmt)

    # Parse InteractiveScrollbar.kt defaults
    with open(SCROLLBAR_KT, encoding="utf-8") as f:
        sb_text = f.read()
    sb_block = re.search(r"public object InteractiveScrollbarDefaults\s*\{(.*?)\n\}", sb_text, re.S)
    if not sb_block:
        raise RuntimeError("Could not find InteractiveScrollbarDefaults")
    for m in re.finditer(r"public val (\w+)\s*:\s*(\w+)\s*=\s*([^\r\n]+)", sb_block.group(1)):
        name, ktype, rhs = m.group(1), m.group(2), m.group(3).strip()
        if ktype == "Dp":
            add_const("ScrollbarTokenVals", name, "f32", fmt_f32(float(rhs.replace(".dp", ""))), "dp")
        elif ktype == "Float":
            add_const("ScrollbarTokenVals", name, "f32", fmt_f32(float(rhs.rstrip("fF"))))
        elif ktype == "Int":
            add_const("ScrollbarTokenVals", name, "i32", str(int(rhs)))
    add_const("ScrollbarTokenVals", "ThumbColorRole", "i32", str(color_roles["Outline"]), "ColorSchemeKeyTokens.Outline")

    # Parse ScrollField.kt defaults
    with open(SCROLL_FIELD_KT, encoding="utf-8") as f:
        sf_text = f.read()
    sf_block = re.search(r"public object ScrollFieldDefaults\s*\{(.*?)\n\}", sf_text, re.S)
    if not sf_block:
        raise RuntimeError("Could not find ScrollFieldDefaults")
    for m in re.finditer(r"(?:public|internal) val (\w+)\s*:\s*(\w+)\s*=\s*([^\r\n]+)", sf_block.group(1)):
        name, ktype, rhs = m.group(1), m.group(2), m.group(3).strip()
        if ktype == "Dp":
            add_const("ScrollFieldTokenVals", name, "f32", fmt_f32(float(rhs.replace(".dp", ""))), "dp")
        elif ktype == "Float":
            add_const("ScrollFieldTokenVals", name, "f32", fmt_f32(float(rhs.rstrip("fF"))))
        elif ktype == "Int":
            add_const("ScrollFieldTokenVals", name, "i32", str(int(rhs)))
    m_inf = re.search(r"private const val InfinitePageCount\s*=\s*([\d_]+)", sf_text)
    if m_inf:
        add_const("ScrollFieldTokenVals", "InfinitePageCount", "i32", m_inf.group(1).replace("_", ""))
    add_const("ScrollFieldTokenVals", "ContainerColorRole", "i32", str(color_roles["SurfaceContainerLowest"]), "ColorSchemeKeyTokens.SurfaceContainerLowest")
    add_const("ScrollFieldTokenVals", "ContentColorRole", "i32", str(color_roles["Outline"]), "ColorSchemeKeyTokens.Outline")
    add_const("ScrollFieldTokenVals", "SelectedContentColorRole", "i32", str(color_roles["OnSurface"]), "ColorSchemeKeyTokens.OnSurface")
    add_const("ScrollFieldTokenVals", "Shape", "f32", fmt_f32(shape_dp["CornerLarge"]), "ShapeKeyTokens.CornerLarge dp")
    add_const("ScrollFieldTokenVals", "ShapeKey", "i32", str(shape_keys["CornerLarge"]), "ShapeKeyTokens.CornerLarge")
    add_const("ScrollFieldTokenVals", "OvershootDamping", "f32", "0.4f", "spring(dampingRatio=0.4f)")
    add_const("ScrollFieldTokenVals", "OvershootStiffness", "f32", "400.0f", "Spring.StiffnessMediumLow")

    # Emit canonical GL-26 source
    lines: List[str] = [
        "# GENERATED FILE - DO NOT EDIT BY HAND",
        "# Generated by tools/gen_tokens.py from all 132 androidx.compose.material3.tokens/*.kt files",
        "# plus InteractiveScrollbar.kt and ScrollField.kt defaults.",
        "package kora.tokens",
        "",
    ]

    total_consts = 0
    for obj_name in object_order:
        entries = grouped[obj_name]
        if not entries:
            continue
        lines.append(f"object {obj_name}:")
        for cname, ty, lit, cmt in entries:
            suffix = f"  # {cmt}" if cmt else ""
            lines.append(f"    const {cname}: {ty} = {lit}{suffix}")
            total_consts += 1
        lines.append("")

    os.makedirs(os.path.dirname(OUT_PATH), exist_ok=True)
    with open(OUT_PATH, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))

    print(f"Parsed {parsed_files}/{len(files)} Kotlin token files + ScrollField.kt + InteractiveScrollbar.kt")
    print(f"Wrote {OUT_PATH}: {len(object_order)} objects, {total_consts} const entries, {os.path.getsize(OUT_PATH)} bytes")


if __name__ == "__main__":
    generate()
