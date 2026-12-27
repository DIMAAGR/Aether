#!/usr/bin/env python3
"""Runs the Screens Probe and compares Aether with the reference Android.

usage: screens.py APKS --serial SERIAL --out DIR
       screens.py APKS --aether BINARY --home HOME --out DIR
       screens.py --compare REFERENCE.txt AETHER.txt

APKS is the folder made by tests/fixtures/screens-probe/build.sh. One app opens
the screens of another, which answer and leave by themselves. HOME is never the
personal one. The exit code is 1 if the probe did not reach its end, if the app
that asks died, or if a line differs.
"""
import re
import sys

import accounts

OWNER, ASKER = "org.example.screens", "org.example.screensasker"
SCREENS = accounts.Probe("ScreensProbe", "org.example.screens.AskerActivity",
                         (("screens", OWNER), ("asker", ASKER)), [("ask", ASKER)])
# One case ends the process of the owner on purpose.
SCREENS.broken_here = re.compile(r"(Process: |ANR in )org\.example\.screensasker")

if __name__ == "__main__":
    sys.exit(accounts.main(SCREENS, __doc__))
