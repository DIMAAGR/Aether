"""Counterbalanced logical policy registration in the hosted activity profile."""
import json
import os
from pathlib import Path
import sys

from home_campaign import launch

ORDER = (0, 1, 1, 0)


if __name__ == "__main__":
    os.environ["AETHER_TEST_NO_WALLPAPER"] = "1"
    with Path(sys.argv[1]).open("x") as output:
        for early in ORDER:
            os.environ["AETHER_TEST_PREPARE_AUDIO"] = str(early)
            row = launch("window", 1, True)
            print(json.dumps(dict(row, disabled=1, early=early)), file=output, flush=True)
            if row["before"] != row["after"]:
                raise RuntimeError("secure settings changed")
