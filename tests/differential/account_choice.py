#!/usr/bin/env python3
"""Runs the Accounts Chooser and compares Aether with the reference Android.

usage: account_choice.py APKS --serial SERIAL --out DIR
       account_choice.py APKS --aether BINARY --home HOME --out DIR
       account_choice.py --compare REFERENCE.txt AETHER.txt

APKS is the folder made by tests/fixtures/accounts-probe/build.sh. The owner
makes accounts, and another app asks the user for one, first with nobody who
chooses and then with somebody who does. Here the reference is driven by its
own accessibility tree, and Aether by AETHER_AUDIT_ACCOUNT, which the window of
an audit build reads. A window has to be on screen, so the Mac must be unlocked.
"""
import os
import re
import subprocess
import sys
import time

import accounts

OWNER, CHOOSER = "org.example.accounts", "org.example.accountschooser"
CHOICE = accounts.Probe("AccountsProbe", "org.example.accounts.ProbeActivity",
                        (("accounts", OWNER), ("chooser", CHOOSER)),
                        [("make", OWNER), ("leave", CHOOSER), ("pick", CHOOSER)])
# Which account the user takes in each screen of the reference: the first of
# these names that is there, as the audit window does.
TAKEN = {"any": "kept", "one": "shown", "selected": "kept", "again": "kept", "features": "kept"}
NAMES = "kept,shown"
# Without an account to choose, a new one is asked for at once.
NO_LIST = {"new", "told", "quiet", "answered", "leaves"}
WAITS = re.compile(r"AccountsProbe: waits (\w+)\.(\w+)")
make = accounts.reference


def reference(probe, options, phase, package):
    if phase == "make":
        return make(probe, options, phase, package)
    adb = [os.path.join(os.environ["ANDROID_HOME"], "platform-tools/adb"), "-s", options.serial]

    def said(*command):
        return subprocess.run([*adb, *command], capture_output=True, text=True, errors="replace", timeout=120).stdout

    def tap(label):
        tree = said("exec-out", "uiautomator", "dump", "/dev/tty")
        for node in re.findall(r"<node [^>]*>", tree):
            if re.search(rf'text="{label}"', node, re.I):
                left, top, right, bottom = map(int, re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node).groups())
                said("shell", "input", "tap", str((left + right) // 2), str((top + bottom) // 2))
                return True
        return False

    said("logcat", "-c")
    said("shell", "am", "force-stop", package)
    said("shell", "am", "start", "-W", "-n", f"{package}/org.example.accounts.ChooserActivity")
    answered, start = 0, time.monotonic()
    while time.monotonic() - start < accounts.PATIENCE:
        log = said("logcat", "-d", "-v", "tag")
        if f"{phase}.end=done" in log or probe.broken_here.search(log):
            break
        waiting = WAITS.findall(log)
        if len(waiting) > answered:
            time.sleep(1.5)
            name = waiting[-1][1]
            if name in NO_LIST:
                answered += 1
            elif phase == "leave":
                # Before the list is there, the key goes to somebody else.
                if 'package="android"' in said("exec-out", "uiautomator", "dump", "/dev/tty"):
                    said("shell", "input", "keyevent", "BACK")
                    answered += 1
            elif tap(TAKEN[name]):
                time.sleep(0.5)
                tap("OK")
                answered += 1
                if name == "features":
                    time.sleep(3)
                    tap("Allow")
        time.sleep(0.5)
    return log


if __name__ == "__main__":
    accounts.reference = reference
    # The first time nobody chooses. A phase does not change the environment, so
    # the one that leaves sees neither.
    here = accounts.aether

    def aether(probe, options, phase, package):
        answers = {"AETHER_AUDIT_ACCOUNT": NAMES, "AETHER_AUDIT_PERMISSION": "allow"}
        if phase == "pick":
            os.environ.update(answers)
        try:
            return here(probe, options, phase, package)
        finally:
            for name in answers:
                os.environ.pop(name, None)

    accounts.aether = aether
    sys.exit(accounts.main(CHOICE, __doc__))
