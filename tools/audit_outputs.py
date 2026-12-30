#!/usr/bin/env python3
"""Pure Python binary audit of Kora outputs (APK ZIP/DEX/AXML/ARSC, embed DEX, extera smoke DEX, Wasm plugin).

Uses only Python stdlib + `manda verify` + optional ART dexdump (zero aapt2, zero apksigner, zero R8/ProGuard).
"""
from __future__ import annotations

import os
import re
import shutil
import struct
import subprocess
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"

FORBID_COMMON = [
    "Landroidx/",
    "Lkotlin/",
    "Lkotlinx/",
    "MandaExteraDirect",
    "SlotTable",
    "Lcom/exteragram/",
    "Lorg/telegram/",
]


def _sdk_roots() -> list[Path]:
    roots: list[Path] = []
    for env in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        val = os.environ.get(env)
        if val:
            roots.append(Path(val))
    local_app = os.environ.get("LOCALAPPDATA")
    if local_app:
        roots.append(Path(local_app) / "Android" / "Sdk")
    home = Path.home()
    roots.extend([
        home / "scoop" / "apps" / "android-clt" / "current",
        home / "Library" / "Android" / "sdk",
        home / "Android" / "Sdk",
        Path("/usr/lib/android-sdk"),
        Path("/opt/android-sdk"),
    ])
    return roots


def _parse_ver(name: str) -> tuple[int, ...]:
    nums = [int(p) for p in re.findall(r"\d+", name)]
    return tuple(nums) if nums else (0,)


def find_dexdump() -> Path | None:
    exe_names = ("dexdump.exe", "dexdump") if os.name == "nt" else ("dexdump",)
    for name in exe_names:
        found = shutil.which(name)
        if found:
            return Path(found)
    candidates: list[tuple[tuple[int, ...], Path]] = []
    for root in _sdk_roots():
        bt = root / "build-tools"
        if not bt.is_dir():
            continue
        for ver_dir in bt.iterdir():
            if not ver_dir.is_dir():
                continue
            for name in exe_names:
                cand = ver_dir / name
                if cand.is_file():
                    candidates.append((_parse_ver(ver_dir.name), cand))
    if not candidates:
        return None
    candidates.sort(key=lambda item: item[0], reverse=True)
    return candidates[0][1]


