#!/usr/bin/env python3
"""Zephyr Z00 baseline collector and offline interactive HTML map builder.

Strictly read-only with respect to Aether runtime behavior: runs the unmodified
uninstrumented release binary (`target/release/aether`) with `--bench --regime
quickcore`, reuses `tools/profile/collect.py` helpers, records cold vs warm
samples, per-process graphics memory (`angle_display`, `aether-window`,
`graphics-allocator`), shader-cache growth (`graphics-programs`), and generates
a self-contained offline HTML report (`target/profile/zephyr-z00-map.html`).
"""
from __future__ import annotations

import argparse
import html
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path("/Users/italomatos/developer/miscelaneous/aether")
sys.path.insert(0, str(ROOT / "tools/profile"))
import collect  # noqa: E402

BASELINE_BIN = ROOT / "target/release/aether"
ANDROID_HOME = "/Users/italomatos/Library/Android/sdk"
PERSONAL_HOME = Path("/Users/italomatos")
MICROG_DIR = Path(
    "/Users/italomatos/.gemini/antigravity/brain/6927a21a-6dfd-4877-8110-f8a300af921e/scratch/microg"
)
COMPAT_DIR = ROOT / "target/compat"

# (key, label, pkg_or_none, home_kind, apk_path_or_none, runs, note)
BASELINE_TARGETS = [
    ("counter", "Counter", "dev.aether.probes.counter", "personal", None, 5, "Minimal visual control"),
    ("math", "Fossify Calculator", "org.fossify.math", "personal", None, 5, "Simple UI (pre-ANGLE comparison b100/b101)"),
    ("notes", "Fossify Notes", "org.fossify.notes", "personal", None, 5, "Text, menus, editing"),
    ("files", "Material Files", "me.zhanghai.android.files", "personal", None, 5, "Lists & navigation"),
    ("vlc", "VLC", "org.videolan.vlc", "personal", None, 5, "Video & composition"),
    ("uptodown", "Uptodown", "com.uptodown", "personal", None, 5, "Complex UI & heavy startup"),
    ("gallery", "Fossify Gallery", "org.fossify.gallery", "lab", COMPAT_DIR / "org.fossify.gallery.apk", 5, "Images & surfaces (lab install, run 1 cold)"),
    ("fdroid", "F-Droid", "org.fdroid.fdroid", "lab", COMPAT_DIR / "org.fdroid.fdroid.apk", 5, "Services & UI (lab install, run 1 cold)"),
    ("flutter", "Flutter (Mcsweepy)", None, "lab", COMPAT_DIR / "de.justquitstudios.fluttermcsweepy.apk", 5, "Flutter Impeller GLES fixture (lab install, run 1 cold)"),
    ("microg", "microG Services", "com.google.android.gms", "lab", MICROG_DIR / "com.google.android.gms-252432038.apk", 3, "Init & background (lab HOME, ADR 104 default off)"),
]

HISTORICAL = [
    {"build": "b100 (pre-ANGLE)", "app": "math", "t0_t8_ms": 2159.67, "peak_mib": 290.72, "idle_mib": 256.18, "note": "Canvas por software (4e972b66, Normal)"},
    {"build": "b101 (pre-ANGLE)", "app": "math", "t0_t8_ms": 2134.58, "peak_mib": 283.65, "idle_mib": 248.68, "note": "Canvas por software (accbc9bb, Normal)"},
    {"build": "0.22.15+154", "app": "counter", "t0_t8_ms": 1929.0, "peak_mib": 402.0, "idle_mib": 280.0, "note": "Pós-ANGLE/AET-194 (faixa 1722-2136 ms)"},
    {"build": "0.22.15+154", "app": "math", "t0_t8_ms": 2203.8, "peak_mib": None, "idle_mib": None, "note": "Warning, cache quente"},
    {"build": "0.22.15+154", "app": "notes", "t0_t8_ms": 3128.7, "peak_mib": 426.0, "idle_mib": None, "note": "Warning, angle_display=101.3 MiB"},
    {"build": "0.22.15+154", "app": "vlc", "t0_t8_ms": 7321.6, "peak_mib": 917.5, "idle_mib": 359.0, "note": "Warning"},
    {"build": "0.22.15+154", "app": "uptodown", "t0_t8_ms": 13493.2, "peak_mib": 1841.8, "idle_mib": 313.0, "note": "Warning, CLI pico=1469.9 MiB"},
    {"build": "0.22.18+157", "app": "counter", "t0_t8_ms": 2080.8, "peak_mib": 355.6, "idle_mib": 192.3, "note": "ADR 111 QGK dados"},
    {"build": "0.22.18+157", "app": "math", "t0_t8_ms": 2302.9, "peak_mib": 380.5, "idle_mib": 200.0, "note": "ADR 111 QGK dados"},
    {"build": "0.22.18+157", "app": "vlc", "t0_t8_ms": 5231.7, "peak_mib": 575.3, "idle_mib": 293.5, "note": "ADR 111 QGK dados"},
    {"build": "0.22.18+157", "app": "uptodown", "t0_t8_ms": 3680.2, "peak_mib": 480.7, "idle_mib": 304.0, "note": "ADR 111 QGK dados"},
]

