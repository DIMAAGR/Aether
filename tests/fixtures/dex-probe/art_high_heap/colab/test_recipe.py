#!/usr/bin/env python3
"""Testes da receita Colab que rodam no Mac, sem Linux, Drive ou AOSP."""
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

COLAB = Path(__file__).resolve().parent
RECIPE = COLAB.parent
REPO = RECIPE.parents[3]
RELATIVE = RECIPE.relative_to(REPO)
sys.dont_write_bytecode = True
sys.path.insert(0, str(COLAB))
import identity  # noqa: E402
import metrics  # noqa: E402
import resources  # noqa: E402
import restore_check  # noqa: E402

GIB = resources.GIB
BASH32 = "/bin/bash"


def fake_host(root, cpus=8, total_gib=50, available_gib=48, cgroup=None, pigz=True):
    """Cria /proc e /sys/fs/cgroup mínimos. cgroup: arquivos do cgroup v2."""
    proc, group = Path(root, "proc"), Path(root, "cgroup")
    if proc.exists():
        return fake_host(tempfile.mkdtemp(dir=root), cpus, total_gib, available_gib, cgroup, pigz)
    (proc / "self").mkdir(parents=True)
    group.mkdir()
    (proc / "meminfo").write_text(
        f"MemTotal: {total_gib * 1024 ** 2} kB\nMemFree: 1 kB\n"
        f"MemAvailable: {available_gib * 1024 ** 2} kB\n")
    (proc / "self/cgroup").write_text("0::/colab\n")
    (group / "colab").mkdir()
    for name, value in (cgroup or {}).items():
        (group / "colab" / name).write_text(value)
    return resources.Host(str(proc), str(group), cpus=cpus,
                          which=lambda name: "/usr/bin/pigz" if pigz else None)


def shell_values(text):
    """Avalia a saída de resources.py em bash e devolve as variáveis."""
    script = text + 'for v in ${!AETHER_*}; do printf "%s=%s\\n" "$v" "${!v}"; done\n' \
        + 'printf "ARGS=%s\\n" "${AETHER_ARGS[*]-}"\n'
    output = subprocess.run([BASH32, "-c", script], capture_output=True, text=True, check=True)
    return dict(line.split("=", 1) for line in output.stdout.splitlines())


