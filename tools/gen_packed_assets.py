#!/usr/bin/env python3
"""Pack shapes, icons, and Google Sans Flex / Cyrillic variable fonts into zlib-9 + Base64 GL-26 source."""
from __future__ import annotations

import base64
import pathlib
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SHAPES = (ROOT / "assets" / "bin" / "shapes.bin").read_bytes()
ICONS = (ROOT / "assets" / "bin" / "icons.bin").read_bytes()
GSF = (ROOT / "assets" / "fonts" / "GoogleSansFlex-Sub.ttf").read_bytes()
GSCYR = (ROOT / "assets" / "fonts" / "GoogleSans-CyrSub.ttf").read_bytes()


def chunk_code(prefix: str, s: str, size: int = 16000) -> str:
    chunks = [s[i : i + size] for i in range(0, len(s), size)]
    lines = [f'    static const {prefix}_{i}: String = "{ch}"' for i, ch in enumerate(chunks)]
    lines.append(f"    static fn {prefix.lower()}() -> String:")
    lines.append(f"        val sb = StringBuilder({len(s)})")
    for i in range(len(chunks)):
        lines.append(f"        sb.append({prefix}_{i})")
    lines.append("        return sb.toString()")
    return "\n".join(lines)


def main() -> None:
    sz = base64.b64encode(zlib.compress(SHAPES, 9)).decode("ascii")
    iz = base64.b64encode(zlib.compress(ICONS, 9)).decode("ascii")
    fz = base64.b64encode(zlib.compress(GSF, 9)).decode("ascii")
    cz = base64.b64encode(zlib.compress(GSCYR, 9)).decode("ascii")
    out = (
        "package kora.gfx\n\n"
        "import android.util.Base64\n"
        "import java.util.zip.Inflater\n\n"
        "# Zlib-9 + Base64 packed binary assets (35 MaterialShapes, 212 Material Symbols Rounded,\n"
        "# Google Sans Flex variable font subset, and Google Sans Cyrillic variable font subset).\n"
        "# Fast O(1) compile time and zero resource/XML/AssetManager dependencies.\n"
        "object PackedAssets:\n"
        f"    static const SHAPES_RAW_LEN: i32 = {len(SHAPES)}\n"
        f"    static const ICONS_RAW_LEN: i32 = {len(ICONS)}\n"
        f"    static const GSF_RAW_LEN: i32 = {len(GSF)}\n"
        f"    static const GSCYR_RAW_LEN: i32 = {len(GSCYR)}\n\n"
        f"{chunk_code('SHAPES_Z', sz)}\n\n"
        f"{chunk_code('ICONS_Z', iz)}\n\n"
        f"{chunk_code('GSF_Z', fz)}\n\n"
        f"{chunk_code('GSCYR_Z', cz)}\n\n"
        "    static fn decodeZlibB64(b64: String, expectedLen: i32) -> [i8]:\n"
        "        val compressed = Base64.decode(b64, Base64.DEFAULT)\n"
        "        val out = [i8; expectedLen]\n"
        "        val inf = Inflater()\n"
        "        defer inf.end()\n"
        "        try:\n"
        "            inf.setInput(compressed)\n"
        "            var total = 0\n"
        "            while total < expectedLen && !inf.finished():\n"
        "                val n = inf.inflate(out, total, expectedLen - total)\n"
        "                if n <= 0:\n"
        "                    break\n"
        "                total += n\n"
        "            return out\n"
        "        catch e:\n"
        "            return [i8; 0]\n"
    )
    dst = ROOT / "src" / "gfx" / "packed_assets.manda"
    dst.write_text(out, encoding="utf-8")
    print(
        f"Wrote {dst} ({len(out):,} bytes): "
        f"shapes_z={len(sz):,}B, icons_z={len(iz):,}B, gsf_z={len(fz):,}B, gscyr_z={len(cz):,}B"
    )


if __name__ == "__main__":
    main()
