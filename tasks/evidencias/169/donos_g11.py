"""Compare visual product intent with Binder offer attempts, without starting a guest."""
import argparse
import json
import re
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tests/differential"))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tests/support"))
from batch import fatal
from service_inventory import binder
from matriz_b2 import read
from ofertas_g10 import resolve

ALTITUDE = "android.frameworks.location.altitude.IAltitudeService/default"
APPSEARCH_MAINTENANCE = "android/com.android.server.appsearch.AppSearchMaintenanceService"
MAINTENANCE_FAILURE = "AppSearch: maintenance scheduling failed"
REFERENCE_ABSENCE = "AppSearch: maintenance component absent as on reference"
ABSENT_EXCEPTION = ("java.lang.IllegalArgumentException: Tried to schedule job for non-existent component: "
                    f"ComponentInfo{{{APPSEARCH_MAINTENANCE}}}")

# Principal Binder names in the G11.1 subset. The component IDs come from B2.
NAMES = ("activity", "activity_task", "display", "package", "user", "window", "input",
         "time_detector", "time_zone_detector", "network_time_update_service",
         "textclassification", "media.camera.proxy", "hardware_properties", ALTITUDE,
         "audio", "netstats", "app_search", "reboot_readiness")


def components():
    result = {}
    for row in resolve(read("matriz-b2.tsv"), read("publicacoes-g10.tsv")):
        for name in row["nomes_binder"].split(";"):
            # B2 did not see the indirect publication through the APEX lifecycle.
            if name == "-" and row["component"] == "com.android.server.appsearch.AppSearchModule":
                name = "app_search"  # r1 AppSearchManagerService.onStart, Context.APP_SEARCH_SERVICE
            if name == "CAMERA_SERVICE_PROXY_BINDER_NAME":
                name = "media.camera.proxy"  # r1 CameraServiceProxy.java:126,1052
            if name in NAMES:
                if name in result:
                    raise ValueError(f"ambiguous matrix name {name}")
                result[name] = row["component"]
    if set(result) != set(NAMES) or len(set(result.values())) != len(NAMES):
        raise ValueError("incomplete G11 owner mapping")
    return result


# SystemServer can catch an exception after a Binder offer. Keep the
# failure even when the name and owner match, including unknown operations.
SERVER = re.compile(r"^\S+ \S+ +(\d+) +(\d+) ([A-Z]) (SystemServer|AppSearchManagerService): (.*)$")


def failures(lines, managed):
    seen = False
    result = []
    pending = None
    for number, line in enumerate(lines, 1):
        match = SERVER.fullmatch(line.rstrip("\n"))
        if pending is not None:
            previous, tid = pending
            same = (match and int(match[1]) == managed and int(match[2]) == tid
                    and match[3] == "E" and match[4] == "AppSearchManagerService" and match[5] == ABSENT_EXCEPTION)
            result.append((previous, tid, REFERENCE_ABSENCE if same else MAINTENANCE_FAILURE))
            pending = None
        if not match or int(match[1]) != managed:
            continue
        if match[4] == "SystemServer":
            seen = True
            if match[5].startswith(("BOOT FAILURE", "Failure starting ")):
                result.append((number, int(match[2]), match[5]))
        elif match[3] == "E":
            if match[5].startswith("Unable to prune packages for "):
                result.append((number, int(match[2]), "AppSearch: package pruning failed"))
            elif match[5].startswith("Unable to schedule fully persist job for "):
                if match[5] == "Unable to schedule fully persist job for 0":
                    pending = (number, int(match[2]))
                else:
                    result.append((number, int(match[2]), MAINTENANCE_FAILURE))
    if pending is not None:
        result.append((*pending, MAINTENANCE_FAILURE))
    if not seen:
        raise ValueError("missing SystemServer log for the managed PID")
    return result


def observed(session):
    events = [json.loads(line) for line in (session / "activation.jsonl").read_text().splitlines()]
    def pid(role):
        value, = [e["pid"] for e in events if e["event"] == role + ".spawn"]
        if type(value) is not int or value <= 0:
            raise ValueError(f"invalid {role} pid")
        return value

    managed, app = pid("managed"), pid("activity")
    if managed == app:
        raise ValueError("shared process identity")
    with (session / "authority.stderr").open(errors="replace") as stream:
        offers = binder((line.rstrip("\n") for line in stream), app)
    log = session / "managed.stderr"
    if log.is_symlink():
        raise ValueError("linked managed log")
    with log.open(errors="replace") as stream:
        return managed, offers, failures(stream, managed)


