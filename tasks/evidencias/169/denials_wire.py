"""Verify the two rounds of denied read-only parcels from the pinned R6b APK."""
import re
import struct

from parcel_read_reference import string16
from services_activity import PACKAGE, require, batch
from uimode_reference import parcel_tail

LOCATION = "android.location.ILocationManager"
DROPBOX = "com.android.internal.os.IDropBoxManagerService"
USAGE = "android.app.usage.IUsageStatsManager"
APPOPS = "com.android.internal.app.IAppOpsService", "1"
OPERATIONS = (LOCATION, "1"), (DROPBOX, "5"), (USAGE, "1")
OWN_UID = 10009
GET_USAGE_STATS = 43
MODE_DEFAULT = 3
CAPTURE = ";".join(f"{interface}:{code}" for interface, code in OPERATIONS)
CAPTURE_APPOPS = CAPTURE + f";{APPOPS[0]}:{APPOPS[1]}"


def argument_tail(operation, data):
    null = struct.pack("<i", -1)
    own = string16(PACKAGE)
    if operation == APPOPS:
        require(data == struct.pack("<ii", GET_USAGE_STATS, OWN_UID) + own, "AppOps query identity or operation differs")
    elif operation == OPERATIONS[0]:
        require(data == string16("network") + struct.pack("<4i", 1, 0, 0, 0) + own + null,
                "location request differs")
    elif operation == OPERATIONS[1]:
        require(data == string16("aether.own.missing") + bytes(8) + own + null,
                "dropbox request differs")
    else:
        require(len(data) == 20 + len(own) + 4, "usage request length differs")
        interval, begin, end = struct.unpack_from("<iqq", data)
        require(interval == 0 and begin > 0 and end - begin == 60000 and data[20:] == own + bytes(4),
                "usage query window, package or user differs")


def string_end(data, offset):
    require(offset + 4 <= len(data), "truncated exception string length")
    length, = struct.unpack_from("<i", data, offset)
    require(length > 0 and length <= (len(data) - offset - 6) // 2, "invalid exception string")
    start = offset + 4
    end = start + length * 2
    aligned = (end + 2 + 3) & ~3
    require(aligned <= len(data) and not any(data[end:aligned]), "invalid exception string terminator")
    data[start:end].decode("utf-16le", errors="strict")
    return aligned


def exception_reply(data):
    require(len(data) >= 12 and struct.unpack_from("<i", data)[0] == -1, "missing SecurityException")
    end = string_end(data, 4)
    require(end + 4 <= len(data), "missing exception stack header")
    size, = struct.unpack_from("<i", data, end)
    if size:
        require(size >= 8 and end + size == len(data) and string_end(data, end + 4) == len(data),
                "invalid exception stack framing")
    else:
        require(end + 4 == len(data), "unexpected exception payload")


def verify(text, appops=False):
    require(not any(pattern.search(line.encode()) for line in text.splitlines() for _, pattern in batch.FATAL),
            "fatal captured session")
    operations = OPERATIONS * 2
    if appops:
        operations = (APPOPS, *operations, APPOPS)
    expected = iter(operations)
    seen = set()
    pending = None
    for line in text.splitlines():
        if not line.startswith("binder-capture "):
            continue
        pairs = [piece.split("=", 1) for piece in line.split()[1:]]
        require(all(len(pair) == 2 for pair in pairs), "malformed capture record")
        fields = dict(pairs)
        common = {"id", "dir", "objects", "hex"}
        keys = common | ({"sender", "target", "interface", "code"} if fields.get("dir") == "request" else {"status"})
        require(len(fields) == len(pairs) and set(fields) == keys
                and re.fullmatch(r"[1-9][0-9]*", fields["id"])
                and re.fullmatch(r"(?:[0-9a-f]{2})+", fields["hex"]), "invalid capture fields")
        require(fields["objects"] == "-", "unexpected captured object")
        if fields["dir"] == "request":
            require(pending is None and fields["id"] not in seen and fields["sender"] == PACKAGE
                    and fields["target"] == "system_server", "wrong request identity or order")
            operation = fields["interface"], fields["code"]
            require(operation == next(expected, None), "unexpected captured operation")
            argument_tail(operation, parcel_tail(fields["hex"], operation[0]))
            pending = fields["id"], operation
        else:
            require(fields["dir"] == "reply" and pending is not None and fields["id"] == pending[0]
                    and fields["status"] == "0", "wrong reply identity or transport")
            data = bytes.fromhex(fields["hex"])
            if pending[1] == APPOPS:
                require(data == struct.pack("<ii", 0, MODE_DEFAULT), "AppOps mode differs from default")
            elif pending[1] == OPERATIONS[2]:
                require(data == bytes(8), "UsageStats response differs from typed null")
            else:
                exception_reply(data)
            seen.add(pending[0])
            pending = None
    require(pending is None and len(seen) == len(operations) and next(expected, None) is None,
            "incomplete denial wire capture")
    return len(seen)
