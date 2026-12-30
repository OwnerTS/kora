#!/usr/bin/env python3
"""Production verification harness for Kora MD3e Framework & Catalog APK."""
from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"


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


def audit_dex(dex_path: Path, label: str, forbid_tokens: list[str]) -> list[str]:
    size = dex_path.stat().st_size
    print(f"\n=== DEX Audit: {label} ({size:,} bytes = {size / 1024:.1f} KiB) ===")
    classes: list[str] = []
    if DEXDUMP is not None and DEXDUMP.exists():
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
    else:
        print("WARN: dexdump not found; using pure-Python class descriptor scan")
        data = dex_path.read_bytes()
        import struct
        count, off = struct.unpack_from("<II", data, 56)
        for i in range(count):
            s_off = struct.unpack_from("<I", data, off + i * 4)[0]
            p = s_off
            while data[p] & 0x80:
                p += 1
            p += 1
            end = data.index(b"\x00", p)
            s = data[p:end].decode("utf-8", errors="replace")
            if s.startswith("L") and s.endswith(";"):
                classes.append(s)
        print(f"  descriptor_strings={len(classes)}")
    leaks = []
    for tok in forbid_tokens:
        hits = [c for c in classes if tok in c]
        if hits:
            leaks.append((tok, hits[:5]))
    if leaks:
        print(f"  LEAKS FOUND in {label}: {leaks}")
        raise SystemExit(1)
    print(f"  OK: zero forbidden descriptors ({', '.join(forbid_tokens)})")
    return classes


def audit_apk_resources(apk_path: Path, zf: zipfile.ZipFile) -> None:
    names = zf.namelist()
    print("APK entries:", ", ".join(names))
    if "assets/dexopt/baseline.prof" in names:
        info = zf.getinfo("assets/dexopt/baseline.prof")
        print(f"  baseline.prof: {info.file_size:,} B")
    else:
        print("  WARN: assets/dexopt/baseline.prof missing")
    if "assets/dexopt/baseline.profm" in names:
        info = zf.getinfo("assets/dexopt/baseline.profm")
        print(f"  baseline.profm: {info.file_size:,} B")
    else:
        print("  WARN: assets/dexopt/baseline.profm missing")
    if "resources.arsc" in names:
        arsc = zf.read("resources.arsc")
        reports = sorted(set(re.findall(rb"kora_report_[a-z0-9_]+", arsc)))
        previews = sorted(set(re.findall(rb"kora_preview_[a-z0-9_]+", arsc)))
        print(f"  kora_report_* entries: {len(reports)} ({[r.decode() for r in reports[:10]]})")
        print(f"  kora_preview_* entries: {len(previews)} ({[p.decode() for p in previews[:10]]})")
    idsig = Path(str(apk_path) + ".idsig")
    if idsig.is_file():
        print(f"  v4 signature sidecar: {idsig.name} ({idsig.stat().st_size:,} B)")
    else:
        print(f"  INFO: v4 sidecar not present ({idsig.name})")


def main() -> None:
    DIST.mkdir(parents=True, exist_ok=True)

    # 1. Run plugin unit tests & verify Wasm plugin
    plugin_dir = ROOT / "plugin"
    if (plugin_dir / "Cargo.toml").is_file() and shutil.which("cargo"):
        run(["cargo", "test"], cwd=plugin_dir)
    wasm = plugin_dir / "target" / "wasm32-wasip2" / "release" / "kora_plugin.wasm"
    if not wasm.exists():
        raise SystemExit(f"Missing plugin wasm: {wasm}")
    dist_wasm = DIST / "kora_plugin.wasm"
    shutil.copy2(wasm, dist_wasm)
    print(f"Plugin WASM size: {dist_wasm.stat().st_size:,} bytes ({dist_wasm.stat().st_size / 1024:.1f} KiB)")
    run(["manda", "plugin", "inspect", str(dist_wasm)])

    # 2. Check .kora template expansion
    sample_kora = ROOT / "catalog" / "src" / "CatalogBanner.kora"
    if sample_kora.exists():
        run(["manda", "plugin", "expand", str(sample_kora), "--plugin", str(dist_wasm)], cwd=ROOT / "catalog")

    # 3. Format check & check framework sources
    fw_files = collect_manda(ROOT / "src")
    run(["manda", "fmt", "--check", *fw_files])
    run(["manda", "check", *fw_files])

    # 4. Run unit tests (strict: fail on skipped SDK tests)
    test_files = collect_manda(ROOT / "tests")
    if test_files:
        run(["manda", "test", "--fail-on-skip", *fw_files, *test_files])

    # 5. Build universal embeddable DEX (exclude optional extera adapter!)
    core_files = [f for f in fw_files if "extera_adapter.manda" not in f]
    embed_dex = DIST / "kora_embed.dex"
    run([
        "manda", "build", *core_files,
        "--profile", "release-small",
        "-o", str(embed_dex),
    ])
    audit_dex(embed_dex, "kora_embed.dex", [
        "Landroidx/", "Lkotlin/", "Lkotlinx/", "Lcom/exteragram/",
        "Lorg/telegram/", "MandaExteraDirect", "Ldev/kora/catalog/R",
        "Lkora/host/KoraExteraAdapter",
    ])

    # 6. Build standalone Catalog APK
    cat_dir = ROOT / "catalog"
    cat_apk = DIST / "kora_catalog.apk"
    run(["manda", "apk", "--release", "-o", str(cat_apk)], cwd=cat_dir)
    print(f"Catalog APK size: {cat_apk.stat().st_size:,} bytes ({cat_apk.stat().st_size / 1024:.1f} KiB)")
    idsig = Path(str(cat_apk) + ".idsig")
    verify_cmd = ["manda", "verify", str(cat_apk)]
    if idsig.is_file():
        verify_cmd.extend(["--v4-sig", str(idsig)])
    run(verify_cmd)

    with tempfile.TemporaryDirectory() as td:
        with zipfile.ZipFile(cat_apk) as zf:
            audit_apk_resources(cat_apk, zf)
            dex_names = sorted(n for n in zf.namelist() if re.fullmatch(r"classes\d*\.dex", n))
            if not dex_names:
                raise SystemExit("No classes*.dex found in catalog APK!")
            all_classes: list[str] = []
            for dname in dex_names:
                zf.extract(dname, td)
                all_classes.extend(audit_dex(
                    Path(td) / dname,
                    f"kora_catalog.apk!{dname}",
                    ["Landroidx/", "Lkotlin/", "Lkotlinx/", "MandaExteraDirect", "SlotTable"],
                ))
            preview_cls = [c for c in all_classes if "Preview_" in c]
            print(f"  Catalog Preview_* classes: {len(preview_cls)} ({preview_cls[:8]})")

    # 7. Smoke compile optional extera adapter (standalone check)
    extera_files = list(fw_files)
    extera_dex = DIST / "kora_extera_smoke.dex"
    run([
        "manda", "build", *extera_files,
        "--profile", "release-small",
        "-o", str(extera_dex),
    ])
    audit_dex(extera_dex, "kora_extera_smoke.dex", [
        "Landroidx/", "Lkotlin/", "Lkotlinx/", "SlotTable",
        "Lcom/exteragram/", "Lorg/telegram/",
    ])

    print("\nALL KORA VERIFICATION GATES PASSED!")


if __name__ == "__main__":
    main()
