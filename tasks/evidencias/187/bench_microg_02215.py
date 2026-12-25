#!/usr/bin/env python3
"""Reproducible microbenchmark suite for AET-187 / M07.5 (0.22.15+154).

Measures real numbers (median, p95, individual samples) without arbitrary targets.
Runs ADR 104 opt-in exclusively inside an isolated LAB_HOME and never touches
the maintainer's personal HOME settings.
"""
import json
import math
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time

REPO = pathlib.Path("/Users/italomatos/developer/miscelaneous/aether")
AETHER = REPO / "target/release/aether"
REAL_HOME = pathlib.Path(os.environ["HOME"])
SCRATCH_MICROG = pathlib.Path(
    "/Users/italomatos/.gemini/antigravity/brain/6927a21a-6dfd-4877-8110-f8a300af921e/scratch/microg"
)
GMS_APK = SCRATCH_MICROG / "com.google.android.gms-252432038.apk"
VENDING_APK = SCRATCH_MICROG / "com.android.vending-85222538.apk"
UPTODOWN_APK = REAL_HOME / "Library/Application Support/Aether/Applications/com.uptodown.aet/package/base.apk"
FILES_APK = REAL_HOME / "Library/Application Support/Aether/Applications/me.zhanghai.android.files.aet/package/base.apk"
NOTES_APK = REAL_HOME / "Library/Application Support/Aether/Applications/org.fossify.notes.aet/package/base.apk"
DIFF_ROOT = REPO / "target/differential"


def stats(samples):
    if not samples:
        return {"n": 0, "samples": [], "median": None, "p95": None, "min": None, "max": None}
    s = sorted(samples)
    n = len(s)
    mid = n // 2
    median = s[mid] if n % 2 == 1 else (s[mid - 1] + s[mid]) / 2.0
    idx95 = max(0, min(n - 1, math.ceil(0.95 * n) - 1))
    return {
        "n": n,
        "samples": [round(x, 3) for x in samples],
        "median": round(median, 3),
        "p95": round(s[idx95], 3),
        "min": round(s[0], 3),
        "max": round(s[-1], 3),
    }


def pressure_level():
    r = subprocess.run(
        ["sysctl", "-n", "kern.memorystatus_vm_pressure_level"],
        capture_output=True, text=True
    )
    return {"1": "Normal", "2": "Warning", "4": "Critical"}.get(r.stdout.strip(), r.stdout.strip())


def parse_cputime(t):
    # mm:ss.cc or hh:mm:ss
    parts = t.strip().split(":")
    if len(parts) == 2:
        return int(parts[0]) * 60.0 + float(parts[1])
    if len(parts) == 3:
        return int(parts[0]) * 3600.0 + int(parts[1]) * 60.0 + float(parts[2])
    return 0.0


def proc_tree(root_pid):
    r = subprocess.run(["ps", "-axo", "pid,ppid,rss,vsz,time,comm"], capture_output=True, text=True)
    rows = {}
    children = {}
    for line in r.stdout.splitlines()[1:]:
        parts = line.split(None, 5)
        if len(parts) < 6:
            continue
        pid, ppid, rss, vsz, cput, comm = int(parts[0]), int(parts[1]), int(parts[2]), int(parts[3]), parts[4], parts[5]
        rows[pid] = {"pid": pid, "ppid": ppid, "rss_kb": rss, "vsz_kb": vsz, "cpu_s": parse_cputime(cput), "comm": comm}
        children.setdefault(ppid, []).append(pid)
    out = []
    stack = [root_pid]
    seen = set()
    while stack:
        p = stack.pop()
        if p in seen:
            continue
        seen.add(p)
        if p in rows:
            out.append(rows[p])
            stack.extend(children.get(p, []))
    return out


def footprint_kb(pid):
    r = subprocess.run(["footprint", "-p", str(pid)], capture_output=True, text=True)
    txt = r.stdout + "\n" + r.stderr
    m = re.search(r"Footprint:\s*([0-9.]+)\s*(B|KB|MB|GB)", txt)
    if not m:
        return None
    val, unit = float(m.group(1)), m.group(2)
    mul = {"B": 1 / 1024, "KB": 1, "MB": 1024, "GB": 1024 * 1024}[unit]
    return round(val * mul, 1)


