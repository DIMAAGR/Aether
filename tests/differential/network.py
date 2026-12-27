#!/usr/bin/env python3
"""Runs the Network Probe and compares Aether with the reference Android.

usage: network.py APKS --serial SERIAL --out DIR
       network.py APKS --aether BINARY --home HOME --out DIR
       network.py --compare REFERENCE.txt AETHER.txt

APKS is the folder made by tests/fixtures/network-probe/build.sh. It needs the
internet: the app reaches example.com, badssl.com and a public name server.
HOME is never the personal one. The exit code is that of accounts.py.
"""
import sys

from accounts import Probe, main

ONLINE, OFFLINE = "org.example.network", "org.example.networkoffline"
NETWORK = Probe("NetworkProbe", "org.example.network.ProbeActivity",
                (("network", ONLINE), ("offline", OFFLINE)),
                [("online", ONLINE), ("offline", OFFLINE)])

if __name__ == "__main__":
    sys.exit(main(NETWORK, __doc__))