DEXDUMP = find_dexdump()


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
    if DEXDUMP is not None and DEXDUMP.exists():
        res = subprocess.run([str(DEXDUMP), "-f", str(dex_path)], capture_output=True, text=True, check=True)
        classes = re.findall(r"Class descriptor\s+:\s+'([^']+)'", res.stdout)
    else:
        classes = [s for s in extract_dex_strings(data) if s.startswith("L") and s.endswith(";")]

    sz = dex_path.stat().st_size
    print(
        f"[{label}] {sz:,} B ({sz / 1024:.1f} KiB) | magic={hdr['magic']} | "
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
    res_type, hdr_sz, _total_sz = struct.unpack_from("<HHI", axml, 0)
    if res_type != 0x0003:
        return []
    sp_type, sp_hdr, _sp_sz, str_cnt, _style_cnt, flags, str_start, _style_start = struct.unpack_from(
        "<HHIIIIII", axml, hdr_sz
    )
    if sp_type != 0x0001:
        return []
    is_utf8 = bool(flags & 0x100)
    offsets = struct.unpack_from(f"<{str_cnt}I", axml, hdr_sz + sp_hdr)
    base = hdr_sz + str_start
    strings: list[str] = []
    for o in offsets:
        p = base + o
        if is_utf8:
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


def audit_apk(apk: Path) -> None:
    if not apk.is_file():
        print(f"WARN: APK not found at {apk}")
        return
    raw_apk = apk.read_bytes()
    print(f"APK: {apk.name} ({len(raw_apk):,} B / {len(raw_apk) / 1024:.1f} KiB)")

    idsig = Path(str(apk) + ".idsig")
    if shutil.which("manda"):
        verify_cmd = ["manda", "verify", str(apk)]
        if idsig.is_file():
            verify_cmd.extend(["--v4-sig", str(idsig)])
        res = subprocess.run(verify_cmd, capture_output=True, text=True)
        print("  manda verify:", (res.stdout or res.stderr).strip().replace("\n", " | "))
        if res.returncode != 0:
            raise SystemExit(f"manda verify failed for {apk} (exit {res.returncode})")
    else:
        print(f"  WARN: manda not found on PATH; APK Sig Block present={b'APK Sig Block 42' in raw_apk}")

    if idsig.is_file():
        print(f"  v4 .idsig sidecar: {idsig.name} ({idsig.stat().st_size:,} B)")
    else:
        print("  v4 .idsig sidecar: absent")

    with zipfile.ZipFile(apk) as zf:
        names = zf.namelist()
        for info in zf.infolist():
            print(f"  {info.filename:36s} raw={info.file_size:9,d}B  comp={info.compress_size:9,d}B  method={info.compress_type}")

        for prof in ("assets/dexopt/baseline.prof", "assets/dexopt/baseline.profm"):
            print(f"  {prof}: {'PRESENT' if prof in names else 'MISSING'}")

        if "AndroidManifest.xml" in names:
            axml = zf.read("AndroidManifest.xml")
            m_strings = audit_axml_strings(axml)
            interesting_m = [
                s for s in m_strings
                if any(k in s for k in ("dev.kora", "MainActivity", "Preview_", "Kora MD3e", "minSdk", "targetSdk", "debuggable", "enableOnBackInvokedCallback"))
            ]
            print("  Manifest key strings:", interesting_m)

        if "resources.arsc" in names:
            arsc = zf.read("resources.arsc")
            reports = sorted(set(re.findall(rb"kora_report_[a-z0-9_]+", arsc)))
            previews = sorted(set(re.findall(rb"kora_preview_[a-z0-9_]+", arsc)))
            print(f"  kora_report_* ({len(reports)}): {[r.decode() for r in reports[:10]]}")
            print(f"  kora_preview_* ({len(previews)}): {[p.decode() for p in previews[:10]]}")

        dex_names = sorted(n for n in names if re.fullmatch(r"classes\d*\.dex", n))
        with tempfile.TemporaryDirectory() as td:
            all_classes: list[str] = []
            for dname in dex_names:
                zf.extract(dname, td)
                all_classes.extend(audit_dex(Path(td) / dname, f"{apk.name}!{dname}", FORBID_COMMON))
            key = [
                c for c in all_classes
                if any(k in c for k in ("MainActivity", "Preview_", "ScrollField", "PackedAssets", "KoraCatalogBanner", "FloatingNavigationBar", "TimePicker", "ExtrasAdaptivePage"))
            ]
            print(f"  DEX shards={len(dex_names)}, key catalog classes: {key[:18]}")


def main() -> None:
    print("=== Kora Binary Audit (zero aapt2 / apksigner / R8 / ProGuard) ===")
    audit_apk(DIST / "kora_catalog.apk")

    print("\n=== Library & Smoke DEX Audit ===")
    embed = DIST / "kora_embed.dex"
    if embed.is_file():
        audit_dex(embed, "kora_embed.dex", FORBID_COMMON + ["Lkora/host/KoraExteraAdapter"])
    else:
        print(f"WARN: missing {embed}")

    smoke = DIST / "kora_extera_smoke.dex"
    if smoke.is_file():
        ex_classes = audit_dex(smoke, "kora_extera_smoke.dex", FORBID_COMMON)
        print("  Has KoraExteraAdapter:", any("KoraExteraAdapter" in c for c in ex_classes))
    else:
        print(f"WARN: missing {smoke}")

    print("\n=== Wasm Component Plugin ===")
    wasm = DIST / "kora_plugin.wasm"
    if wasm.is_file():
        wb = wasm.read_bytes()
        print(f"  {wasm.name}: {len(wb):,} B ({len(wb) / 1024:.1f} KiB) | magic={wb[:4]!r}")
    else:
        print(f"WARN: missing {wasm}")


if __name__ == "__main__":
    main()
