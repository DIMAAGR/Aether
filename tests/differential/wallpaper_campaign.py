"""Reopen the provisioned M05 environment, varying only the signed product and HOME."""
import json
import os
from pathlib import Path
import argparse

from home_campaign import launch


def plan():
    for mode in ("window", "launch-app", "observe-locked", "transient", "launch-app", "window"):
        for disabled in ((0, 1) if mode == "window" else (1, 0)):
            yield mode, disabled


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    parser.add_argument("--repeat", type=int, help="repeat one numbered attempt in a separate ledger")
    args = parser.parse_args()
    attempts = list(plan())
    if args.repeat is not None:
        if not 1 <= args.repeat <= len(attempts):
            parser.error("unknown attempt")
        attempts = [attempts[args.repeat - 1]]
    with args.ledger.open("x") as output:
        for mode, disabled in attempts:
            os.environ["AETHER_TEST_NO_WALLPAPER"] = str(disabled)
            row = launch(mode, 1, True)
            print(json.dumps(dict(row, disabled=disabled)), file=output, flush=True)
            if row["before"] != row["after"]:
                raise RuntimeError("secure settings changed")
