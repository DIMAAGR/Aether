#!/usr/bin/env python3
"""Reproduce the AET-103 publication benchmark on macOS and Android 15/16 KiB."""

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import plistlib
import random
import shutil
import statistics
import subprocess
import sys
import tempfile

from code_publication import build_carrier, sign

ROOT = Path(__file__).resolve().parents[3]
SOURCE = Path(__file__).with_name("publication_benchmark_android.c")
MACHO_SOURCE = Path(__file__).with_name("code_publication.c")
SIZES = (16 << 10, 64 << 10, 256 << 10, 1 << 20, 4 << 20, 16 << 20, 64 << 20)
THREADS = (1, 2, 4, 8)
PAGE = 16 << 10
REMOTE = "/data/local/tmp/aet103-publication"
ALLOW_JIT = "com.apple.security.cs.allow-jit"
ALLOW_UNSIGNED = "com.apple.security.cs.allow-unsigned-executable-memory"


def command(*args, check=True, timeout=120, env=None):
    result = subprocess.run(args, check=False, capture_output=True, text=True,
                            timeout=timeout, env=env)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} returned {result.returncode}:\n{result.stderr}")
    return result


def code_image(size, path):
    nop = (0xD503201F).to_bytes(4, "little")
    mov42 = (0x52800540).to_bytes(4, "little")
    ret = (0xD65F03C0).to_bytes(4, "little")
    page = bytearray(nop * (PAGE // 4))
    page[:8] = mov42 + ret
    data = bytes(page) * (size // PAGE)
    path.write_bytes(data)
    return hashlib.sha256(data).hexdigest()


def parse_rows(text, source):
    rows = []
    for line in text.splitlines():
        if not line.startswith("aet103\t") or "\tmeta\t" in line:
            continue
        fields = line.split("\t")
        if source == "rust":
            _, strategy, size, mode, operation, threads, round_, elapsed, checksum, user, system = fields
            rss = private = "0"
            footprint = "0"
        elif source == "macho":
            (_, strategy, size, mode, operation, threads, round_, elapsed, checksum,
             user, system, rss, private, footprint) = fields
        else:
            (_, strategy, size, mode, operation, threads, round_, elapsed, checksum,
             user, system, rss, private) = fields
            footprint = "0"
        rows.append({
            "strategy": strategy,
            "size_bytes": int(size),
            "mode": mode,
            "operation": operation,
            "threads": int(threads),
            "round": int(round_),
            "temperature": "cold" if int(round_) == 0 else "warm",
            "elapsed_ns": int(elapsed),
            "checksum": int(checksum),
            "calls": (int(checksum) // 42
                      if operation in ("steady_calls", "threaded_calls") else 0),
            "cpu_user_us": int(user),
            "cpu_system_us": int(system),
            "rss_kb": int(rss),
            "private_kb": int(private),
            "footprint_kb": int(footprint),
        })
    return rows


def build_macho_runner():
    output = ROOT / "target/bench/aet-103/publication-benchmark-macos"
    output.parent.mkdir(parents=True, exist_ok=True)
    command("xcrun", "clang", "-O2", "-Wall", "-Wextra", "-Werror",
            "-o", str(output), str(MACHO_SOURCE), timeout=180)
    return output


def macho_samples(runner, image, size, directory):
    profile_dir = directory / "macho-signed"
    profile_dir.mkdir(parents=True)
    page_image = profile_dir / "code-page.bin"
    page_image.write_bytes(image.read_bytes()[:PAGE])
    carrier = build_carrier(profile_dir, page_image, pages=size // PAGE)
    executable = profile_dir / "publication-benchmark"
    shutil.copy2(runner, executable)
    sign(executable, f"dev.aether.aet103.macho.{size}")
    result = command(str(executable), "bench-aet103-carrier", str(page_image), "0",
                     str(carrier), timeout=900)
    return parse_rows(result.stdout, "macho"), {
        "carrier_sha256": hashlib.sha256(carrier.read_bytes()).hexdigest(),
        "page_sha256": hashlib.sha256(page_image.read_bytes()).hexdigest(),
        "profile": "ad hoc signed Mach-O carrier and runner; no Hardened Runtime",
        "carrier_bytes": carrier.stat().st_size,
    }


def percentile(values, percentile):
    ordered = sorted(values)
    return ordered[max(0, math.ceil(percentile * len(ordered)) - 1)]


def summarize(rows):
    groups = {}
    for row in rows:
        key = (row["strategy"], row["size_bytes"], row["mode"],
               row["operation"], row["threads"], row["temperature"])
        groups.setdefault(key, []).append(row)
    summaries = []
    for key, samples in sorted(groups.items()):
        values = [sample["elapsed_ns"] for sample in samples]
        median = statistics.median(values)
        summary = {
            "strategy": key[0],
            "size_bytes": key[1],
            "mode": key[2],
            "operation": key[3],
            "threads": key[4],
            "temperature": key[5],
            "n": len(values),
            "min_ns": min(values),
            "p50_ns": median,
            "p95_ns": percentile(values, 0.95),
            "max_ns": max(values),
            "mad_ns": statistics.median(abs(value - median) for value in values),
            "p95_minus_p05_ns": percentile(values, 0.95) - percentile(values, 0.05),
            "checksums": sorted({sample["checksum"] for sample in samples}),
            "calls_per_sample": samples[0]["calls"],
            "rss_kb_max": max(sample["rss_kb"] for sample in samples),
            "private_kb_max": max(sample["private_kb"] for sample in samples),
        }
        if key[3] in ("steady_calls", "threaded_calls"):
            per_call = [sample["elapsed_ns"] / sample["calls"] for sample in samples]
            per_call_median = statistics.median(per_call)
            summary["per_call_ns"] = {
                "min": min(per_call),
                "p50": per_call_median,
                "p95": percentile(per_call, 0.95),
                "max": max(per_call),
                "mad": statistics.median(
                    abs(value - per_call_median) for value in per_call
                ),
            }
        if key[3] == "process_cpu":
            for name in ("cpu_user_us", "cpu_system_us"):
                measurements = [sample[name] for sample in samples]
                measurement_median = statistics.median(measurements)
                summary[name] = {
                    "min": min(measurements),
                    "p50": measurement_median,
                    "p95": percentile(measurements, 0.95),
                    "max": max(measurements),
                    "mad": statistics.median(
                        abs(value - measurement_median) for value in measurements
                    ),
                }
        if any(sample["rss_kb"] for sample in samples):
            for name in ("rss_kb", "private_kb"):
                measurements = [sample[name] for sample in samples]
                measurement_median = statistics.median(measurements)
                summary[name] = {
                    "min": min(measurements),
                    "p50": measurement_median,
                    "p95": percentile(measurements, 0.95),
                    "max": max(measurements),
                }
        if key[3] == "phys_footprint_delta":
            measurements = [sample["footprint_kb"] for sample in samples]
            measurement_median = statistics.median(measurements)
            summary["phys_footprint_delta_kb"] = {
                "min": min(measurements),
                "p50": measurement_median,
                "p95": percentile(measurements, 0.95),
                "max": max(measurements),
                "mad": statistics.median(
                    abs(value - measurement_median) for value in measurements
                ),
            }
        summaries.append(summary)
    return summaries


def bootstrap_difference(left, right, seed):
    rng = random.Random(seed)
    samples = 10_000
    differences = []
    for _ in range(samples):
        left_median = statistics.median(rng.choices(left, k=len(left)))
        right_median = statistics.median(rng.choices(right, k=len(right)))
        differences.append(left_median - right_median)
    low = percentile(differences, 0.025)
    high = percentile(differences, 0.975)
    return {
        "difference_of_medians_ns": statistics.median(left) - statistics.median(right),
        "ci95_ns": [low, high],
        "direction": "right_faster" if low > 0 else "left_faster" if high < 0 else "inconclusive",
        "resamples": samples,
        "multiple_comparison_correction": False,
    }


def comparisons(rows):
    groups = {}
    for row in rows:
        if row["temperature"] != "warm":
            continue
        key = (row["size_bytes"], row["mode"], row["operation"], row["threads"])
        groups.setdefault(key, {}).setdefault(row["strategy"], []).append(row)
    results = []
    for key, strategies in sorted(groups.items()):
        if key[2] not in (
            "publish_pipeline", "publish_pipeline_total", "first_exec", "steady_calls",
            "threaded_calls",
        ):
            continue
        if "android-linux-bionic" not in strategies:
            continue
        seed = sum(
            value if isinstance(value, int) else sum(map(ord, value))
            for value in key
        )
        android = strategies["android-linux-bionic"]
        targets = ("aether-copy-rw-rx", "aether-map-jit")
        if key[2] in ("first_exec", "steady_calls", "threaded_calls"):
            targets += ("macho-signed",)
        for strategy in targets:
            if strategy not in strategies:
                continue
            candidate = strategies[strategy]
            cost = lambda sample: (
                sample["elapsed_ns"] / sample["calls"]
                if key[2] in ("steady_calls", "threaded_calls")
                else sample["elapsed_ns"]
            )
            android_costs = [cost(sample) for sample in android]
            candidate_costs = [cost(sample) for sample in candidate]
            results.append({
                "size_bytes": key[0],
                "mode": key[1],
                "operation": key[2],
                "threads": key[3],
                "candidate_strategy": strategy,
                "candidate_over_android_speedup": (
                    statistics.median(android_costs) / statistics.median(candidate_costs)
                    if statistics.median(candidate_costs) else None
                ),
                "android_minus_candidate": bootstrap_difference(
                    android_costs, candidate_costs, seed),
                "unit": "ns_per_call"
                if key[2] in ("steady_calls", "threaded_calls") else "ns",
                "interpretation": (
                    "descriptive only; Android runs in the HVF emulator and Mac runs natively; "
                    "bootstrap CI is exploratory, uncorrected, and does not imply bare-metal Android performance"
                ),
            })
        if key[2] in ("first_exec", "steady_calls", "threaded_calls") and "macho-signed" in strategies:
            macho_costs = [cost(sample) for sample in strategies["macho-signed"]]
            for strategy in ("aether-copy-rw-rx", "aether-map-jit"):
                if strategy not in strategies:
                    continue
                candidate_costs = [cost(sample) for sample in strategies[strategy]]
                results.append({
                    "size_bytes": key[0],
                    "mode": key[1],
                    "operation": key[2],
                    "threads": key[3],
                    "candidate_strategy": strategy,
                    "reference_strategy": "macho-signed",
                    "candidate_over_macho_speedup": (
                        statistics.median(macho_costs) /
                        statistics.median(candidate_costs)
                        if statistics.median(candidate_costs) else None
                    ),
                    "macho_minus_candidate": bootstrap_difference(
                        macho_costs, candidate_costs, seed + sum(map(ord, strategy)) + 2),
                    "unit": "ns_per_call"
                    if key[2] in ("steady_calls", "threaded_calls") else "ns",
                    "interpretation": (
                        "same Mac; static signed Mach-O mapping is not equivalent to dynamic publication; "
                        "execution comparison is exploratory and has no multiple-comparison correction"
                    ),
                })
        if "aether-copy-rw-rx" in strategies and "aether-map-jit" in strategies:
            copy = [cost(sample) for sample in strategies["aether-copy-rw-rx"]]
            jit = [cost(sample) for sample in strategies["aether-map-jit"]]
            results.append({
                "size_bytes": key[0],
                "mode": key[1],
                "operation": key[2],
                "threads": key[3],
                "comparison": "aether-copy-rw-rx vs aether-map-jit",
                "copy_over_jit_speedup": statistics.median(jit) / statistics.median(copy)
                if statistics.median(copy) else None,
                "copy_minus_jit": bootstrap_difference(copy, jit, seed + 1),
                "interpretation": "same Mac and Reservation API; exploratory CI, no multiple-comparison correction",
            })
    return results


def rust_test_binary(features, target_dir):
    build = ["cargo", "test", "--locked", "--release", "--lib", "--no-run",
             "--message-format=json"]
    if features:
        build += ["--features", ",".join(features)]
    if target_dir != ROOT / "target":
        build += ["--target-dir", str(target_dir)]
    result = command(*build, timeout=900)
    for line in result.stdout.splitlines():
        try:
            item = json.loads(line)
        except json.JSONDecodeError:
            continue
        executable = item.get("executable")
        if executable and item.get("target", {}).get("kind") == ["lib"]:
            return Path(executable)
    raise RuntimeError("cargo não reportou o executável dos testes unitários")


def sign_test_binary(source, directory, name, entitlement):
    executable = directory / name
    shutil.copy2(source, executable)
    entitlement_file = directory / f"{name}.entitlements"
    entitlement_file.write_bytes(plistlib.dumps({entitlement: True}))
    command("codesign", "--force", "--sign", "-", "--options", "runtime",
            "--entitlements", str(entitlement_file), str(executable))
    command("codesign", "--verify", "--strict", str(executable))
    signature = command("codesign", "--display", "--verbose=2", "--xml",
                        "--entitlements", "-", str(executable))
    entitlements = plistlib.loads(signature.stdout.encode()) if signature.stdout else {}
    if entitlements != {entitlement: True} or "runtime" not in signature.stderr:
        raise RuntimeError(f"assinatura/entitlements inesperados em {executable}")
    return executable, {
        "entitlements": sorted(entitlements),
        "codesign_flags": next(
            (line.split("flags=", 1)[1].split()[0] for line in signature.stderr.splitlines()
             if "flags=" in line),
            "?",
        ),
    }


def build_android_runner(ndk):
    clang = ndk / "toolchains/llvm/prebuilt/darwin-x86_64/bin/clang"
    output = ROOT / "target/bench/aet-103/publication-benchmark-android"
    output.parent.mkdir(parents=True, exist_ok=True)
    command(str(clang), "--target=aarch64-linux-android35", "-std=c11", "-O2",
            "-Wall", "-Wextra", "-Werror", "-pthread",
            "-Wl,-z,max-page-size=16384", "-o", str(output), str(SOURCE), timeout=180)
    return output


def android_serial():
    devices = command("adb", "devices", "-l").stdout.splitlines()[1:]
    connected = [
        fields[0] for line in devices
        if len(fields := line.split()) >= 2 and fields[1] == "device"
    ]
    if len(connected) != 1:
        raise RuntimeError(f"esperado um único Android conectado, encontrados: {connected}")
    return connected[0]


def rust_samples(binary, size, image, mode):
    environment = os.environ.copy()
    environment["AET103_SIZE"] = str(size)
    environment["AET103_MODE"] = mode
    environment["AET103_CODE_IMAGE"] = str(image)
    result = command(str(binary), "aet_103_publication_benchmark",
                     "--ignored", "--nocapture", timeout=900, env=environment)
    return parse_rows(result.stdout, "rust")


def android_samples(serial, image, mode):
    remote_image = f"{REMOTE}-{image.stat().st_size}.bin"
    command("adb", "-s", serial, "push", str(image), remote_image)
    result = command("adb", "-s", serial, "shell", REMOTE, remote_image, mode, timeout=900)
    return parse_rows(result.stdout, "android")


def system_snapshot(serial):
    run = lambda *args: command(*args, check=False, timeout=30).stdout.strip()
    try:
        pressure = run("memory_pressure", "-Q")
        swap = run("sysctl", "vm.swapusage")
        thermal = run("pmset", "-g", "therm")
        battery = run("pmset", "-g", "batt")
    except OSError:
        pressure = swap = thermal = battery = ""
    android = run("adb", "-s", serial, "shell",
                  "getprop ro.build.fingerprint; getprop ro.kernel.qemu; "
                  "getconf PAGE_SIZE; uname -a; cat /proc/meminfo | head -8")
    return {
        "timestamp_utc": command("date", "-u", "+%Y-%m-%dT%H:%M:%SZ").stdout.strip(),
        "host_uname": command("uname", "-srm").stdout.strip(),
        "macos_version": command("sw_vers", "-productVersion").stdout.strip(),
        "macos_build": command("sw_vers", "-buildVersion").stdout.strip(),
        "model": command("sysctl", "-n", "hw.model").stdout.strip(),
        "cpu": command("sysctl", "-n", "machdep.cpu.brand_string").stdout.strip(),
        "memory_pressure": pressure,
        "swap": swap,
        "thermal": thermal,
        "battery": battery.splitlines()[0] if battery else "",
        "android_guest": android,
        "android_avd": run("adb", "-s", serial, "emu", "avd", "name"),
    }


def avd_configuration(path):
    relevant = {
        "abi.type", "disk.dataPartition.size", "hw.cpu.arch", "hw.cpu.ncore",
        "hw.gpu.enabled", "hw.gpu.mode", "hw.ramSize", "image.sysdir.1",
        "tag.display", "tag.id",
    }
    if not path.is_file():
        return "unavailable"
    values = {}
    for line in path.read_text().splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            key, value = key.strip(), value.strip()
            if key in relevant:
                values[key] = value
    return values


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output-dir", type=Path,
                        default=ROOT / "tests/differential/resultados")
    parser.add_argument("--allow-dirty", action="store_true")
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        raise SystemExit("AET-103 requer macOS ARM64 nativo")
    status = command("git", "status", "--porcelain").stdout.strip()
    if status and not args.allow_dirty:
        raise SystemExit("worktree modificado; use --allow-dirty para registrar a revisão")
    ndk_root = Path(os.environ.get(
        "ANDROID_NDK_HOME",
        Path.home() / "Library/Android/sdk/ndk/28.2.13676358"))
    sdk_root = Path(os.environ.get(
        "ANDROID_SDK_ROOT", Path.home() / "Library/Android/sdk"))
    emulator_binary = sdk_root / "emulator/emulator"
    if not emulator_binary.is_file():
        raise SystemExit(f"executável do emulador não encontrado: {emulator_binary}")
    emulator_version = command(str(emulator_binary), "-version", check=False)
    if emulator_version.returncode:
        raise RuntimeError(f"falha ao consultar versão do emulador: {emulator_version.stderr}")
    ndk_revision = (ndk_root / "source.properties").read_text()
    if "Pkg.Revision = 28.2.13676358" not in ndk_revision:
        raise SystemExit(f"esperado NDK r28c em {ndk_root}")
    serial = android_serial()
    if command("adb", "-s", serial, "shell", "getconf PAGE_SIZE").stdout.strip() != str(PAGE):
        raise SystemExit("Android não está configurado com páginas de 16 KiB")
    fingerprint = command("adb", "-s", serial, "shell",
                          "getprop ro.build.fingerprint").stdout.strip()
    if "android15" not in fingerprint and ":15/" not in fingerprint:
        raise SystemExit(f"esperado Android 15 de referência, observado {fingerprint}")

    default_binary = rust_test_binary(
        ["aet-103-benchmark"], ROOT / "target")
    jit_binary = rust_test_binary(
        ["aet-103-benchmark", "jit-publication"], ROOT / "target/aet-103-map-jit")
    android_binary = build_android_runner(ndk_root)
    macho_runner = build_macho_runner()
    command("adb", "-s", serial, "push", str(android_binary), REMOTE)
    command("adb", "-s", serial, "shell", "chmod", "755", REMOTE)
    args.output_dir.mkdir(parents=True, exist_ok=True)

    raw_rows = []
    image_hashes = {}
    macho_artifacts = {}
    execution_order = {}
    environment_before = system_snapshot(serial)
    with tempfile.TemporaryDirectory(prefix="aet103-publication-") as temp:
        temp_dir = Path(temp)
        signed_dir = temp_dir / "signed"
        signed_dir.mkdir()
        copy_binary, copy_signature = sign_test_binary(
            default_binary, signed_dir, "aether-copy", ALLOW_UNSIGNED)
        map_jit_binary, map_jit_signature = sign_test_binary(
            jit_binary, signed_dir, "aether-map-jit", ALLOW_JIT)
        schedule = list(SIZES)
        random.Random(103).shuffle(schedule)
        for size in schedule:
            image = temp_dir / f"code-{size}.bin"
            image_hashes[str(size)] = code_image(size, image)

            runs = [
                ("android-linux-bionic:batch",
                 lambda: android_samples(serial, image, "batch")),
                ("aether-copy-rw-rx:batch",
                 lambda: rust_samples(copy_binary, size, image, "batch")),
                ("aether-map-jit:batch",
                 lambda: rust_samples(map_jit_binary, size, image, "batch")),
            ]
            if size <= 256 * 1024:
                runs.append((
                    "android-linux-bionic:individual_page_calls",
                    lambda: android_samples(serial, image, "individual_page_calls"),
                ))
                runs.extend((
                    ("aether-copy-rw-rx:individual_page_calls",
                     lambda: rust_samples(
                         copy_binary, size, image, "individual_page_calls")),
                    ("aether-map-jit:individual_page_calls",
                     lambda: rust_samples(
                         map_jit_binary, size, image, "individual_page_calls")),
                ))
            macho_dir = temp_dir / f"macho-{size}"
            runs.append((
                "macho-signed",
                lambda: macho_samples(macho_runner, image, size, macho_dir),
            ))
            random.Random(103 + size).shuffle(runs)
            execution_order[str(size)] = [name for name, _ in runs]
            for name, run in runs:
                result = run()
                if name == "macho-signed":
                    macho_rows, macho_artifacts[str(size)] = result
                    raw_rows.extend(macho_rows)
                else:
                    raw_rows.extend(result)
    environment_after = system_snapshot(serial)
    for row in raw_rows:
        if row["round"] >= 31 or row["round"] < 0:
            raise RuntimeError(f"round id inválido: {row}")
    summary = summarize(raw_rows)
    if not raw_rows:
        raise RuntimeError("nenhuma amostra foi coletada")
    for item in summary:
        expected = 1 if item["temperature"] == "cold" else 30
        if item["n"] != expected:
            raise RuntimeError(f"amostras insuficientes: {item}")
    expected_strategies = {
        "android-linux-bionic", "aether-copy-rw-rx", "aether-map-jit", "macho-signed"
    }
    if {row["strategy"] for row in raw_rows} != expected_strategies:
        raise RuntimeError("cobertura incompleta de mecanismos")
    for row in raw_rows:
        pages = row["size_bytes"] // PAGE
        expected_checksum = {
            "first_exec": 42 * pages,
            "steady_calls": 42 * 2_000_000,
            "threaded_calls": 42 * 250_000 * row["threads"],
        }.get(row["operation"])
        if expected_checksum is not None and row["checksum"] != expected_checksum:
            raise RuntimeError(f"checksum agregado inválido: {row}")
    for strategy in expected_strategies:
        for size in SIZES:
            group = [
                row for row in raw_rows
                if row["strategy"] == strategy and row["size_bytes"] == size
                and row["mode"] == "batch"
            ]
            if not group or {row["round"] for row in group} != set(range(31)):
                raise RuntimeError(f"cobertura incompleta: {strategy}, {size}")
    for size in SIZES[:3]:
        for strategy in ("android-linux-bionic", "aether-copy-rw-rx", "aether-map-jit"):
            group = [
                row for row in raw_rows
                if row["strategy"] == strategy and row["size_bytes"] == size
                and row["mode"] == "individual_page_calls"
            ]
            if not group or {row["round"] for row in group} != set(range(31)):
                raise RuntimeError(f"cobertura individual incompleta: {strategy}, {size}")
    avd_config = Path.home() / ".android/avd/Aether_API35_16K.avd/config.ini"
    metadata = {
        "task": "AET-103",
        "revision": command("git", "rev-parse", "HEAD").stdout.strip(),
        "branch": command("git", "branch", "--show-current").stdout.strip(),
        "worktree_dirty_during_measurement": bool(status),
        "host": system_snapshot(serial),
        "environment_before": environment_before,
        "environment_after": environment_after,
        "android_serial": serial,
        "android_fingerprint": fingerprint,
        "android_page_size": PAGE,
        "android_is_emulator": "true",
        "android_guest_execution_is_bare_metal": False,
        "art_source": {
            "tag": "android-15.0.0_r1",
            "commit": "bebbc3cc49f2d9d5420197df0a336fbc3fcbea40",
            "runtime_jit_activated": False,
        },
        "toolchain": {
            "rustc": command("rustc", "--version").stdout.strip(),
            "clang": command("xcrun", "clang", "--version").stdout.splitlines()[0],
            "ndk_revision": "28.2.13676358",
            "android_flags": ["-O2", "-Wall", "-Wextra", "-Werror",
                             "-pthread", "-Wl,-z,max-page-size=16384"],
            "rust_profile": "release; Cargo.toml profile settings",
            "rounds_per_scenario": 31,
            "steady_calls": 2_000_000,
            "thread_calls_per_thread": 250_000,
        },
        "methodology": {
            "mechanism_order_seed": 103,
            "execution_order_by_size": execution_order,
            "cold_sample": "round 0 is the first sample in a fresh benchmark process with a new mapping; not a cold machine/cache state",
            "warm_samples": "rounds 1-30",
        },
        "emulator": {
            "avd_name": "Aether_API35_16K",
            "config": avd_configuration(avd_config),
            "version": (emulator_version.stdout + emulator_version.stderr).strip(),
        },
        "fixture": {
            "description": "one AArch64 page-return function (mov w0,#42; ret) per 16 KiB page; padding is NOP",
            "code_sha256_by_size": image_hashes,
            "macho_carriers_by_size": macho_artifacts,
            "android_runner_sha256": hashlib.sha256(android_binary.read_bytes()).hexdigest(),
            "android_runner_source_sha256": hashlib.sha256(SOURCE.read_bytes()).hexdigest(),
            "macho_runner_sha256": hashlib.sha256(macho_runner.read_bytes()).hexdigest(),
            "macho_runner_source_sha256": hashlib.sha256(MACHO_SOURCE.read_bytes()).hexdigest(),
            "harness_source_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            "aether_benchmark_source_sha256": hashlib.sha256(
                (ROOT / "src/platforms/macos/memory/publication_benchmark.rs").read_bytes()
            ).hexdigest(),
            "aether_copy_test_binary_sha256": hashlib.sha256(default_binary.read_bytes()).hexdigest(),
            "aether_map_jit_test_binary_sha256": hashlib.sha256(jit_binary.read_bytes()).hexdigest(),
            "temporary_signing_profiles": {
                "aether_copy_rw_rx": copy_signature,
                "aether_map_jit": map_jit_signature,
            },
            "expected_page_checksum": 42,
        },
        "scope": {
            "aether_measurement": "actual Reservation::new/load/release in unit-test-only benchmark",
            "android_measurement": "Linux/Bionic mmap, mprotect, cache maintenance and execution in controlled native fixture",
            "mach_o": "static signed Mach-O section mapped by the AET-092 host primitive; mapping/first execution are measured, code generation/copy/protection transitions are not applicable",
            "art_jit": "source inspected only; real ART JIT deliberately not activated",
            "rss_private": "Android smaps_rollup only; not compared with macOS process footprint",
        },
        "amostras": raw_rows,
        "resumo": summary,
        "comparacoes": comparisons(raw_rows),
    }
    output = args.output_dir / "aet-103-publication.json"
    output.write_text(json.dumps(metadata, indent=2) + "\n")
    tsv = args.output_dir / "aet-103-publication.tsv"
    columns = ("strategy", "size_bytes", "mode", "operation", "threads", "round",
               "temperature", "elapsed_ns", "checksum", "cpu_user_us", "cpu_system_us",
               "rss_kb", "private_kb", "footprint_kb")
    with tsv.open("w") as stream:
        stream.write("\t".join(columns) + "\n")
        for row in raw_rows:
            stream.write("\t".join(str(row[column]) for column in columns) + "\n")
    print(f"JSON: {output}")
    print(f"TSV bruto: {tsv}")
    print(f"Amostras: {len(raw_rows)}; grupos resumidos: {len(summary)}")


if __name__ == "__main__":
    main()
