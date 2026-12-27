#!/usr/bin/env python3
"""Runs the Accounts Probe and compares Aether with the reference Android.

usage: accounts.py APKS --serial SERIAL --out DIR
       accounts.py APKS --aether BINARY --home HOME --out DIR
       accounts.py --compare REFERENCE.txt AETHER.txt

BINARY is a build with the feature counter-audit: its windows stay aside and
take no focus. APKS is the folder made by tests/fixtures/accounts-probe/build.sh. Three
phases run in order: the owner makes accounts, the viewer looks at them, the
owner opened again finds and removes them. Both apps are installed anew, so no
account is there before. HOME is never the personal one. The exit code is 1 if
a phase did not reach its end, if an app died, or if a line differs.
"""
import argparse, os, re, subprocess, sys, time

OWNER, VIEWER = "org.example.accounts", "org.example.accountsviewer"


class Probe:
    """An app that says `phase.case=answer` in its log, in one or more APKs."""

    def __init__(self, tag, activity, apks, phases):
        self.activity, self.apks, self.phases = activity, apks, phases
        self.line = re.compile(rf"{tag}: ((?:{'|'.join(name for name, _ in phases)})\.\w+=.*)")
        package = re.escape(activity.rsplit(".", 1)[0])
        # The reference's log has every app of the device, so only ours counts there.
        self.broken_here = re.compile(rf"Process: {package}|(Fatal signal|ANR in|Process) .*{package}.*")


ACCOUNTS = Probe("AccountsProbe", "org.example.accounts.ProbeActivity",
                 (("accounts", OWNER), ("viewer", VIEWER)),
                 [("make", OWNER), ("look", VIEWER), ("again", OWNER)])
BROKEN = re.compile(r"FATAL EXCEPTION|Fatal signal|SIGABRT|JNI DETECTED")
# The longest phase asks the authenticator seven times, eight seconds each.
PATIENCE = 90


def lines(probe, log):
    # When it was confirmed is another moment each time. That there is one counts.
    log = re.sub(r"(lastAuthenticatedTime:)\d+", r"\1N", log)
    return [found.group(1).strip() for found in map(probe.line.search, log.splitlines()) if found]


def reference(probe, options, phase, package):
    adb = [os.path.join(os.environ["ANDROID_HOME"], "platform-tools/adb"), "-s", options.serial]

    def said(*command):
        return subprocess.run([*adb, *command], capture_output=True, text=True, errors="replace", check=True, timeout=120).stdout

    said("shell", "am", "force-stop", package)
    said("logcat", "-c")
    said("shell", "am", "start", "-W", "-n", f"{package}/{probe.activity}")
    start = time.monotonic()
    while time.monotonic() - start < PATIENCE:
        log = said("logcat", "-d", "-v", "tag")
        if f"{phase}.end=done" in log or probe.broken_here.search(log):
            break
        time.sleep(1)
    return log


def aether(probe, options, phase, package):
    # The end of the phase ends the session, so a locked screen changes nothing.
    # Only the window of an audit build with a script stays aside, without the
    # focus. Any other build opens as the product does.
    script = os.path.join(os.path.abspath(options.out), "wait.script")
    with open(script, "w") as steps:
        steps.write("wait 9000\n" * 100 + "close\n")
    env = {**os.environ, "HOME": options.home, "AETHER_SCRIPT_ASIDE": "1", "AETHER_APP_SCRIPT": script}
    kept = os.path.join(options.out, f"{phase}.run.txt")
    with open(kept, "w") as out:
        run = subprocess.Popen([options.aether, "run", package, "--regime", "quickcore", "--hold", str(PATIENCE), "-l"],
                               env=env, stdout=out, stderr=subprocess.STDOUT)
    start, stopped = time.monotonic(), False
    while run.poll() is None:
        with open(kept, errors="replace") as said:
            log = said.read()
        late = time.monotonic() - start
        if not stopped and (f"{phase}.end=done" in log or BROKEN.search(log) or late > PATIENCE):
            subprocess.run([options.aether, "stop", package], env=env, capture_output=True, timeout=60)
            stopped = True
        if late > 2 * PATIENCE:
            run.kill()
            sys.exit(f"{phase}: the session did not end")
        time.sleep(0.5)
    with open(kept, errors="replace") as said:
        log = said.read()
    if where := re.search(r"^evidência (.+)$", log, re.M):
        print(phase, where.group(1), "left with", run.returncode)
        with open(os.path.join(where.group(1), "activity-probe.stderr"), errors="replace") as whole:
            return whole.read()
    return log


def install(probe, options):
    for name, package in probe.apks:
        apk = os.path.join(options.apks, f"{name}.apk")
        if options.serial:
            adb = [os.path.join(os.environ["ANDROID_HOME"], "platform-tools/adb"), "-s", options.serial]
            subprocess.run([*adb, "uninstall", package], capture_output=True, timeout=120)
            subprocess.run([*adb, "install", apk], check=True, capture_output=True, timeout=120)
        else:
            env = {**os.environ, "HOME": options.home}
            subprocess.run([options.aether, "uninstall", "--yes", package], env=env, capture_output=True, timeout=120)
            subprocess.run([options.aether, "install", "--yes", apk], env=env, check=True, capture_output=True, timeout=120)


def compare(first, second):
    def read(path):
        with open(path) as kept:
            return dict(line.rstrip("\n").split("=", 1) for line in kept if "=" in line)

    expected, seen = read(first), read(second)
    different = [name for name in expected if seen.get(name) != expected[name]]
    extra = [name for name in seen if name not in expected]
    for name in different:
        print(f"{name}: reference {expected[name]!r}, aether {seen.get(name, 'not run')!r}")
    for name in extra:
        print(f"{name}: only in aether")
    print(f"{len(expected) - len(different)} of {len(expected)} equal")
    return bool(different or extra or not expected)


def main(probe=ACCOUNTS, about=__doc__):
    parser = argparse.ArgumentParser(description=about, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("apks", nargs="?")
    parser.add_argument("--serial")
    parser.add_argument("--aether")
    parser.add_argument("--home")
    parser.add_argument("--out")
    parser.add_argument("--compare", nargs=2)
    options = parser.parse_args()
    if options.compare:
        return compare(*options.compare)
    if not options.apks or not options.out or bool(options.serial) == bool(options.aether and options.home):
        parser.error("name the APKs, the output and one side")
    if options.home and os.path.realpath(options.home) == os.path.realpath(os.path.expanduser("~")):
        parser.error("not in the personal HOME")
    os.makedirs(options.out, exist_ok=True)
    install(probe, options)
    kept, failed = [], False
    for phase, package in probe.phases:
        log = (reference if options.serial else aether)(probe, options, phase, package)
        seen = [line for line in lines(probe, log) if line.startswith(phase + ".")]
        if (probe.broken_here if options.serial else BROKEN).search(log) or f"{phase}.end=done" not in seen:
            print(f"{phase}: did not reach its end")
            failed = True
        # Android may open the Activity twice, and then answers twice.
        kept += dict.fromkeys(seen)
    with open(os.path.join(options.out, "reference.txt" if options.serial else "aether.txt"), "w") as out:
        out.writelines(line + "\n" for line in kept)
    print(len(kept), "lines")
    return failed


if __name__ == "__main__":
    sys.exit(main())