class Resources(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def run_main(self, argv, host=None, environ=None):
        host = host or fake_host(self.tmp.name)
        return shell_values(resources.main(argv, host=host, environ=environ or {}))

    def error(self, argv, host=None):
        with redirect_stderr(io.StringIO()) as stderr, self.assertRaises(SystemExit) as raised:
            resources.main(argv, host=host or fake_host(self.tmp.name), environ={})
        self.assertEqual(raised.exception.code, 2)
        return stderr.getvalue()

    def test_defaults_are_the_original_recipe(self):
        values = self.run_main(["build"])
        self.assertEqual((values["AETHER_JOBS"], values["AETHER_HIGHMEM_JOBS"],
                          values["AETHER_GO_PROCS"], values["AETHER_SYNC_JOBS"]),
                         ("2", "1", "2", "2"))
        self.assertEqual((values["AETHER_COMPRESSOR"], values["AETHER_COMPRESSION_JOBS"],
                          values["AETHER_COMPRESSION_LEVEL"]), ("gzip", "1", "1"))
        self.assertEqual(values["AETHER_WINDOW"], "90m")
        self.assertEqual(self.run_main(["sync"])["AETHER_WINDOW"], "2h")
        self.assertEqual(self.run_main(["graph"])["AETHER_WINDOW"], "")

    def test_legacy_window_variables(self):
        values = self.run_main(["build"], environ={"AETHER_BUILD_WINDOW": "3h"})
        self.assertEqual(values["AETHER_WINDOW"], "3h")
        config = json.loads(values["AETHER_CONFIG_JSON"])
        self.assertEqual(config["origem"]["window"], "env")
        values = self.run_main(["build", "--window", "45m"], environ={"AETHER_BUILD_WINDOW": "3h"})
        self.assertEqual(values["AETHER_WINDOW"], "45m")

    def test_explicit_example(self):
        values = self.run_main([
            "build", "--jobs", "8", "--ram", "45G", "--highmem-jobs", "4", "--go-procs", "8",
            "--compression", "pigz", "--compression-jobs", "8", "--window", "90m"])
        self.assertEqual([values[k] for k in ("AETHER_JOBS", "AETHER_HIGHMEM_JOBS",
                                              "AETHER_GO_PROCS", "AETHER_COMPRESSOR",
                                              "AETHER_COMPRESSION_JOBS", "AETHER_WINDOW")],
                         ["8", "4", "8", "pigz", "8", "90m"])
        config = json.loads(values["AETHER_CONFIG_JSON"])
        self.assertEqual(config["memoria"]["orcamento"], 45 * GIB)
        self.assertEqual(config["modo"], "manual")
        self.assertEqual(config["avisos"], [])

    def test_auto_new_runtime(self):
        values = self.run_main(["build", "--auto"])
        self.assertEqual([values[k] for k in ("AETHER_JOBS", "AETHER_HIGHMEM_JOBS",
                                              "AETHER_GO_PROCS", "AETHER_SYNC_JOBS",
                                              "AETHER_COMPRESSOR", "AETHER_COMPRESSION_JOBS")],
                         ["8", "4", "8", "8", "pigz", "8"])
        config = json.loads(values["AETHER_CONFIG_JSON"])
        self.assertEqual(config["memoria"]["reserva"], 5 * GIB)
        self.assertEqual(config["memoria"]["orcamento"], 43 * GIB)
        self.assertEqual(config["origem"]["jobs"], "auto")

    def test_auto_old_runtime(self):
        host = fake_host(self.tmp.name, cpus=2, total_gib=12, available_gib=11, pigz=False)
        values = self.run_main(["build", "--auto"], host=host)
        self.assertEqual([values[k] for k in ("AETHER_JOBS", "AETHER_HIGHMEM_JOBS",
                                              "AETHER_GO_PROCS", "AETHER_COMPRESSOR",
                                              "AETHER_COMPRESSION_JOBS")],
                         ["2", "1", "2", "gzip", "1"])

    def test_auto_respects_cgroup_and_cli(self):
        host = fake_host(self.tmp.name, cgroup={
            "cpu.max": "400000 100000\n", "memory.max": str(16 * GIB),
            "memory.current": str(4 * GIB), "memory.stat": f"inactive_file {GIB}\n"})
        values = self.run_main(["build", "--auto", "--highmem-jobs", "2"], host=host)
        config = json.loads(values["AETHER_CONFIG_JSON"])
        self.assertEqual(config["cpu"]["efetivas"], 4)
        self.assertEqual(config["memoria"]["total"], 16 * GIB)
        self.assertEqual(config["memoria"]["disponivel"], 13 * GIB)
        # Reserva de 2 GiB: orçamento de 11 GiB, 5 jobs pela RAM, 4 pela CPU.
        self.assertEqual(values["AETHER_JOBS"], "4")
        self.assertEqual(values["AETHER_HIGHMEM_JOBS"], "2")
        self.assertEqual(config["origem"]["highmem_jobs"], "cli")

    def test_auto_with_budget_and_reserve(self):
        values = self.run_main(["build", "--auto", "--ram", "8G"])
        self.assertEqual((values["AETHER_JOBS"], values["AETHER_HIGHMEM_JOBS"]), ("4", "1"))
        values = self.run_main(["build", "--auto", "--memory-reserve", "40G"])
        self.assertEqual(values["AETHER_JOBS"], "4")

    def test_undetected_host_keeps_defaults(self):
        host = resources.Host(os.path.join(self.tmp.name, "none"), os.path.join(self.tmp.name, "none"),
                              cpus=0, which=lambda _: None)
        host._cpus = None
        os_cpu_count = os.cpu_count
        os.cpu_count = lambda: None
        try:
            values = self.run_main(["build", "--auto"], host=host)
        finally:
            os.cpu_count = os_cpu_count
        self.assertEqual((values["AETHER_JOBS"], values["AETHER_HIGHMEM_JOBS"],
                          values["AETHER_COMPRESSOR"]), ("2", "1", "gzip"))
        config = json.loads(values["AETHER_CONFIG_JSON"])
        self.assertTrue(any("padrão conservador" in w for w in config["avisos"]))

    def test_pigz_fallback(self):
        host = fake_host(self.tmp.name, pigz=False)
        values = self.run_main(["save", "out", "--compression", "pigz", "--compression-jobs", "8"],
                               host=host)
        self.assertEqual((values["AETHER_COMPRESSOR"], values["AETHER_COMPRESSION_JOBS"]),
                         ("gzip", "1"))
        self.assertEqual(values["ARGS"], "out")
        config = json.loads(values["AETHER_CONFIG_JSON"])
        self.assertEqual(config["origem"]["compression"], "fallback")

    def test_validation(self):
        cases = [
            (["build", "--jobs", "0"], "--jobs"),
            (["build", "--jobs", "4", "--highmem-jobs", "5"], "highmem"),
            (["build", "--ram", "512M"], "1G"),
            (["build", "--ram", "64G"], "excede"),
            (["build", "--memory-reserve", "50G"], "reserve"),
            (["save", "out", "--compression-level", "10"], "compression-level"),
            (["build", "--window", "ninety"], "janela"),
            (["build", "--ram", "lots"], "tamanho"),
            (["save"], "sources ou out"),
            (["restore"], "diretório"),
            (["graph", "extra"], "argumentos"),
            (["build", "--local-only"], "local-only"),
            (["deploy"], "invalid choice"),
        ]
        for argv, message in cases:
            with self.subTest(argv=argv):
                self.assertIn(message, self.error(argv))

    def test_help(self):
        with redirect_stderr(io.StringIO()) as stderr:
            self.assertEqual(resources.main(["--help"], host=fake_host(self.tmp.name)), "exit 0\n")
        self.assertIn("--compression-jobs", stderr.getvalue())

    def test_window_outside_sync_and_build(self):
        values = self.run_main(["audit", "--window", "1h"])
        config = json.loads(values["AETHER_CONFIG_JSON"])
        self.assertEqual(values["AETHER_WINDOW"], "")
        self.assertTrue(any("--window" in w for w in config["avisos"]))


def legacy_identity(files):
    """Convenção das receitas anteriores: SHA-256 da listagem sha256sum."""
    listing = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in files)
    return hashlib.sha256(listing.encode()).hexdigest()


