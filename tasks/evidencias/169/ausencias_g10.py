"""Fingerprint archived managed logs and count specific r1 startup diagnostics."""
import hashlib
from pathlib import Path
import sys

from ofertas_g10 import read, sessions

MARKERS = {
    "ir": "StartConsumerIrService",
    "classifier": "StartTextClassificationManagerService",
    "time": "StartNetworkTimeUpdateService",
    "hardware": "Failure starting HardwarePropertiesManagerService",
    "native": "No implementation found for void com.android.server.HardwarePropertiesManagerService.nativeInit()",
    "tethering": "BOOT FAILURE starting Tethering",
    "module": "Could not resolve the networking module",
}


def inspect(batch):
    print("case", "managed_sha256", *MARKERS, sep="\t")
    for row, _ in zip(read("ofertas-g10-fontes.tsv"), sessions(batch), strict=True):
        log = batch / row["case"] / row["session"] / "managed.stderr"
        if log.is_symlink():
            raise ValueError("linked managed log")
        data = log.read_bytes()
        counts = [data.count(marker.encode()) for marker in MARKERS.values()]
        print(row["case"], hashlib.sha256(data).hexdigest(), *counts, sep="\t")


if __name__ == "__main__":
    inspect(Path(sys.argv[1]))