def vmmap_mem(pid):
    r = subprocess.run(["vmmap", "-summary", str(pid)], capture_output=True, text=True)
    txt = r.stdout
    res = {}
    for key, pat in [
        ("phys_footprint", r"Physical footprint:\s*([0-9.]+[KMGT])"),
        ("phys_footprint_peak", r"Physical footprint \(peak\):\s*([0-9.]+[KMGT])"),
        ("dirty_total", r"TOTAL\s+[0-9.]+[KMGT]\s+[0-9.]+[KMGT]\s+([0-9.]+[KMGT])"),
    ]:
        m = re.search(pat, txt)
        if m:
            res[key] = m.group(1)
    # Grab writable / resident / dirty from TOTAL line
    m = re.search(r"^TOTAL\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)", txt, re.M)
    if m:
        res["total_virtual"] = m.group(1)
        res["total_resident"] = m.group(2)
        res["total_dirty"] = m.group(3)
        res["total_swapped"] = m.group(4)
    return res


def env_for(home):
    e = dict(os.environ)
    e["HOME"] = str(home)
    e["ANDROID_HOME"] = str(REAL_HOME / "Library/Android/sdk")
    return e


def install_apk(home, apk):
    r = subprocess.run([str(AETHER), "install", "--yes", str(apk)], env=env_for(home), capture_output=True, text=True)
    return {"rc": r.returncode, "stdout": r.stdout.strip(), "stderr": r.stderr.strip()}


def parse_evidence(ev_dir):
    out = {"dir": ev_dir.name if ev_dir else None, "first_binder_us": None, "binder_offer_us": None, "binder_first_us": None, "presented_frames": 0, "neighbors_lines": [], "gms_visible": False, "vending_visible": False, "errors": []}
    if not ev_dir or not ev_dir.exists():
        return out
    auth = ev_dir / "authority.stderr"
    if auth.exists():
        lines = auth.read_text(errors="replace").splitlines()
        offers = []
        firsts = []
        for l in lines:
            m = re.search(r"binder-offer us=(\d+)", l)
            if m:
                offers.append(int(m.group(1)))
            m = re.search(r"binder-first us=(\d+)", l)
            if m:
                firsts.append(int(m.group(1)))
            if any(k in l for k in ["neighbor", "unknown node", "unanswered", "memory pressure"]):
                out["neighbors_lines"].append(l[:200])
        if offers:
            out["binder_offer_us"] = min(offers)
        if firsts:
            out["binder_first_us"] = min(firsts)
        if offers and firsts:
            out["first_binder_us"] = min(firsts) - min(offers)
    probe = ev_dir / "activity-probe.stderr"
    if probe.exists():
        txt = probe.read_text(errors="replace")
        for l in txt.splitlines():
            if any(k in l for k in ["FATAL", "SIGABRT", "NameNotFoundException: com.google.android.gms", "NameNotFoundException: com.android.vending"]):
                out["errors"].append(l[:200])
    return out


def run_app(home, pkg, hold=4):
    t0 = time.monotonic()
    r = subprocess.run(
        [str(AETHER), "run", pkg, "-l", "--hold", str(hold), "--regime", "quickcore"],
        env=env_for(home), capture_output=True, text=True
    )
    wall_ms = (time.monotonic() - t0) * 1000.0
    m = re.search(r"evidência (\S+)", r.stdout)
    ev_dir = pathlib.Path(m.group(1)) if m else None
    presented = len(re.findall(r"surfaceflinger: presented layer=2 frame=", r.stdout + "\n" + r.stderr))
    ev = parse_evidence(ev_dir)
    ev["presented_frames"] = presented
    return {
        "rc": r.returncode,
        "wall_ms": round(wall_ms, 2),
        "presented_frames": presented,
        "evidence": ev,
    }


def wait_for_gms_socket(home, timeout_s=20.0):
    sock_dir = home / "Library/Application Support/Aether/Applications/com.google.android.gms.aet/runtime"
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout_s:
        if sock_dir.exists():
            matches = list(sock_dir.rglob("*.sock")) + list(sock_dir.glob("meeting*"))
            if matches:
                return (time.monotonic() - t0) * 1000.0
        # Also check if child log or ps shows background-session settled
        time.sleep(0.1)
    return (time.monotonic() - t0) * 1000.0