STATIC_AUDIT = [
    ("ANGLE / Swap", "Readback síncrono GPU→CPU em OP_SWAP", "tests/differential/host/angle_display.c:679-740", "STATIC", "eglCreatePbufferSurface + glReadPixels(GL_RGBA, UNSIGNED_BYTE) força stall GPU→CPU a cada quadro."),
    ("ANGLE / Swap", "Flip vertical em CPU por quadro", "tests/differential/host/angle_display.c:733-737", "STATIC", "Loop 3× memcpy por linha para inverter origem OpenGL → Android."),
    ("IPC / Wire", "Resposta de quadro de até 64 MiB no socket", "tests/fixtures/egl_probe/wire.h:14", "STATIC", "REPLY_LIMIT = (64 << 20) + 4 sobre Unix stream."),
    ("ANGLE / EGLImage", "Writeback síncrono OP_IMAGE_READ", "tests/differential/host/angle_display.c:779-799; display.c:338", "STATIC", "Lê textura de volta ao AHardwareBuffer em glFlush, cerca, swap ou exclusão."),
    ("EGL / Alpha", "Loop CPU forçando alpha=0xff", "tests/fixtures/egl_probe/display.c:1452-1453", "STATIC", "Percorre pixels em CPU quando !EGL_ALPHA_SIZE."),
    ("EGL / Sync", "EGL_KHR_fence_sync síncrono (glFinish)", "tests/fixtures/egl_probe/display.c:1620-1650", "STATIC", "Fence nasce sinalizada após glFinish(); sem sync_file real."),
    ("Allocator", "Orçamento e usos CPU+GPU", "src/subsystems/android/graphics_allocator.rs:28-31,41", "STATIC", "BUDGET=512 MiB, MAX_OUTSTANDING=512, MAX_SIZE=64 MiB, USAGES=0xb33."),
    ("Mapper", "AHardwareBuffer_lock/unlock stubs", "essentials/graphics/gen/nativewindow.c:13-14", "STATIC", "Implementação vazia no stub nativewindow.c."),
    ("Compositor", "cover() e blend em CPU", "src/subsystems/android/display/surface_flinger/app_layers.rs:160-200", "STATIC", "Lê cada linha via pixels.read para Vec<u32> para detectar opacidade."),
    ("VSync / Timing", "Cadência lógica fixa de 60 Hz", "src/subsystems/android/display/surface_flinger.rs:1815-1816,1887; presentation.rs:828,834-835", "STATIC", "16_666_667 ns fixo, max_acquired_buffers(60), acquire fence = -1."),
    ("VSync", "Cadência racional sem CADisplayLink", "src/subsystems/android/display/vsync.rs", "STATIC", "Evita drift acumulado em BitTube nysv (216 B), mas sem relógio físico do monitor."),
    ("Presenter / Metal", "Hop zero-copy mmap + bytesNoCopy", "src/platforms/macos/android_window.swift:1605-1615", "STATIC", "Mapeamento PROT_READ MAP_SHARED embrulhado em MTLBuffer (.storageModeShared)."),
    ("Presenter / Metal", "Kernel compute present_rgbx", "src/platforms/macos/android_window.swift:1206-1250", "STATIC", "Converte uchar4 → float4 / 255.0f para base + panel + 6 overlays."),
    ("Presenter / Layer", "framebufferOnly = false", "src/platforms/macos/android_window.swift:1292", "STATIC", "Impede otimizações de render target/compressão de framebuffer."),
    ("Presenter / Sync", "displaySyncEnabled C11 (AET-152)", "src/platforms/macos/android_window.swift:1299,1354,1361", "STATIC", "false em janela (~10 ms vs 32-49 ms), true em tela cheia."),
    ("ANGLE / Cache", "Evicção tudo-ou-nada do cache de shaders", "tests/differential/host/angle_display.c:96-147", "STATIC", "CACHE_ENTRY=4 MiB, CACHE_TOTAL=32 MiB; apaga tudo acima de 24 MiB."),
    ("Vulkan", "Sem ICD / MoltenVK / fixture", "tasks/035-graficos-vulkan.md; tasks/217-zephyr-vulkan.md", "UNAVAILABLE", "system_config.rs:568-569 é apenas fixture #[cfg(test)]."),
]


