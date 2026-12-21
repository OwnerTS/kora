#!/usr/bin/env python3
"""Production verification harness for Kora MD3e Framework & Catalog APK."""
from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
ANDROID_HOME = Path(os.environ.get("ANDROID_HOME", r"C:\Users\sterepando\scoop\apps\android-clt\current"))
BUILD_TOOLS = ANDROID_HOME / "build-tools" / "36.0.0"
DEXDUMP = BUILD_TOOLS / "dexdump.exe"
APKSIGNER = BUILD_TOOLS / "apksigner.bat"
EXTERA_APK = Path(r"E:\MandaLang\exteraGram-full-beta-universal-20261219.apk")


def run(cmd: list[str], cwd: Path | None = None, check: bool = True) -> subprocess.CompletedProcess[str]:
    print(f"\n>>> {' '.join(cmd)} (cwd={cwd or ROOT})")
    res = subprocess.run(cmd, cwd=str(cwd or ROOT), text=True, capture_output=True)
    if res.stdout:
        print(res.stdout.rstrip())
    if res.stderr:
        print(res.stderr.rstrip(), file=sys.stderr)
    if check and res.returncode != 0:
        raise SystemExit(f"FAILED (exit {res.returncode}): {' '.join(cmd)}")
    return res


def collect_manda(base: Path) -> list[str]:
    return sorted(str(p) for p in base.rglob("*.manda"))


def audit_dex(dex_path: Path, label: str, forbid_tokens: list[str]) -> None:
    size = dex_path.stat().st_size
    print(f"\n=== DEX Audit: {label} ({size:,} bytes = {size/1024:.1f} KiB) ===")
    if not DEXDUMP.exists():
        print("WARN: dexdump.exe not found, skipping class inspection")
        return
    res = run([str(DEXDUMP), "-f", str(dex_path)], check=True)
    classes = re.findall(r"Class descriptor\s+:\s+'([^']+)'", res.stdout)
    methods_match = re.search(r"method_ids_size\s+:\s+(\d+)", res.stdout)
    fields_match = re.search(r"field_ids_size\s+:\s+(\d+)", res.stdout)
    strings_match = re.search(r"string_ids_size\s+:\s+(\d+)", res.stdout)
    print(
        f"  classes={len(classes)}, "
        f"method_ids={methods_match.group(1) if methods_match else '?'}, "
        f"field_ids={fields_match.group(1) if fields_match else '?'}, "
        f"string_ids={strings_match.group(1) if strings_match else '?'}"
    )
    leaks = []
    for tok in forbid_tokens:
        hits = [c for c in classes if tok in c]
        if hits:
            leaks.append((tok, hits[:5]))
    if leaks:
        print(f"  LEAKS FOUND in {label}: {leaks}")
        raise SystemExit(1)
    print(f"  OK: zero forbidden descriptors ({', '.join(forbid_tokens)})")


def main() -> None:
    DIST.mkdir(parents=True, exist_ok=True)

    # 1. Verify Wasm plugin
    wasm = ROOT / "plugin" / "target" / "wasm32-wasip2" / "release" / "kora_plugin.wasm"
    if not wasm.exists():
        raise SystemExit(f"Missing plugin wasm: {wasm}")
    dist_wasm = DIST / "kora_plugin.wasm"
    shutil.copy2(wasm, dist_wasm)
    print(f"Plugin WASM size: {dist_wasm.stat().st_size:,} bytes ({dist_wasm.stat().st_size/1024:.1f} KiB)")
    run(["manda", "plugin", "inspect", str(dist_wasm)])

    # 2. Check .kora template expansion
    sample_kora = ROOT / "catalog" / "src" / "CatalogBanner.kora"
    if sample_kora.exists():
        run(["manda", "plugin", "expand", str(sample_kora), "--plugin", str(dist_wasm)], cwd=ROOT / "catalog")

    # 3. Format check & check framework sources
    fw_files = collect_manda(ROOT / "src")
    run(["manda", "fmt", "--check", *fw_files])
    run(["manda", "check", *fw_files])

    # 4. Run unit tests
    test_files = collect_manda(ROOT / "tests")
    if test_files:
        run(["manda", "test", *fw_files, *test_files])

    # 5. Build universal embeddable DEX (exclude optional extera adapter!)
    core_files = [f for f in fw_files if "extera_adapter.manda" not in f]
    embed_dex = DIST / "kora_embed.dex"
    run([
        "manda", "build", *core_files,
        "--release", "--shrink", "--minify", "--opt-size",
        "--mapping", str(DIST / "kora_embed.mapping.txt"),
        "-o", str(embed_dex),
    ])
    audit_dex(embed_dex, "kora_embed.dex", [
        "Landroidx/", "Lkotlin/", "Lkotlinx/", "Lcom/exteragram/",
        "Lorg/telegram/", "MandaExteraDirect", "Ldev/kora/catalog/R",
    ])

    # 6. Build standalone Catalog APK
    cat_dir = ROOT / "catalog"
    cat_apk = DIST / "kora_catalog.apk"
    run(["manda", "apk", "--release", "--shrink", "--minify", "--opt-size", "-o", str(cat_apk)], cwd=cat_dir)
    print(f"Catalog APK size: {cat_apk.stat().st_size:,} bytes ({cat_apk.stat().st_size/1024:.1f} KiB)")
    if APKSIGNER.exists():
        run([str(APKSIGNER), "verify", "--verbose", str(cat_apk)])
    with tempfile.TemporaryDirectory() as td:
        import zipfile
        with zipfile.ZipFile(cat_apk) as zf:
            names = zf.namelist()
            print("APK entries:", ", ".join(names))
            zf.extract("classes.dex", td)
        audit_dex(Path(td) / "classes.dex", "kora_catalog.apk!classes.dex", [
            "Landroidx/", "Lkotlin/", "Lkotlinx/", "MandaExteraDirect", "SlotTable",
        ])

    # 7. Smoke compile optional extera adapter (standalone check)
    extera_files = [f for f in fw_files]
    extera_dex = DIST / "kora_extera_smoke.dex"
    run([
        "manda", "build", *extera_files,
        "--release", "--shrink", "--opt-size",
        "-o", str(extera_dex),
    ])
    audit_dex(extera_dex, "kora_extera_smoke.dex", [
        "Landroidx/", "Lkotlin/", "Lkotlinx/", "SlotTable",
    ])

    print("\nALL KORA VERIFICATION GATES PASSED!")


if __name__ == "__main__":
    main()