def git_show(commit, path):
    return subprocess.run(["git", "-C", str(REPO), "show", f"{commit}:{RELATIVE}/{path}"],
                          capture_output=True, check=True).stdout


class Identity(unittest.TestCase):
    def aliases(self, profile):
        return {row[0]: row for row in identity.describe(RECIPE, profile)["aliases"]}

    def test_export_aliases_reproduce_legacy_identities(self):
        names = ["colab.sh", "build-apex.sh", "mainline-manifest.py", "audit-apex.sh", "sources.lock"]
        source = {"colab.sh": "colab_export/colab.sh", "build-apex.sh": "colab_export/build-apex.sh",
                  "mainline-manifest.py": "colab_export/mainline-manifest.py"}
        read = lambda name: (RECIPE / source.get(name, name)).read_bytes()
        patches = sorted(p.name for p in RECIPE.glob("000[0-9]-*.patch"))
        export = legacy_identity([(n, read(n)) for n in names]
                                 + [(p, read(p)) for p in patches[:3]])
        source.update({"colab.sh": "colab_delta/colab.sh", "build-apex.sh": "colab_delta/build-apex.sh"})
        delta = legacy_identity([(n, read(n)) for n in names] + [(p, read(p)) for p in patches[:4]])
        aliases = self.aliases("export")
        self.assertEqual(aliases[export][1:3], ("prefix", "sources,out"))
        self.assertEqual(aliases[delta][1:3], ("same", "sources,out"))
        self.assertEqual(len(aliases), 2)

    def test_mainline_aliases_reproduce_legacy_identities(self):
        aliases = self.aliases("mainline")
        names = ["colab.sh", "build-apex.sh", "mainline-manifest.py", "audit-apex.sh", "sources.lock"]
        try:
            for commit, count, relation in (("57eabd3", 3, "prefix"), ("eee8bf7", 4, "same")):
                patches = sorted(p.name for p in RECIPE.glob("000[0-9]-*.patch"))[:count]
                value = legacy_identity([(n, git_show(commit, n)) for n in names + patches])
                self.assertEqual(aliases[value][1:3], (relation, "sources,out"))
        except subprocess.CalledProcessError:
            self.skipTest("histórico git indisponível")
        export = "b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a"
        self.assertEqual(aliases[export][1:3], ("migrate", "sources"))
        self.assertEqual(self.aliases("export")[export][1], "prefix")

    def test_identity_ignores_orchestration(self):
        with tempfile.TemporaryDirectory() as tmp:
            copy = Path(tmp, "recipe")
            shutil.copytree(RECIPE, copy, ignore=shutil.ignore_patterns("__pycache__"))
            before = identity.describe(copy, "export")
            with open(copy / "colab/colab.sh", "a") as stream:
                stream.write("# outra versão\n")
            after = identity.describe(copy, "export")
            self.assertEqual(before["identidade_insumos"], after["identidade_insumos"])
            self.assertNotEqual(before["versao_receita"], after["versao_receita"])
            with open(copy / "colab/build.env", "a") as stream:
                stream.write("# outro insumo\n")
            changed = identity.describe(copy, "export")
            self.assertNotEqual(before["identidade_insumos"], changed["identidade_insumos"])

    def test_profiles_differ_and_list_their_inputs(self):
        export, mainline = (identity.describe(RECIPE, p) for p in ("export", "mainline"))
        self.assertNotEqual(export["identidade_insumos"], mainline["identidade_insumos"])
        self.assertIn("colab_export/mainline-manifest.py", export["insumos"])
        self.assertIn("  mainline-manifest.py\n", mainline["insumos"])
        self.assertEqual(export["patches"], [f"000{i}-{n}.patch" for i, n in enumerate(
            ["reference-layout", "owned-arena", "interpreted-profile", "large-object-bitmap-base"], 1)])
        self.assertEqual(hashlib.sha256(export["insumos"].encode()).hexdigest(),
                         export["identidade_insumos"])

    def test_unknown_profile(self):
        for name in ("../colab", "missing"):
            with self.subTest(name=name), self.assertRaises(identity.ProfileError):
                identity.describe(RECIPE, name)