def stats_of(values: list[float]) -> dict | None:
    if not values:
        return None
    s = sorted(values)
    n = len(s)
    p95_idx = max(0, min(n - 1, ((95 * n + 99) // 100) - 1))
    return {
        "n": n,
        "min": round(s[0], 2),
        "median": round(statistics.median(s), 2),
        "mean": round(statistics.fmean(s), 2),
        "p95": round(s[p95_idx], 2),
        "max": round(s[-1], 2),
        "spread": round(s[-1] - s[0], 2),
        "samples": [round(v, 2) for v in values],
    }


def shader_cache_stats(home: Path, pkg: str) -> dict:
    aet = home / "Library/Application Support/Aether/Applications" / f"{pkg}.aet"
    if not aet.is_dir():
        return {"files": 0, "bytes": 0}
    total_f = 0
    total_b = 0
    for g in aet.rglob("graphics-programs"):
        if g.is_dir():
            for f in g.iterdir():
                if f.is_file():
                    total_f += 1
                    total_b += f.stat().st_size
    return {"files": total_f, "bytes": total_b}


def parse_frame_events(ev_dir: str | None) -> dict:
    if not ev_dir:
        return {"status": "UNAVAILABLE", "displayed": None}
    p = Path(ev_dir)
    if not p.is_dir():
        return {"status": "UNAVAILABLE", "displayed": None}
    texts = []
    for name in ["authority.stderr", "surfaceflinger.stderr", "presenter.stdout", "presentation.log"]:
        fp = p / name
        if fp.is_file():
            texts.append(fp.read_text(errors="replace"))
    joined = "\n".join(texts)
    m_disp = re.search(r"displayed=(\d+)", joined)
    m_mean = re.search(r"mean_receipt_to_display_ms=([0-9.]+)", joined)
    m_map = re.search(r"mean_map_ms=([0-9.]+)", joined)
    return {
        "status": "MEASURED" if (m_disp or m_mean) else "UNAVAILABLE",
        "displayed": int(m_disp.group(1)) if m_disp else None,
        "mean_receipt_to_display_ms": float(m_mean.group(1)) if m_mean else None,
        "mean_map_ms": float(m_map.group(1)) if m_map else None,
    }


def install_lab_apk(lab_home: Path, apk: Path) -> str | None:
    env = os.environ.copy()
    env["HOME"] = str(lab_home)
    env["ANDROID_HOME"] = ANDROID_HOME
    before = set()
    apps_dir = lab_home / "Library/Application Support/Aether/Applications"
    if apps_dir.exists():
        before = {p.stem for p in apps_dir.glob("*.aet")}
    r = subprocess.run(
        [str(BASELINE_BIN), "install", "--yes", str(apk)],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        timeout=180,
    )
    if r.returncode != 0:
        print(f"  [lab install FAIL] {apk.name} rc={r.returncode}: {(r.stderr or r.stdout).strip()[-240:]}", flush=True)
        return None
    after = {p.stem for p in apps_dir.glob("*.aet")} if apps_dir.exists() else set()
    added = sorted(after - before)
    pkg = added[0] if added else None
    print(f"  [lab install OK] {apk.name} -> {pkg}", flush=True)
    return pkg


def role_footprint_map(bench: dict) -> dict[str, dict]:
    out: dict[str, dict] = {}
    for p in bench.get("procs", []):
        role = p.get("role", "other")
        # Normalize helper names cleanly
        if "angle_display" in role:
            key = "angle_display"
        elif "aether-window" in role:
            key = "aether-window"
        elif "aether (CLI)" in role:
            key = "aether (CLI)"
        elif "aether (app)" in role:
            key = "aether (app/ART)"
        elif "check-policy" in role:
            key = "check-policy"
        elif "graphics-allocator" in role:
            key = "graphics-allocator"
        else:
            key = role
        cur = out.setdefault(key, {"peak_mib": 0.0, "idle_mib": 0.0, "rss_idle_mib": 0.0, "threads_idle": 0, "fds_idle": 0, "count": 0})
        cur["peak_mib"] = round(cur["peak_mib"] + p.get("peak_mib", 0.0), 2)
        cur["idle_mib"] = round(cur["idle_mib"] + p.get("idle_mib", 0.0), 2)
        cur["rss_idle_mib"] = round(cur["rss_idle_mib"] + p.get("rss_idle_mib", 0.0), 2)
        cur["threads_idle"] += p.get("threads_idle", 0)
        cur["fds_idle"] += p.get("fds_idle", 0)
        cur["count"] += 1
    return out


def label_bench_helpers(bench: dict) -> dict:
    # `aether run --bench` prints generic "aether" for servicemanager, vold, and graphics-allocator.
    # Annotate clearly by ascending idle_mib only as ESTIMATED role hints? No — keep exact label!
    return bench


def run_one_app(spec: tuple, lab_home: Path, runs_override: int | None) -> dict:
    key, label, pkg, home_kind, apk, default_runs, note = spec
    runs = runs_override if runs_override is not None else default_runs
    home = lab_home if home_kind == "lab" else PERSONAL_HOME

    if home_kind == "lab":
        if apk is None or not apk.is_file():
            return {"key": key, "label": label, "pkg": pkg, "status": "UNAVAILABLE", "reason": f"APK ausente: {apk}", "note": note}
        installed_pkg = install_lab_apk(lab_home, apk)
        if not installed_pkg:
            return {"key": key, "label": label, "pkg": pkg, "status": "FAILED", "reason": "Falha na instalação em laboratório", "note": note}
        pkg = installed_pkg

    env = os.environ.copy()
    env["HOME"] = str(home)
    env["ANDROID_HOME"] = ANDROID_HOME

    cache_before = shader_cache_stats(home, pkg)
    samples = []
    print(f"\n=== Z00 [{key}] ({pkg}, {home_kind}, {runs} runs, cache_before={cache_before['files']} files/{cache_before['bytes']/1024:.1f} KiB) ===", flush=True)
    for idx in range(1, runs + 1):
        t_wall = time.monotonic()
        try:
            r = subprocess.run(
                [str(BASELINE_BIN), "run", pkg, "--bench", "--regime", "quickcore"],
                cwd=ROOT,
                env=env,
                capture_output=True,
                text=True,
                timeout=120,
            )
            combined = r.stdout + "\n" + r.stderr
            b = collect.parse_bench(combined)
            b["rc"] = r.returncode
            b["wall_s"] = round(time.monotonic() - t_wall, 3)
            b["run_index"] = idx
            b["temp_kind"] = "cold" if (home_kind == "lab" and idx == 1) else "warm"
            b["frame_events"] = parse_frame_events(b.get("evidence_dir"))
            b["roles"] = role_footprint_map(b)
            if r.returncode != 0 or "startup_ms" not in b:
                b["error_tail"] = combined.strip()[-320:]
                print(f"  run {idx}/{runs} [{b['temp_kind']}] FAIL rc={r.returncode}: {b['error_tail'][:180]}", flush=True)
            else:
                ang = b["roles"].get("angle_display", {}).get("idle_mib", 0.0)
                win = b["roles"].get("aether-window", {}).get("idle_mib", 0.0)
                print(
                    f"  run {idx}/{runs} [{b['temp_kind']}] T0->T8={b['startup_ms']:.1f}ms "
                    f"peak={b.get('peak_mib',0):.1f} idle={b.get('idle_mib',0):.1f} "
                    f"angle={ang:.1f} win={win:.1f} p={b.get('pressure')} lp={b.get('lowpowermode')}",
                    flush=True,
                )
            samples.append(b)
        except subprocess.TimeoutExpired:
            print(f"  run {idx}/{runs} TIMEOUT 120s", flush=True)
            samples.append({"run_index": idx, "rc": -1, "error_tail": "TIMEOUT 120s", "temp_kind": "cold" if (home_kind == "lab" and idx == 1) else "warm"})
        time.sleep(0.5)

    cache_after = shader_cache_stats(home, pkg)
    valid = [s for s in samples if s.get("rc") == 0 and "startup_ms" in s]
    warm = [s for s in valid if s["temp_kind"] == "warm"]
    cold = [s for s in valid if s["temp_kind"] == "cold"]

    def summarize(group: list[dict]) -> dict | None:
        if not group:
            return None
        phase_keys = ["prep", "svcs", "spawn", "art", "attach", "finA", "fin2act", "a2fr", "f2mt"]
        phases = {
            k: stats_of([g["phases_ms"][k] for g in group if k in g.get("phases_ms", {})])
            for k in phase_keys
        }
        all_roles = sorted({rk for g in group for rk in g.get("roles", {})})
        roles = {
            rk: {
                "idle_mib": stats_of([g["roles"][rk]["idle_mib"] for g in group if rk in g.get("roles", {})]),
                "peak_mib": stats_of([g["roles"][rk]["peak_mib"] for g in group if rk in g.get("roles", {})]),
                "rss_idle_mib": stats_of([g["roles"][rk]["rss_idle_mib"] for g in group if rk in g.get("roles", {})]),
            }
            for rk in all_roles
        }
        return {
            "t0_t8_ms": stats_of([g["startup_ms"] for g in group]),
            "shutdown_ms": stats_of([g["shutdown_ms"] for g in group if "shutdown_ms" in g]),
            "peak_mib": stats_of([g["peak_mib"] for g in group if "peak_mib" in g]),
            "idle_mib": stats_of([g["idle_mib"] for g in group if "idle_mib" in g]),
            "shared_idle_mib": stats_of([g["shared_idle_mib"] for g in group if "shared_idle_mib" in g]),
            "idle_procs": stats_of([float(g["idle_procs"]) for g in group if "idle_procs" in g]),
            "phases_ms": phases,
            "roles": roles,
            "pressures": sorted({g.get("pressure", "?") for g in group}),
            "lowpowermodes": sorted({g.get("lowpowermode", -1) for g in group}),
        }

    return {
        "key": key,
        "label": label,
        "pkg": pkg,
        "home_kind": home_kind,
        "note": note,
        "status": "MEASURED" if valid else "FAILED",
        "valid_runs": len(valid),
        "total_runs": runs,
        "shader_cache_before": cache_before,
        "shader_cache_after": cache_after,
        "summary_all": summarize(valid),
        "summary_warm": summarize(warm),
        "summary_cold": summarize(cold),
        "samples": [
            {
                "run_index": s.get("run_index"),
                "temp_kind": s.get("temp_kind"),
                "rc": s.get("rc"),
                "startup_ms": s.get("startup_ms"),
                "shutdown_ms": s.get("shutdown_ms"),
                "peak_mib": s.get("peak_mib"),
                "idle_mib": s.get("idle_mib"),
                "shared_idle_mib": s.get("shared_idle_mib"),
                "idle_procs": s.get("idle_procs"),
                "pressure": s.get("pressure"),
                "lowpowermode": s.get("lowpowermode"),
                "phases_ms": s.get("phases_ms"),
                "roles": s.get("roles"),
                "frame_events": s.get("frame_events"),
                "error_tail": s.get("error_tail"),
            }
            for s in samples
        ],
    }


def probe_angle_selftest() -> dict:
    exe = ROOT / "essentials/graphics/angle_display"
    angle_dir = Path(ANDROID_HOME) / "emulator/lib64/gles_angle"
    if not exe.is_file() or not angle_dir.is_dir():
        return {"key": "gles_fixture", "label": "GLES / ANGLE selftest", "status": "UNAVAILABLE", "reason": "angle_display ou SDK gles_angle ausente"}
    t0 = time.monotonic()
    r = subprocess.run([str(exe)], cwd=angle_dir, capture_output=True, text=True, timeout=30)
    ms = round((time.monotonic() - t0) * 1000.0, 2)
    return {
        "key": "gles_fixture",
        "label": "GLES / ANGLE selftest",
        "status": "MEASURED" if r.returncode == 0 else "FAILED",
        "rc": r.returncode,
        "elapsed_ms": ms,
        "stdout": r.stdout.strip()[:400],
        "stderr": r.stderr.strip()[:400],
        "note": "Selftest direto do processo ANGLE Metal (essentials/graphics/angle_display sem socket)",
    }


def load_alloc_profiles() -> dict:
    out = {}
    for key, rel in [
        ("uptodown", "target/profile/aet206-02324/bundle.json"),
        ("vlc", "target/profile/aet206-02324-vlc/bundle.json"),
    ]:
        p = ROOT / rel
        if p.is_file():
            d = json.loads(p.read_text())
            app_data = d.get("apps", {}).get(key, {})
            al = app_data.get("alloc", {})
            ex = al.get("exit", {}) if isinstance(al.get("exit"), dict) else {}
            tot_bytes = ex.get("total_alloc_bytes") or sum(b.get("ab", 0) for b in al.get("buckets", []))
            tot_count = ex.get("total_alloc_count") or sum(b.get("ac", 0) for b in al.get("buckets", []))
            out[key] = {
                "source": rel,
                "provenance": "EXACT",
                "total_alloc_mib": round(tot_bytes / 1048576.0, 2),
                "total_alloc_count": tot_count,
                "peak_live_mib": round(ex.get("peak_live_bytes", 0) / 1048576.0, 2),
                "survivors_bytes": al.get("survivor_total_bytes", 0),
                "top_stacks": al.get("top_alloc_stacks", [])[:8],
            }
    return out


def build_html(bundle: dict, out_html: Path):
    data_json = json.dumps(bundle, ensure_ascii=False).replace("</", "<\\/")
    page = f"""<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<title>Zephyr Z00 — Mapa Gráfico Offline &amp; Baseline (0.23.24+182)</title>
<style>
  :root {{
    --bg: #0e1116; --card: #161b22; --border: #262e3a; --fg: #e6edf3;
    --muted: #8b949e; --accent: #58a6ff; --ok: #3fb950; --warn: #d29922;
    --bad: #f85149; --purple: #bc8cff; --teal: #39c5cf;
  }}
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif; background: var(--bg); color: var(--fg); line-height: 1.45; }}
  header {{ padding: 18px 24px; border-bottom: 1px solid var(--border); background: #11161d; display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 12px; }}
  header h1 {{ margin: 0; font-size: 19px; font-weight: 650; }}
  header .meta {{ font-size: 12px; color: var(--muted); }}
  main {{ max-width: 1320px; margin: 0 auto; padding: 20px 24px 60px; display: grid; gap: 18px; }}
  section {{ background: var(--card); border: 1px solid var(--border); border-radius: 10px; padding: 16px 18px; }}
  h2 {{ margin: 0 0 12px; font-size: 15px; font-weight: 650; display: flex; justify-content: space-between; align-items: center; }}
  .badge {{ display: inline-block; font-size: 10px; font-weight: 700; letter-spacing: .04em; padding: 2px 7px; border-radius: 99px; text-transform: uppercase; }}
  .b-MEASURED, .b-EXACT {{ background: rgba(63,185,80,.18); color: var(--ok); }}
  .b-SAMPLED {{ background: rgba(88,166,255,.18); color: var(--accent); }}
  .b-ESTIMATED {{ background: rgba(210,153,34,.2); color: var(--warn); }}
  .b-STATIC {{ background: rgba(188,140,255,.2); color: var(--purple); }}
  .b-UNAVAILABLE, .b-FAILED {{ background: rgba(248,81,73,.2); color: var(--bad); }}
  .grid-2 {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(380px, 1fr)); gap: 16px; }}
  .controls {{ display: flex; flex-wrap: wrap; gap: 10px; align-items: center; font-size: 12px; color: var(--muted); margin-bottom: 10px; }}
  select, input {{ background: #0d1117; color: var(--fg); border: 1px solid var(--border); border-radius: 6px; padding: 5px 8px; font-size: 12px; }}
  table {{ width: 100%; border-collapse: collapse; font-size: 12px; }}
  th, td {{ padding: 6px 8px; border-bottom: 1px solid var(--border); text-align: left; vertical-align: top; }}
  th {{ color: var(--muted); font-weight: 600; background: #12171e; position: sticky; top: 0; }}
  td.num, th.num {{ text-align: right; font-variant-numeric: tabular-nums; }}
  .bar-row {{ display: grid; grid-template-columns: 155px 1fr 125px; gap: 10px; align-items: center; margin: 5px 0; font-size: 12px; }}
  .bar-track {{ height: 18px; background: #0d1117; border-radius: 4px; overflow: hidden; display: flex; border: 1px solid #222933; }}
  .seg {{ height: 100%; transition: width .2s; }}
  .legend {{ display: flex; flex-wrap: wrap; gap: 12px; font-size: 11px; color: var(--muted); margin-top: 8px; }}
  .legend span i {{ display: inline-block; width: 10px; height: 10px; border-radius: 2px; margin-right: 5px; vertical-align: -1px; }}
  .pipe {{ display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }}
  .node {{ background: #0d1117; border: 1px solid var(--border); border-radius: 8px; padding: 8px 10px; min-width: 145px; font-size: 11px; }}
  .node b {{ display: block; color: var(--fg); margin-bottom: 2px; font-size: 12px; }}
  .node.hot {{ border-color: rgba(248,81,73,.65); }}
  .node.zero {{ border-color: rgba(63,185,80,.65); }}
  .arrow {{ color: var(--muted); font-weight: 700; }}
  code {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11px; color: var(--teal); }}
  .small {{ font-size: 11px; color: var(--muted); }}
</style>
</head>
<body>
<header>
  <div>
    <h1>Zephyr Z00 — Auditoria Gráfica &amp; Baseline Offline</h1>
    <div class="meta" id="meta-line"></div>
  </div>
  <div class="meta">Build <code>0.23.24+182</code> · branch <code>marco/m07.5</code> · ADR 113 · 100% offline</div>
</header>
<main>
  <section>
    <h2>1. Pipeline gráfico atual (Z00) <span class="badge b-STATIC">STATIC</span></h2>
    <div class="pipe">
      <div class="node"><b>App Android</b>HWUI / Skia / Impeller<br><code>SurfaceView</code> / <code>ViewRootImpl</code></div>
      <div class="arrow">→</div>
      <div class="node"><b>Driver EGL convidado</b><code>egl_probe/display.c</code><br>Fence = <code>glFinish()</code></div>
      <div class="arrow">→</div>
      <div class="node hot"><b>Socket Unix</b><code>OP_SWAP</code> / <code>OP_IMAGE_READ</code><br><code>REPLY_LIMIT = 64 MiB</code></div>
      <div class="arrow">→</div>
      <div class="node hot"><b>angle_display</b>ANGLE Metal Pbuffer<br><code>glReadPixels</code> + flip 3× memcpy</div>
      <div class="arrow">→</div>
      <div class="node hot"><b>AHardwareBuffer</b><code>graphics_allocator.rs</code><br>512 MiB cap · loop alpha CPU</div>
      <div class="arrow">→</div>
      <div class="node"><b>SurfaceFlinger</b><code>app_layers.rs</code><br><code>cover()</code> CPU · 60 Hz fixo</div>
      <div class="arrow">→</div>
      <div class="node zero"><b>aether-window (Swift)</b><code>mmap + bytesNoCopy</code><br>zero-copy neste hop</div>
      <div class="arrow">→</div>
      <div class="node hot"><b>Metal present_rgbx</b><code>framebufferOnly=false</code><br><code>uchar4 → float4/255</code></div>
    </div>
  </section>

  <section>
    <h2>2. Baseline por aplicativo — T0→T8 &amp; Memória em repouso <span class="badge b-MEASURED">MEASURED</span></h2>
    <div class="controls">
      <label>Série:
        <select id="series-mode">
          <option value="warm">Warm (cache quente)</option>
          <option value="cold">Cold (1ª abertura em lab)</option>
          <option value="all">Todas válidas</option>
        </select>
      </label>
      <label>Comparar app A: <select id="cmp-a"></select></label>
      <label>vs app B: <select id="cmp-b"></select></label>
    </div>
    <div style="overflow-x:auto">
      <table id="apps-table"></table>
    </div>
  </section>

  <div class="grid-2">
    <section>
      <h2>3. Composição de <code>phys_footprint</code> em repouso (MiB) <span class="badge b-SAMPLED">SAMPLED</span></h2>
      <div id="mem-bars"></div>
      <div class="legend" id="mem-legend"></div>
    </section>
    <section>
      <h2>4. Waterfall <code>T0→T8</code> (mediana ms) <span class="badge b-EXACT">EXACT</span></h2>
      <div id="phase-bars"></div>
      <div class="legend" id="phase-legend"></div>
    </section>
  </div>

  <section>
    <h2>5. Comparação lado a lado (amostras individuais)</h2>
    <div class="grid-2" id="compare-panels"></div>
  </section>

  <section>
    <h2>6. Histórico pré-ANGLE → 0.23.24+182 <span class="badge b-MEASURED">MEASURED</span></h2>
    <div style="overflow-x:auto"><table id="hist-table"></table></div>
  </section>

  <section>
    <h2>7. Heap Rust <code>alloc-profile</code> (`0.23.24+182`) <span class="badge b-EXACT">EXACT</span></h2>
    <div id="alloc-section"></div>
  </section>

  <section>
    <h2>8. Auditoria estática, fixtures &amp; lacunas <span class="badge b-STATIC">STATIC</span></h2>
    <div class="controls">
      <label>Filtrar subsistema/texto: <input id="audit-filter" placeholder="ex.: ANGLE, VSync, copy, Vulkan"></label>
      <label>Proveniência:
        <select id="audit-prov">
          <option value="">Todas</option>
          <option value="STATIC">STATIC</option>
          <option value="UNAVAILABLE">UNAVAILABLE</option>
        </select>
      </label>
    </div>
    <div style="overflow-x:auto"><table id="audit-table"></table></div>
  </section>
</main>
<script>
const DATA = {data_json};
const ROLE_COLORS = {{
  "aether (app/ART)": "#58a6ff",
  "angle_display": "#f85149",
  "aether-window": "#d29922",
  "aether (CLI)": "#3fb950",
  "graphics-allocator": "#39c5cf",
  "check-policy": "#bc8cff",
  "aether": "#6e7681"
}};
const PHASE_COLORS = {{
  prep: "#3fb950", svcs: "#58a6ff", spawn: "#8b949e", art: "#bc8cff",
  attach: "#39c5cf", finA: "#d29922", fin2act: "#e3b341", a2fr: "#f0883e", f2mt: "#f85149"
}};
const el = id => document.getElementById(id);
const fmt = (v, d=1) => (v === null || v === undefined || Number.isNaN(v)) ? "—" : Number(v).toFixed(d);
const esc = s => String(s ?? "").replace(/[&<>"]/g, c => ({{"&":"&amp;","<":"&lt;",">":"&gt;","\\"":"&quot;"}}[c]));

function pickSummary(app, mode) {{
  if (mode === "warm" && app.summary_warm) return app.summary_warm;
  if (mode === "cold" && app.summary_cold) return app.summary_cold;
  return app.summary_all;
}}

function renderMeta() {{
  const e = DATA.env_before || {{}};
  el("meta-line").textContent = `Gerado em ${{DATA.generated_at}} · Load: ${{e.loadavg || "?"}} · Bateria/Energia: ${{e.power || "?"}} · GLES selftest: ${{DATA.gles_fixture?.status || "?"}} · Vulkan: UNAVAILABLE`;
}}

function renderApps() {{
  const mode = el("series-mode").value;
  let html = `<thead><tr>
    <th>App</th><th>Home</th><th>Status</th><th class="num">N</th>
    <th class="num">T0→T8 med (min–max)</th><th class="num">p95 ms</th>
    <th class="num">Pico MiB</th><th class="num">Repouso MiB</th>
    <th class="num">ANGLE MiB</th><th class="num">Window MiB</th><th class="num">CLI MiB</th>
    <th class="num">Cache shaders</th><th>Pressão / LP</th>
  </tr></thead><tbody>`;
  for (const a of DATA.apps) {{
    const s = pickSummary(a, mode);
    const t = s?.t0_t8_ms;
    const ang = s?.roles?.["angle_display"]?.idle_mib?.median;
    const win = s?.roles?.["aether-window"]?.idle_mib?.median;
    const cli = s?.roles?.["aether (CLI)"]?.idle_mib?.median;
    const ca = a.shader_cache_after || {{}};
    html += `<tr>
      <td><b>${{esc(a.label)}}</b><div class="small"><code>${{esc(a.pkg || "—")}}</code> · ${{esc(a.note || "")}}</div></td>
      <td>${{esc(a.home_kind)}}</td>
      <td><span class="badge b-${{a.status}}">${{a.status}}</span></td>
      <td class="num">${{s ? t.n : "0"}}/${{a.total_runs}}</td>
      <td class="num">${{t ? `${{fmt(t.median)}} (${{fmt(t.min)}}–${{fmt(t.max)}})` : "—"}}</td>
      <td class="num">${{t ? fmt(t.p95) : "—"}}</td>
      <td class="num">${{s ? fmt(s.peak_mib?.median) : "—"}}</td>
      <td class="num">${{s ? fmt(s.idle_mib?.median) : "—"}}</td>
      <td class="num" style="color:#f85149;font-weight:600">${{fmt(ang)}}</td>
      <td class="num" style="color:#d29922;font-weight:600">${{fmt(win)}}</td>
      <td class="num">${{fmt(cli)}}</td>
      <td class="num">${{ca.files ?? 0}} (${{fmt((ca.bytes || 0)/1024)}} KiB)</td>
      <td>${{s ? `${{esc(s.pressures.join(","))}} / ${{esc(s.lowpowermodes.join(","))}}` : "—"}}</td>
    </tr>`;
  }}
  if (DATA.gles_fixture) {{
    const g = DATA.gles_fixture;
    html += `<tr><td><b>${{esc(g.label)}}</b><div class="small">${{esc(g.note)}}</div></td><td>host</td>
      <td><span class="badge b-${{g.status}}">${{g.status}}</span></td><td class="num">1</td>
      <td class="num">${{fmt(g.elapsed_ms)}} ms</td><td colspan="8" class="small"><code>${{esc(g.stdout || g.reason || "")}}</code></td></tr>`;
  }}
  html += `<tr><td><b>Vulkan fixture</b><div class="small">Sem ICD/MoltenVK nem fixture executável (AET-035 / AET-217)</div></td><td>—</td>
    <td><span class="badge b-UNAVAILABLE">UNAVAILABLE</span></td><td class="num">0</td><td colspan="9" class="small">Não anunciado em produção</td></tr>`;
  html += "</tbody>";
  el("apps-table").innerHTML = html;
}}

function renderBars() {{
  const mode = el("series-mode").value;
  const measured = DATA.apps.filter(a => pickSummary(a, mode));
  const maxMem = Math.max(1, ...measured.map(a => pickSummary(a, mode).idle_mib?.median || 0));
  const roleOrder = ["aether (app/ART)", "angle_display", "aether-window", "aether (CLI)", "graphics-allocator", "check-policy", "aether"];
  el("mem-bars").innerHTML = measured.map(a => {{
    const s = pickSummary(a, mode);
    const total = s.idle_mib?.median || 0;
    const segs = roleOrder.map(r => {{
      const v = s.roles?.[r]?.idle_mib?.median || 0;
      if (!v) return "";
      const w = (v / maxMem) * 100;
      return `<div class="seg" style="width:${{w}}%;background:${{ROLE_COLORS[r] || "#6e7681"}}" title="${{r}}: ${{fmt(v)}} MiB"></div>`;
    }}).join("");
    const gfx = (s.roles?.["angle_display"]?.idle_mib?.median || 0) + (s.roles?.["aether-window"]?.idle_mib?.median || 0);
    return `<div class="bar-row"><div>${{esc(a.label)}}</div><div class="bar-track">${{segs}}</div><div class="num">${{fmt(total)}} MiB <span class="small">(g=${{fmt(gfx,0)}})</span></div></div>`;
  }}).join("");
  el("mem-legend").innerHTML = roleOrder.map(r => `<span><i style="background:${{ROLE_COLORS[r]}}"></i>${{esc(r)}}</span>`).join("");

  const maxT = Math.max(1, ...measured.map(a => pickSummary(a, mode).t0_t8_ms?.median || 0));
  const phaseOrder = ["prep","svcs","spawn","art","attach","finA","fin2act","a2fr","f2mt"];
  el("phase-bars").innerHTML = measured.map(a => {{
    const s = pickSummary(a, mode);
    const total = s.t0_t8_ms?.median || 0;
    const segs = phaseOrder.map(p => {{
      const v = s.phases_ms?.[p]?.median || 0;
      if (!v) return "";
      return `<div class="seg" style="width:${{(v/maxT)*100}}%;background:${{PHASE_COLORS[p]}}" title="${{p}}: ${{fmt(v)}} ms"></div>`;
    }}).join("");
    return `<div class="bar-row"><div>${{esc(a.label)}}</div><div class="bar-track">${{segs}}</div><div class="num">${{fmt(total,0)}} ms</div></div>`;
  }}).join("");
  el("phase-legend").innerHTML = phaseOrder.map(p => `<span><i style="background:${{PHASE_COLORS[p]}}"></i>${{p}}</span>`).join("");
}}

function renderCompare() {{
  const ka = el("cmp-a").value, kb = el("cmp-b").value;
  el("compare-panels").innerHTML = [ka, kb].map(k => {{
    const a = DATA.apps.find(x => x.key === k);
    if (!a) return "";
    const rows = (a.samples || []).map(s => `<tr>
      <td>#${{s.run_index}} (${{s.temp_kind}})</td><td class="num">${{fmt(s.startup_ms)}}</td>
      <td class="num">${{fmt(s.peak_mib)}}</td><td class="num">${{fmt(s.idle_mib)}}</td>
      <td class="num">${{fmt(s.roles?.["angle_display"]?.idle_mib)}}</td>
      <td class="num">${{fmt(s.roles?.["aether-window"]?.idle_mib)}}</td>
      <td>${{s.rc === 0 ? esc(s.pressure || "?") : "ERR"}}</td></tr>`).join("");
    return `<div><h3 style="margin:0 0 6px;font-size:13px">${{esc(a.label)}} <span class="small">(${{esc(a.pkg)}})</span></h3>
      <table><thead><tr><th>Run</th><th class="num">T0→T8</th><th class="num">Pico</th><th class="num">Repouso</th><th class="num">ANGLE</th><th class="num">Window</th><th>Status</th></tr></thead>
      <tbody>${{rows}}</tbody></table></div>`;
  }}).join("");
}}

function renderStatic() {{
  el("hist-table").innerHTML = `<thead><tr><th>Build</th><th>App</th><th class="num">T0→T8 ms</th><th class="num">Pico MiB</th><th class="num">Repouso MiB</th><th>Nota</th></tr></thead><tbody>` +
    DATA.historical.map(h => `<tr><td><b>${{esc(h.build)}}</b></td><td>${{esc(h.app)}}</td><td class="num">${{fmt(h.t0_t8_ms)}}</td><td class="num">${{fmt(h.peak_mib)}}</td><td class="num">${{fmt(h.idle_mib)}}</td><td>${{esc(h.note)}}</td></tr>`).join("") +
    `</tbody>`;

  const allocs = DATA.alloc_profiles || {{}};
  const keys = Object.keys(allocs);
  el("alloc-section").innerHTML = keys.length ? keys.map(k => {{
    const x = allocs[k];
    const top = (x.top_stacks || []).map(st => `<tr><td><code>${{esc(st.top_fn || "?")}}</code></td><td class="num">${{fmt((st.alloc_bytes||0)/1048576, 2)}} MiB</td><td class="num">${{st.alloc_count || 0}}</td></tr>`).join("");
    return `<div style="margin-bottom:12px"><b>${{esc(k)}}</b> · <code>${{esc(x.source)}}</code> · Total: <b>${{fmt(x.total_alloc_mib,2)}} MiB</b> (${{x.total_alloc_count}} allocs) · Pico vivo: <b>${{fmt(x.peak_live_mib,2)}} MiB</b> · Sobreviventes: <b>${{x.survivors_bytes}} B</b>
      <table><thead><tr><th>Top stack</th><th class="num">Alocado</th><th class="num">Calls</th></tr></thead><tbody>${{top}}</tbody></table></div>`;
  }}).join("") : `<div class="small">Nenhum bundle alloc-profile anexado.</div>`;
}}

function renderAudit() {{
  const q = el("audit-filter").value.toLowerCase();
  const pv = el("audit-prov").value;
  const rows = DATA.static_audit.filter(([sub, item, loc, prov, desc]) =>
    (!pv || prov === pv) && (!q || `${{sub}} ${{item}} ${{loc}} ${{desc}}`.toLowerCase().includes(q))
  );
  el("audit-table").innerHTML = `<thead><tr><th>Subsistema</th><th>Achado</th><th>Arquivo / Linha</th><th>Prov.</th><th>Detalhe</th></tr></thead><tbody>` +
    rows.map(([sub, item, loc, prov, desc]) => `<tr><td>${{esc(sub)}}</td><td><b>${{esc(item)}}</b></td><td><code>${{esc(loc)}}</code></td><td><span class="badge b-${{prov}}">${{prov}}</span></td><td>${{esc(desc)}}</td></tr>`).join("") +
    `</tbody>`;
}}

function initSelectors() {{
  for (const id of ["cmp-a", "cmp-b"]) {{
    el(id).innerHTML = DATA.apps.map(a => `<option value="${{a.key}}">${{esc(a.label)}}</option>`).join("");
  }}
  if (DATA.apps.some(a => a.key === "uptodown")) el("cmp-a").value = "uptodown";
  if (DATA.apps.some(a => a.key === "vlc")) el("cmp-b").value = "vlc";
  el("series-mode").onchange = () => {{ renderApps(); renderBars(); }};
  el("cmp-a").onchange = renderCompare;
  el("cmp-b").onchange = renderCompare;
  el("audit-filter").oninput = renderAudit;
  el("audit-prov").onchange = renderAudit;
}}

renderMeta();
initSelectors();
renderApps();
renderBars();
renderCompare();
renderStatic();
renderAudit();
</script>
</body>
</html>
"""
    out_html.parent.mkdir(parents=True, exist_ok=True)
    out_html.write_text(page, encoding="utf-8")
    print(f"Wrote offline HTML map: {out_html} ({out_html.stat().st_size} B)", flush=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--apps", default="all", help="Comma-separated keys or 'all'")
    ap.add_argument("--runs", type=int, default=None, help="Override run count per app")
    ap.add_argument("--out", default="target/profile/zephyr-z00")
    ap.add_argument("--html", default="target/profile/zephyr-z00-map.html")
    ap.add_argument("--html-only", action="store_true")
    args = ap.parse_args()

    out_dir = ROOT / args.out
    bundle_path = out_dir / "z00-bundle.json"
    out_html = ROOT / args.html

    if args.html_only:
        bundle = json.loads(bundle_path.read_text())
        bundle["alloc_profiles"] = load_alloc_profiles()
        build_html(bundle, out_html)
        return

    out_dir.mkdir(parents=True, exist_ok=True)
    chosen = (
        BASELINE_TARGETS
        if args.apps == "all"
        else [t for t in BASELINE_TARGETS if t[0] in {x.strip() for x in args.apps.split(",")}]
    )
    lab_home = ROOT / "target/launchers.noindex/zephyr-z00-lab"
    if any(t[3] == "lab" for t in chosen) and lab_home.exists():
        shutil.rmtree(lab_home, ignore_errors=True)
    lab_home.mkdir(parents=True, exist_ok=True)

    bundle = {
        "schema": "zephyr-z00-1.0",
        "build": "0.23.24 (build 182)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "env_before": collect.host_snapshot(),
        "historical": HISTORICAL,
        "static_audit": STATIC_AUDIT,
        "gles_fixture": probe_angle_selftest(),
        "apps": [],
        "alloc_profiles": load_alloc_profiles(),
    }
    try:
        for spec in chosen:
            bundle["apps"].append(run_one_app(spec, lab_home, args.runs))
            bundle_path.write_text(json.dumps(bundle, indent=1))
    finally:
        shutil.rmtree(lab_home, ignore_errors=True)
        bundle["env_after"] = collect.host_snapshot()
        bundle["alloc_profiles"] = load_alloc_profiles()
        bundle_path.write_text(json.dumps(bundle, indent=1))
        build_html(bundle, out_html)
        print(f"Saved {bundle_path}", flush=True)


if __name__ == "__main__":
    main()