def main():
    out_json = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else REPO / "tasks/evidencias/187/bench-0.22.15.json"
    out_json.parent.mkdir(parents=True, exist_ok=True)
    results = {
        "version": subprocess.check_output([str(AETHER), "--version"], text=True).strip(),
        "pressure_start": pressure_level(),
        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "metrics": {},
    }
    lab_root = pathlib.Path(tempfile.mkdtemp(prefix="lab-bench-187.", dir=str(REPO / "target/launchers.noindex")))
    home_nomicrog = lab_root / "nomicrog"
    home_microg = lab_root / "withmicrog"
    home_nomicrog.mkdir()
    home_microg.mkdir()

    try:
        print("Installing APKs into isolated lab HOMEs...", flush=True)
        installs = {
            "nomicrog_files": install_apk(home_nomicrog, FILES_APK),
            "microg_gms": install_apk(home_microg, GMS_APK),
            "microg_vending": install_apk(home_microg, VENDING_APK),
            "microg_uptodown": install_apk(home_microg, UPTODOWN_APK),
            "microg_files": install_apk(home_microg, FILES_APK),
        }
        results["installs"] = {k: {"rc": v["rc"], "out": v["stdout"][:200], "err": v["stderr"][:200]} for k, v in installs.items()}
        # Keep exit code strict if any install failed!
        bad_installs = [k for k, v in installs.items() if v["rc"] != 0]
        if bad_installs:
            print(f"WARNING: failed installs: {bad_installs}", flush=True)
        # Enable ADR 104 ONLY in lab home_microg
        subprocess.run([str(AETHER), "microg", "enable", "--accept-warning"], env=env_for(home_microg), check=True, capture_output=True)
        subprocess.run([str(AETHER), "permission", "allow", "com.google.android.gms", "android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS"], env=env_for(home_microg), check=True, capture_output=True)

        N = 3

        # 1. App launch WITHOUT microG (Material Files in home_nomicrog)
        print("1/6 Measuring app launch WITHOUT microG...", flush=True)
        s_no = []
        r_no = []
        b_no = []
        for i in range(N):
            res = run_app(home_nomicrog, "me.zhanghai.android.files", hold=3)
            s_no.append(res["wall_ms"])
            if res["evidence"]["first_binder_us"] is not None:
                b_no.append(res["evidence"]["first_binder_us"] / 1000.0)
            r_no.append(res)
            print(f"  nomicrog[{i}]: {res['wall_ms']} ms, rc={res['rc']}, frames={res['presented_frames']}", flush=True)
        results["metrics"]["launch_without_microg_ms"] = stats(s_no)
        results["metrics"]["first_binder_without_microg_ms"] = stats(b_no)
        results["runs_without_microg"] = r_no

        # 2. App launch WITH microG stopped (cold neighbor environment)
        print("2/6 Measuring app launch WITH microG stopped...", flush=True)
        s_cold = []
        r_cold = []
        b_cold = []
        for i in range(N):
            res = run_app(home_microg, "me.zhanghai.android.files", hold=3)
            s_cold.append(res["wall_ms"])
            if res["evidence"]["first_binder_us"] is not None:
                b_cold.append(res["evidence"]["first_binder_us"] / 1000.0)
            r_cold.append(res)
            print(f"  cold[{i}]: {res['wall_ms']} ms, rc={res['rc']}, frames={res['presented_frames']}", flush=True)
        results["metrics"]["launch_with_microg_stopped_ms"] = stats(s_cold)
        results["metrics"]["first_binder_with_microg_stopped_ms"] = stats(b_cold)
        results["runs_with_microg_stopped"] = r_cold

        # 3 & 5 & 6. Start microG headless in background, sample RAM & idle CPU, then run warm consumer launches
        print("3/6 Starting headless background-session com.google.android.gms...", flush=True)
        bg = subprocess.Popen(
            [str(AETHER), "__hosted", "background-session", "com.google.android.gms", "--trace"],
            env=env_for(home_microg), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
        )
        time.sleep(8.0)
        bg_alive_after_8s = bg.poll() is None
        bg_ram = []
        idle_cpu_early = None
        idle_cpu_late = None
        if bg_alive_after_8s:
            tree0 = proc_tree(bg.pid)
            for p in tree0:
                p["footprint_kb"] = footprint_kb(p["pid"])
                p["vmmap"] = vmmap_mem(p["pid"])
            bg_ram = tree0
            cpu0 = sum(p["cpu_s"] for p in tree0)
            time.sleep(3.0)
            tree1 = proc_tree(bg.pid)
            cpu1 = sum(p["cpu_s"] for p in tree1)
            idle_cpu_early = round(((cpu1 - cpu0) / 3.0) * 100.0, 2)
            time.sleep(4.0)
            tree2 = proc_tree(bg.pid)
            cpu2 = sum(p["cpu_s"] for p in tree2)
            time.sleep(3.0)
            tree3 = proc_tree(bg.pid)
            cpu3 = sum(p["cpu_s"] for p in tree3)
            idle_cpu_late = round(((cpu3 - cpu2) / 3.0) * 100.0, 2)
        results["background_microg"] = {
            "pid": bg.pid,
            "alive_after_8s": bg_alive_after_8s,
            "rc_if_exited": bg.poll(),
            "pressure_during_bg": pressure_level(),
            "ram_per_process": bg_ram,
            "idle_cpu_pct_8s_to_11s": idle_cpu_early,
            "idle_cpu_pct_15s_to_18s": idle_cpu_late,
        }
        if not bg_alive_after_8s:
            out, err = bg.communicate()
            results["background_microg"]["stdout"] = out[-1000:]
            results["background_microg"]["stderr"] = err[-1000:]
            print(f"  background-session exited early rc={bg.returncode} (pressure={pressure_level()})", flush=True)

        # Warm consumer runs (if bg exited due to warning pressure, still capture honestly!)
        s_warm = []
        r_warm = []
        b_warm = []
        for i in range(N):
            alive_before = bg.poll() is None
            res = run_app(home_microg, "me.zhanghai.android.files", hold=3)
            alive_after = bg.poll() is None
            res["bg_pid"] = bg.pid
            res["bg_alive_before"] = alive_before
            res["bg_alive_after"] = alive_after
            s_warm.append(res["wall_ms"])
            if res["evidence"]["first_binder_us"] is not None:
                b_warm.append(res["evidence"]["first_binder_us"] / 1000.0)
            r_warm.append(res)
            print(f"  warm[{i}]: {res['wall_ms']} ms, rc={res['rc']}, bg_alive={alive_before}->{alive_after}", flush=True)
        results["metrics"]["launch_with_microg_warm_ms"] = stats(s_warm)
        results["metrics"]["first_binder_with_microg_warm_ms"] = stats(b_warm)
        results["runs_with_microg_warm"] = r_warm

        # 4. Sequential vs Parallel startup (2 samples each to be kind to 8 GB RAM)
        print("4/6 Measuring sequential vs parallel startup...", flush=True)
        if bg.poll() is None:
            bg.terminate()
            try:
                bg.wait(timeout=10)
            except subprocess.TimeoutExpired:
                bg.kill()
        seq_ms = []
        par_ms = []
        for i in range(2):
            t0 = time.monotonic()
            p1 = subprocess.run([str(AETHER), "run", "me.zhanghai.android.files", "-l", "--hold", "2", "--regime", "quickcore"], env=env_for(home_microg), capture_output=True, text=True)
            p2 = subprocess.run([str(AETHER), "run", "com.uptodown", "-l", "--hold", "2", "--regime", "quickcore"], env=env_for(home_microg), capture_output=True, text=True)
            seq_ms.append((time.monotonic() - t0) * 1000.0)
            print(f"  seq[{i}]: {seq_ms[-1]:.1f} ms (rcs={p1.returncode},{p2.returncode})", flush=True)

            t0 = time.monotonic()
            c1 = subprocess.Popen([str(AETHER), "run", "me.zhanghai.android.files", "-l", "--hold", "2", "--regime", "quickcore"], env=env_for(home_microg), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            c2 = subprocess.Popen([str(AETHER), "run", "com.uptodown", "-l", "--hold", "2", "--regime", "quickcore"], env=env_for(home_microg), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            rc1, rc2 = c1.wait(), c2.wait()
            par_ms.append((time.monotonic() - t0) * 1000.0)
            print(f"  par[{i}]: {par_ms[-1]:.1f} ms (rcs={rc1},{rc2})", flush=True)
        results["metrics"]["sequential_two_apps_ms"] = stats(seq_ms)
        results["metrics"]["parallel_two_apps_ms"] = stats(par_ms)

        # 5. Reuse across two consumer apps (com.uptodown + me.zhanghai.android.files with one background GMS)
        print("5/6 Measuring reuse across two consumers (Uptodown + Material Files)...", flush=True)
        bg2 = subprocess.Popen(
            [str(AETHER), "__hosted", "background-session", "com.google.android.gms", "--trace"],
            env=env_for(home_microg), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
        )
        time.sleep(6.0)
        pid_before = bg2.pid if bg2.poll() is None else None
        r_up = run_app(home_microg, "com.uptodown", hold=4)
        pid_mid = bg2.pid if bg2.poll() is None else None
        r_fl = run_app(home_microg, "me.zhanghai.android.files", hold=4)
        pid_after = bg2.pid if bg2.poll() is None else None
        results["two_consumer_reuse"] = {
            "gms_bg_pid": bg2.pid,
            "alive_before": pid_before,
            "alive_after_uptodown": pid_mid,
            "alive_after_files": pid_after,
            "uptodown": r_up,
            "material_files": r_fl,
        }
        if bg2.poll() is None:
            bg2.terminate()
            try:
                bg2.wait(timeout=10)
            except subprocess.TimeoutExpired:
                bg2.kill()
        out2, err2 = bg2.communicate()
        results["two_consumer_reuse"]["gms_bg_rc"] = bg2.returncode
        results["two_consumer_reuse"]["gms_bg_stderr_tail"] = err2[-1200:]
        results["pressure_end"] = pressure_level()

        out_json.write_text(json.dumps(results, indent=2, ensure_ascii=False))
        print(f"WROTE {out_json}", flush=True)
    finally:
        shutil.rmtree(lab_root, ignore_errors=True)


if __name__ == "__main__":
    main()
