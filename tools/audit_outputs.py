#!/usr/bin/env python3
"""Pure Python binary audit of Kora outputs (APK ZIP/DEX/AXML, embed DEX, extera smoke DEX, Wasm plugin).

Uses only Python stdlib + optional ART dexdump (zero aapt2, zero apksigner, zero R8/ProGuard).
"""
from __future__ import annotations

import re
import struct
import subprocess
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
DEXDUMP = Path(r"C:\Users\sterepando\scoop\apps\android-clt\current\build-tools\36.0.0\dexdump.exe")

FORBID_COMMON = [
    "Landroidx/",
    "Lkotlin/",
    "Lkotlinx/",
    "MandaExteraDirect",
    "SlotTable",
    "Lcom/exteragram/",
    "Lorg/telegram/",
]


def parse_dex_header(data: bytes) -> dict[str, int | str]:
    magic = data[:8].decode("ascii", errors="replace").replace("\n", "\\n")
    file_size = struct.unpack_from("<I", data, 32)[0]
    string_ids_size = struct.unpack_from("<I", data, 56)[0]
    type_ids_size = struct.unpack_from("<I", data, 64)[0]
    field_ids_size = struct.unpack_from("<I", data, 80)[0]
    method_ids_size = struct.unpack_from("<I", data, 88)[0]
    class_defs_size = struct.unpack_from("<I", data, 96)[0]
    return {
        "magic": magic,
        "file_size": file_size,
        "strings": string_ids_size,
        "types": type_ids_size,
        "fields": field_ids_size,
        "methods": method_ids_size,
        "classes": class_defs_size,
    }


def extract_dex_strings(data: bytes) -> list[str]:
    count, off = struct.unpack_from("<II", data, 56)
    out: list[str] = []
    for i in range(count):
        s_off = struct.unpack_from("<I", data, off + i * 4)[0]
        # skip ULEB128 length
        p = s_off
        while data[p] & 0x80:
            p += 1
        p += 1
        end = data.index(b"\x00", p)
        out.append(data[p:end].decode("utf-8", errors="replace"))
    return out


def audit_dex(dex_path: Path, label: str, forbid: list[str]) -> list[str]:
    data = dex_path.read_bytes()
    hdr = parse_dex_header(data)
    classes: list[str] = []
    if DEXDUMP.exists():
        res = subprocess.run([str(DEXDUMP), "-f", str(dex_path)], capture_output=True, text=True, check=True)
        classes = re.findall(r"Class descriptor\s+:\s+'([^']+)'", res.stdout)
    else:
        classes = [s for s in extract_dex_strings(data) if s.startswith("L") and s.endswith(";")]

    sz = dex_path.stat().st_size
    print(
        f"[{label}] {sz:,} B ({sz/1024:.1f} KiB) | magic={hdr['magic']} | "
        f"classes={hdr['classes']} | methods={hdr['methods']} | fields={hdr['fields']} | strings={hdr['strings']}"
    )
    for tok in forbid:
        hits = [c for c in classes if tok in c]
        if hits:
            print(f"  FAIL leak '{tok}': {hits[:5]}")
            raise SystemExit(1)
    print(f"  OK (0 leaks for {forbid})")
    return classes


def audit_axml_strings(axml: bytes) -> list[str]:
    if len(axml) < 16:
        return []
    res_type, hdr_sz, total_sz = struct.unpack_from("<HHI", axml, 0)
    if res_type != 0x0003:
        return []
    sp_type, sp_hdr, sp_sz, str_cnt, _style_cnt, flags, str_start, _style_start = struct.unpack_from("<HHIIIIII", axml, hdr_sz)
    if sp_type != 0x0001:
        return []
    is_utf8 = bool(flags & 0x100)
    offsets = struct.unpack_from(f"<{str_cnt}I", axml, hdr_sz + sp_hdr)
    base = hdr_sz + str_start
    strings: list[str] = []
    for o in offsets:
        p = base + o
        if is_utf8:
            # skip utf16 len & utf8 len
            for _ in range(2):
                if axml[p] & 0x80:
                    p += 2
                else:
                    p += 1
            end = axml.index(b"\x00", p)
            strings.append(axml[p:end].decode("utf-8", errors="replace"))
        else:
            u16_len = struct.unpack_from("<H", axml, p)[0]
            p += 2
            strings.append(axml[p : p + u16_len * 2].decode("utf-16le", errors="replace"))
    return strings


def main() -> None:
    apk = DIST / "kora_catalog.apk"
    print("=== Pure Python APK Audit (zero aapt2 / apksigner / R8 / ProGuard) ===")
    raw_apk = apk.read_bytes()
    has_sig_block = b"APK Sig Block 42" in raw_apk
    print(f"APK: {apk.name} ({len(raw_apk):,} B / {len(raw_apk)/1024:.1f} KiB) | APK Sig Block 42 (v2/v3): {has_sig_block}")
    with zipfile.ZipFile(apk) as zf:
        for info in zf.infolist():
            print(f"  {info.filename:36s} raw={info.file_size:9,d}B  comp={info.compress_size:9,d}B  method={info.compress_type}")
        axml = zf.read("AndroidManifest.xml")
        m_strings = audit_axml_strings(axml)
        interesting_m = [s for s in m_strings if any(k in s for k in ("dev.kora", "MainActivity", "Preview_", "Kora MD3e", "minSdk", "targetSdk"))]
        print("  Manifest key strings:", interesting_m)
        with tempfile.TemporaryDirectory() as td:
            zf.extract("classes.dex", td)
            cat_classes = audit_dex(Path(td) / "classes.dex", "kora_catalog.apk!classes.dex", FORBID_COMMON)
            key = [c for c in cat_classes if any(k in c for k in ("MainActivity", "Preview_", "ScrollField", "PackedAssets", "KoraCatalogBanner", "FloatingNavigationBar", "TimePicker", "ExtrasAdaptivePage"))]
            print("  Key catalog classes:", key[:18])

    print("\n=== Library & Smoke DEX Audit ===")
    audit_dex(DIST / "kora_embed.dex", "kora_embed.dex", FORBID_COMMON + ["Lkora/host/KoraExteraAdapter"])
    ex_classes = audit_dex(DIST / "kora_extera_smoke.dex", "kora_extera_smoke.dex", FORBID_COMMON)
    print("  Has KoraExteraAdapter:", any("KoraExteraAdapter" in c for c in ex_classes))

    print("\n=== Wasm Component Plugin ===")
    wasm = DIST / "kora_plugin.wasm"
    wb = wasm.read_bytes()
    print(f"  {wasm.name}: {len(wb):,} B ({len(wb)/1024:.1f} KiB) | magic={wb[:4]!r}")


if __name__ == "__main__":
    main()
