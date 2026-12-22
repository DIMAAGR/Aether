"""The NsdService thread may write its refusal after the main thread moved on. It must still be there."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/android_session"))
import session

HEAD = """ApexManager: Registering com.android.connectivity.resources as apk-in-apex of com.android.tethering
D SystemServerTiming: StartConnectivityService
failed to create multicast socket: EAFNOSUPPORT
Skipping unsupported MulticastRoutingCoordinatorService
""" + "".join(f"ConnectivityServiceInitializer: Registering {name}\n"
              for name in ("connectivity", "ipsec", "servicediscovery", "nearby")) + \
    "StartConnectivityService took to complete\n"
REFUSAL = ("[SocketNetlinkMonitor] ERROR Failed to create rtnetlink socket: socket failed: EAFNOSUPPORT\n"
           "at SocketNetlinkMonitor.startMonitoring\n")
NEXT = "D SystemServerTiming: StartSecurityStateManagerService\n"


class ConnectivityOrder(unittest.TestCase):
    def test_either_thread_may_be_first(self):
        session.check_connectivity_registration(HEAD + REFUSAL + NEXT)
        session.check_connectivity_registration(HEAD + NEXT + REFUSAL)

    def test_the_refusal_is_required(self):
        for text in (HEAD + NEXT, REFUSAL + HEAD + NEXT, HEAD + NEXT + REFUSAL.replace("EAFNOSUPPORT", "EACCES"),
                     HEAD + NEXT + REFUSAL.split("\n")[0]):
            with self.assertRaisesRegex(RuntimeError, "NSD"):
                session.check_connectivity_registration(text)


if __name__ == "__main__":
    unittest.main()