def check(plan, managed, offers, errors, fatals):
    if (plan["regime"] not in ("hybrid", "systemserver") or plan["default_owner"] != "system_server"
            or plan["transferred"] != [] or plan["partial"] != []):
        raise ValueError("unexpected G11.1 regime")
    mapping = components()
    if "planned_default_owner" not in plan:
        raise ValueError("missing G11.1 owner plan")
    active = set(plan["planned_default_owner"])
    if (plan["eliminated"] != [mapping["network_time_update_service"]]
            or set(plan["unavailable"]) not in ({mapping["media.camera.proxy"]},
                {mapping["media.camera.proxy"], mapping["textclassification"]})):
        raise ValueError("unexpected G11.1 omission")
    inactive = plan["unavailable"] + plan["eliminated"]
    reasons = {mapping["network_time_update_service"]: "macos_clock_discipline",
               mapping["media.camera.proxy"]: "no_camera_provider"}
    if mapping["textclassification"] in inactive:
        reasons[mapping["textclassification"]] = "disabled_by_visual_profile"
    scope = plan["planned_default_owner"] + inactive
    if (set(scope) != set(mapping.values()) or len(scope) != len(mapping)
            or plan["reasons"] != reasons):
        raise ValueError("incomplete or overlapping plan")
    for name, component in mapping.items():
        owners = [entry["owner_pid"] for entry in offers if entry["name"] == name]
        if owners != ([managed] if component in active else []):
            raise ValueError(f"{name}: inconsistent offer PIDs {owners}")

    absent_components = plan.get("reference_absent_components", [])
    if absent_components not in ([], [APPSEARCH_MAINTENANCE]):
        raise ValueError("unexpected reference component absence")
    unresolved = [row for row in errors if not (absent_components and row[2] == REFERENCE_ABSENCE)]
    if unresolved or fatals:
        raise ValueError(f"managed startup reported {len(unresolved)} failures, {len(fatals)} fatal log entries")


def check_bench(session, plan, cli_pid, app_pid, build):
    """Require the actual app attach on the advertised owner before comparing costs."""
    if cli_pid <= 0 or app_pid <= 0 or cli_pid == app_pid:
        raise ValueError("invalid opening identities")
    if plan["regime"] != "quickcore":
        owner, offers, errors = observed(session)
        if owner in (cli_pid, app_pid):
            raise ValueError("unexpected managed PID")
        # batch.run independently scans the complete case for fatal logs.
        check(plan, owner, offers, errors, [])
    else:
        owner = cli_pid
        if (plan["default_owner"] != "quickcore" or plan["planned_default_owner"]
                or plan["transferred"] or plan.get("reference_absent_components") or (session / "managed.stderr").exists()):
            raise ValueError("unexpected managed evidence in QuickCore")
        events = [json.loads(line) for line in (session / "activation.jsonl").read_text().splitlines()]
        stages = ["activity.spawn", "activity.reaped", "session.core.collected"]
        lifecycle = [row for row in events if row["event"] in stages]
        if ([row["event"] for row in lifecycle] != stages or events[-1] != lifecycle[-1]
                or any(row["event"].startswith(("managed.", "worker.managed.")) for row in events)
                or any(type(row.get("pid")) is not int or row["pid"] != app_pid for row in lifecycle[:2])):
            raise ValueError("unexpected QuickCore lifecycle")
        times = [row.get("monotonic_ns") for row in lifecycle]
        if any(type(t) is not int or t < 0 for t in times) or times != sorted(times):
            raise ValueError("invalid QuickCore transition times")
        with (session / "authority.stderr").open(errors="replace") as stream:
            offers = binder((line.rstrip("\n") for line in stream), app_pid)
        # Mirror only the direct composition. A filtered facade must stay absent.
        core = {"activity", "activity_task", "window", "display", "package", "user"}
        optional = {"accessibility", "input_method", "connectivity", "voiceinteraction"}
        required = {"network_management", "audio", "input", "content"}
        if build >= 88:
            required.add("vibrator_manager")
        if build >= 90:
            required.add("clipboard")
        if build >= 98:
            required.add("notification")
        declared = set(plan["facade_offers"])
        if (not required <= declared <= required | optional
                or len(declared) != len(plan["facade_offers"])):
            raise ValueError("unexpected direct facade profile")
        for name in core | required | optional:
            owners = [entry["owner_pid"] for entry in offers if entry["name"] == name]
            if owners != ([owner] if name in core or name in declared else []):
                raise ValueError(f"{name}: unexpected direct owner")
    activity, = [entry for entry in offers if entry["name"] == "activity"]
    attached = [call for call in activity["first"]
                if call["app"] and call["sender_pid"] == app_pid and call["code"] == 25]
    if len(attached) != 1:
        raise ValueError("missing or ambiguous application attach on the observed owner")
    if plan["regime"] == "quickcore":
        # Compare only events on the broker clock. Later operations require
        # their own consumer review, never a managed boot prerequisite.
        for offer in offers:
            if (offer["name"] in {"netstats", "reboot_readiness", "tethering"}
                    and offer["offered_us"] <= attached[0]["us"]):
                raise ValueError(f"{offer['name']}: premature direct offer")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sessions", nargs="+", type=Path)
    parser.add_argument("--observe-only", action="store_true", help="inspect older logs without comparison")
    args = parser.parse_args()
    failed = False
    for session in args.sessions:
        try:
            plan = json.loads((session / "regime.json").read_text())
            managed, offers, errors = observed(session)
            print(session.name, plan["regime"], "managed", managed, "observe_only", args.observe_only)
            for name in (*NAMES, "consumer_ir", "tethering"):
                print(name, [o["owner_pid"] for o in offers if o["name"] == name])
            for number, tid, message in errors:
                print("managed.stderr", number, "tid", tid, message)
            fatals = fatal(session)
            for category, path, line in fatals:
                print(path.name, line, category)
            if not args.observe_only:
                check(plan, managed, offers, errors, fatals)
        except (OSError, ValueError, KeyError, TypeError) as error:
            failed = True
            print(session.name, error, file=sys.stderr)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
