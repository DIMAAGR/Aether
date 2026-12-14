"""Offline checks for the mount inventory used by the Activity profile."""
import hashlib
import runpy
from pathlib import Path
from tempfile import TemporaryDirectory

inventory = runpy.run_path(str(Path(__file__).with_name("binder-domain.py")))["directory_boot"]
system = "system /system ext4 ro 0 0\n"
data = "data /data ext4 rw 0 0\n"


def check(mounts, published, valid):
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name in ("proc", "dev/__properties__", "data"):
            (root / name).mkdir(parents=True)
        (root / "proc/mounts").write_text(mounts)
        digest = hashlib.sha256(mounts.encode()).hexdigest()
        (root / "manifest.txt").write_text(f"file /proc/mounts {digest} 0 0\n")
        try:
            result = inventory(root, root / "data", published)
        except RuntimeError as error:
            if valid or str(error) not in ("expected exactly the session data mount",
                                           "expected the verified read-only system and APEX mounts"):
                raise
        else:
            if not valid or result != ["absent", "absent", "0", ""]:
                raise AssertionError((mounts, published, result))


if __name__ == "__main__":
    check(system, False, True)
    check(system + data, True, True)
    check(system + data, False, False)
    check(system, True, False)
    check(data, True, False)
    check(system + data * 2, True, False)
    check(system.replace("ro", "rw") + data, True, False)
    check(system + data.replace("data ", "/dev/disk0 ", 1), True, False)
    check(system + data + "other /other ext4 rw 0 0\n", True, False)
    print("Activity mount inventory: two valid profiles, seven rejected compositions")