class BuildConstants(unittest.TestCase):
    def source(self, path, names):
        script = f'source "{path}"\n' + "".join(
            f'printf "%s\\n" "{name}=${{{name}[*]}}"\n' for name in names)
        output = subprocess.run([BASH32, "-c", script], capture_output=True, text=True, check=True)
        return dict(line.split("=", 1) for line in output.stdout.splitlines())

    def test_build_env_matches_legacy_scripts(self):
        env = self.source(COLAB / "build.env", ["art_env", "module_env", "module", "module_product",
                                                "module_targets", "platform_lunch", "platform_targets"])
        for legacy in ("colab_export/build-apex.sh", "colab_delta/build-apex.sh"):
            text = (RECIPE / legacy).read_text()
            with self.subTest(legacy=legacy):
                exported = re.findall(r"^export (ART_\w+=\S+)$", text, re.M)
                self.assertEqual(env["art_env"].split(), exported)
                self.assertIn(f"export {env['module_env']}\n", text)
                self.assertIn(f"banchan {env['module']}\n", text)
                self.assertIn(f'= {env["module_product"]}\n', text)
                self.assertIn(f"m -j2 {env['module_targets']}\n", text)
                self.assertIn(f"lunch {env['platform_lunch']}\n", text)
                self.assertIn(f"m -j2 {env['platform_targets']}\n", text)
                self.assertIn("GOMAXPROCS=2 NINJA_HIGHMEM_NUM_JOBS=1", text)

    def test_mainline_runtime_revision(self):
        profile = self.source(COLAB / "profiles/mainline.env", ["runtime", "runtime_revision"])
        self.assertEqual(profile["runtime"], "prebuilt")
        try:
            legacy = git_show("eee8bf7", "build-apex.sh").decode()
        except subprocess.CalledProcessError:
            self.skipTest("histórico git indisponível")
        self.assertIn(f'= {profile["runtime_revision"]}\n', legacy)

    def test_scripts_parse(self):
        for script in ("colab.sh", "build-apex.sh"):
            with self.subTest(script=script):
                subprocess.run([BASH32, "-n", str(COLAB / script)], check=True)


