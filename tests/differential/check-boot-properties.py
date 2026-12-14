"""Check SystemServer's first volatile boot window after PackageManager.systemReady."""
from pathlib import Path
import argparse
import runpy

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("logs", type=Path)
args = parser.parse_args()
property_value = runpy.run_path(str(Path(__file__).with_name("binder-domain.py")))["property_value"]
areas = args.logs / "session/dev/__properties__"
demo = (areas / "u:object_r:retaildemo_prop:s0").read_bytes()
watchdog = (areas / "u:object_r:crashrecovery_prop:s0").read_bytes()
system = (areas / "u:object_r:system_prop:s0").read_bytes()
if property_value(demo, b"sys.retaildemo.enabled") != b"0":
    raise ValueError("expected non-demo user")
if property_value(watchdog, b"crashrecovery.rescue_boot_count") != b"1":
    raise ValueError("unexpected boot count")
# For this fixture the host uptime exceeds both the boot and mitigation windows.
boot = int(property_value(system, b"sys.system_server.start_uptime"))
window = int(property_value(watchdog, b"crashrecovery.rescue_boot_start"))
mitigation = int(property_value(watchdog, b"crashrecovery.boot_mitigation_start"))
if not 3_600_000 < boot <= window == mitigation:
    raise ValueError(f"unexpected uptime window: {boot}, {window}, {mitigation}")
log = (args.logs / "managed.stderr").read_text()
start = log.index("MakePackageManagerServiceReady took to complete")
log.index("D SystemServerTiming: MakeDisplayManagerServiceReady", start)
if 'Exception in thread "android.bg"' in log:
    raise ValueError("lost BackgroundThread")
print("demo=0 boot_count=1 start_uptime_ms=", boot, "watchdog_ms=", window)