class DryRun(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        fake_host(self.tmp)
        self.root = self.tmp / "workspace"
        self.env = dict(os.environ, AETHER_ROOT=str(self.root),
                        AETHER_PROC_ROOT=str(self.tmp / "proc"),
                        AETHER_CGROUP_ROOT=str(self.tmp / "cgroup"))

    def run_colab(self, *argv, status=0):
        result = subprocess.run([BASH32, str(COLAB / "colab.sh"), *argv], env=self.env,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, status, result.stderr)
        return result

    def workspace(self, listing, recipe=None):
        (self.root / "state").mkdir(parents=True, exist_ok=True)
        (self.root / "state/inputs.sha256").write_text(listing)
        if recipe:
            (self.root / "state/recipe.json").write_text(json.dumps(recipe))

    def snapshot(self):
        return sorted((str(p), p.stat().st_mtime_ns) for p in self.tmp.rglob("*"))

    def test_dry_run_has_no_side_effects(self):
        before = self.snapshot()
        out = self.run_colab("build", "--profile", "export", "--auto", "--dry-run").stdout
        self.assertEqual(before, self.snapshot())
        info = identity.describe(RECIPE, "export")
        self.assertIn(f"Identidade dos insumos: {info['identidade_insumos']}", out)
        self.assertIn(f"Versão da receita: {info['versao_receita']}", out)
        self.assertIn("(sem checkout)", out)
        self.assertIn("AETHER_JOBS=8", out)
        self.assertIn("mainline-apex, janela 90m", out)
        self.assertIn('"modo": "auto"', out)

    def test_workspace_relations(self):
        delta = ("27028454ec12cdb849178f94e35e5187f7d57cf8a3ec1d56326f17806c3779ff",
                 "same sources,out colab_delta")
        export = ("b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a",
                  "prefix sources,out colab_export")
        for wanted, relation in (delta, export):
            listing = next(t for t in self.legacy_listings() if
                           hashlib.sha256(t.encode()).hexdigest() == wanted)
            self.workspace(listing)
            out = self.run_colab("graph", "--profile", "export", "--dry-run").stdout
            self.assertIn(f"({relation})", out)
        self.workspace("outra receita\n")
        self.assertIn("incompatível", self.run_colab("build", "--profile", "export", "--dry-run").stdout)

    def legacy_listings(self):
        names = ["colab.sh", "build-apex.sh", "mainline-manifest.py", "audit-apex.sh", "sources.lock"]
        patches = sorted(p.name for p in RECIPE.glob("000[0-9]-*.patch"))
        for prefix, count in (("colab_export", 3), ("colab_delta", 4)):
            def read(name):
                if name == "mainline-manifest.py":
                    return (RECIPE / "colab_export" / name).read_bytes()
                if name in ("colab.sh", "build-apex.sh"):
                    return (RECIPE / prefix / name).read_bytes()
                return (RECIPE / name).read_bytes()
            yield "".join(f"{hashlib.sha256(read(n)).hexdigest()}  {n}\n"
                          for n in names + patches[:count])

    def test_profile_from_workspace(self):
        info = identity.describe(RECIPE, "mainline")
        self.workspace(info["insumos"], {"perfil": "mainline"})
        out = self.run_colab("sync", "--local-only", "--dry-run", "--sync-jobs", "4").stdout
        self.assertIn("Perfil: mainline", out)
        self.assertIn("(own sources,out mainline)", out)
        self.assertIn("repo sync -c -j4 -l, janela 2h", out)

    def test_profile_required_for_new_workspace(self):
        self.assertIn("--profile", self.run_colab("build", "--dry-run", status=2).stderr)
        self.assertIn("perfil desconhecido",
                      self.run_colab("build", "--profile", "nope", "--dry-run", status=2).stderr)

    def test_invalid_options_and_help(self):
        self.assertIn("highmem", self.run_colab("build", "--profile", "export", "--jobs", "2",
                                                "--highmem-jobs", "3", status=2).stderr)
        self.assertIn("--auto", self.run_colab("--help").stderr)


class Metrics(unittest.TestCase):
    def test_summary_and_tee(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            out = tmp / "out"
            (out / "soong").mkdir(parents=True)
            ninja = out / "soong/.ninja_log"
            ninja.write_text("# ninja log v5\n1\t2\t100\ta\th\n")
            before = tmp / "before.tsv"
            with open(before, "w") as stream:
                for log in metrics.ninja_logs(out):
                    stream.write(f"{log}\t{len(log.read_text().splitlines())}\n")
            start = 1_000_000.0
            ninja.write_text(ninja.read_text() + f"3\t4\t{int((start + 5) * 1e9)}\tb\th\n")
            stamped, plain = tmp / "run.log", tmp / "plain.log"
            lines = ["[  1% 1/10] compile a", "[ 50% 5/10] compile b", "[100% 2/2] link",
                     "#### build completed successfully (01:00 (mm:ss)) ####"]
            result = subprocess.run(
                [sys.executable, str(COLAB / "metrics.py"), "tee", "--stamped", str(stamped),
                 "--plain", str(plain)], input="\n".join(lines) + "\n",
                capture_output=True, text=True, check=True)
            self.assertEqual(result.stdout, plain.read_text())
            rows = stamped.read_text().splitlines()
            stamped.write_text("".join(f"{start + i}\t{r.split(chr(9), 1)[1]}\n"
                                       for i, r in enumerate(rows)))
            samples = tmp / "memory.tsv"
            samples.write_text("1\t100\t40\t0\t-\n2\t100\t70\t5\t2048\nbad\n")
            actions, summary = metrics.summarize(stamped, start, start + 10, before, out, samples)
            self.assertEqual(actions, ["compile a", "compile b", "link"])
            self.assertEqual(summary["fases_ninja"], [{"total": 10, "last": 5}, {"total": 2, "last": 2}])
            self.assertEqual(summary["acoes_ninja_executadas"], 7)
            self.assertEqual(summary["ninja_log"], [{"arquivo": "soong/.ninja_log", "linhas_novas": 1,
                                                     "saidas_com_mtime_na_etapa": 1}])
            self.assertEqual(summary["memoria"]["pico_ram_usada_kib"], 70)
            self.assertEqual(summary["memoria"]["pico_cgroup_current_bytes"], 2048)
            self.assertEqual(len(summary["soong"]), 1)

    def test_progress_with_eta_and_shrinking_total(self):
        # Trechos do log da build incremental de 6 dez. 2026, Ninja 80/80.
        lines = ["[ 33% 1/3] initializing packaging system ...",
                 "[100% 3/3] writing packaging rules ...",
                 "Starting ninja...",
                 "[  0% 4/3868 19m48s remaining] compile out/host/flags.a",
                 "[  0% 20/3323 19m47s remaining] compile out/host/pathtools.a",
                 "[ 39% 56/142 17m48s remaining] //art/runtime:libart generate toc libart.so [apex31]",
                 "[ 71% 57/80 17m45s remaining] //art/build/apex:com.android.art apex [common]",
                 "[100% 80/80 17m35s remaining] Dist: out/dist/com.android.art_using.txt",
                 "[  50% 1/2] nova invocação", "[100% 2/2] fim"]
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            stamped, before, samples = tmp / "run.log", tmp / "before.tsv", tmp / "memory.tsv"
            stamped.write_text("".join(f"{i}\t{line}\n" for i, line in enumerate(lines)))
            before.write_text("")
            samples.write_text("")
            actions, summary = metrics.summarize(stamped, 0, 10, before, tmp / "out", samples)
        self.assertEqual(summary["fases_ninja"], [{"total": 80, "last": 80}, {"total": 2, "last": 2}])
        self.assertEqual(summary["acoes_ninja_executadas"], 82)
        self.assertEqual(actions[4], "//art/runtime:libart generate toc libart.so [apex31]")
        self.assertEqual(len(actions), 9)


class RestoreCheck(unittest.TestCase):
    """Extração por um tar real, com o status de diretório perdido simulado."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        src = self.tmp / "src"
        (src / "aosp/art/.git").mkdir(parents=True)
        (src / "aosp/lib").mkdir(parents=True)
        (src / "state").mkdir()
        (src / "aosp/lib/a.c").write_text("int a;\n")
        (src / "aosp/art/space.cc").write_text("// art\n")
        (src / "aosp/art/.git/index").write_bytes(b"DIRC")
        (src / "state/inputs.sha256").write_text("x\n")
        os.symlink("a.c", src / "aosp/lib/link.c")
        os.link(src / "aosp/lib/a.c", src / "aosp/lib/hard.c")
        os.chmod(src / "aosp/lib", 0o750)
        for path in sorted(src.rglob("*"), reverse=True):
            os.utime(path, ns=(1_725_321_600_123_456_789, 1_725_321_600_123_456_789),
                     follow_symlinks=False)
        self.archive = self.tmp / "checkpoint.tar"
        # Sem os arquivos AppleDouble que o bsdtar do macOS acrescenta.
        subprocess.run(["tar", "--format=pax", "-cf", str(self.archive), "-C", str(src),
                        "aosp", "state"], check=True, env=dict(os.environ, COPYFILE_DISABLE="1"))
        self.root = self.tmp / "root"
        self.root.mkdir()
        subprocess.run(["tar", "-xpf", str(self.archive), "-C", str(self.root)], check=True)
        self.manifest = self.tmp / "manifest.jsonl"
        with open(self.archive, "rb") as source, open(self.manifest, "w") as target:
            subprocess.run([sys.executable, str(COLAB / "restore_check.py"), "manifest"],
                           stdin=source, stdout=target, check=True)

    def compare(self, *skip):
        argv = ["compare", "--root", str(self.root), "--manifest", str(self.manifest)]
        for prefix in skip:
            argv += ["--skip", prefix]
        with redirect_stdout(io.StringIO()) as out:
            status = restore_check.main(argv)
        return status, json.loads(out.getvalue())

    def test_clean_extraction(self):
        status, report = self.compare()
        self.assertEqual((status, report["diferencas"]), (0, {}))
        types = [json.loads(l)["t"] for l in self.manifest.read_text().splitlines()]
        self.assertEqual(sorted(set(types)), ["d", "f", "h", "l"])

    def test_lost_directory_status_is_repaired(self):
        lib = self.root / "aosp/lib"
        os.chmod(lib, 0o700)
        os.utime(lib)
        status, report = self.compare()
        self.assertEqual((status, report["diferencas"], report["reparaveis"]),
                         (0, {"diretorio_status": 1}, ["diretorio_status"]))
        with redirect_stdout(io.StringIO()) as out:
            restore_check.main(["apply-dirs", "--root", str(self.root), "--manifest", str(self.manifest)])
        self.assertEqual(json.loads(out.getvalue())["diretorios_aplicados"], 1)
        self.assertEqual(os.stat(lib).st_mode & 0o7777, 0o750)
        self.assertEqual(self.compare()[1]["diferencas"], {})

    def test_fatal_and_tolerated_differences(self):
        (self.root / "aosp/art/.git/index").write_bytes(b"DIRC refreshed")
        status, report = self.compare()
        self.assertEqual((status, report["tolerados"]), (0, ["metadados_git"]))
        os.utime(self.root / "aosp/lib/a.c")
        (self.root / "state/inputs.sha256").unlink()
        status, report = self.compare()
        self.assertEqual(status, 1)
        self.assertEqual(report["fatais"], ["ausente", "mtime_arquivo"])
        status, report = self.compare("state", "aosp/lib")
        self.assertEqual((status, report["fatais"]), (0, []))
        os.unlink(self.root / "aosp/lib/link.c")
        os.symlink("other.c", self.root / "aosp/lib/link.c")
        self.assertEqual(self.compare("state")[1]["fatais"], ["mtime_arquivo", "symlink_destino"])


if __name__ == "__main__":
    unittest.main()
