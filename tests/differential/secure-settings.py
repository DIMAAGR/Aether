"""Diagnose a byte mismatch without printing secure settings values.

Android 15 r1 BinaryXmlSerializer, FastDataInput and SettingsState. Keep raw
modified UTF-8 strings opaque. Only the settings records are compared here,
after the independent whole-file oracle has already found a mismatch.
"""
from pathlib import Path
import re
import runpy

named_records = runpy.run_path(str(Path(__file__).resolve().parents[2] / "tests/differential/host/binary_xml.py"))["named_records"]


def records(data, *, secure=True):
    result = named_records(data, b"setting")
    if secure and b"android_id" not in result:
        raise ValueError("incomplete settings")
    return result


def diagnose(before, after):
    try:
        a, b = records(before), records(after)
    except (ValueError, KeyError, IndexError):
        print("settings_secure: cannot classify ABX difference")
        return
    print("settings_secure: android_id record unchanged =", a[b"android_id"] == b[b"android_id"])
    for name in sorted(a.keys() | b.keys()):
        old, new = a.get(name, {}), b.get(name, {})
        if old != new:
            # Never print a value, package, tag, or arbitrary guest bytes.
            fields = [field.decode() for field in (b"id", b"package", b"value", b"valueBase64",
                      b"defaultValue", b"tag") if old.get(field) != new.get(field)]
            label = name.decode("ascii") if re.fullmatch(rb"[a-z_]{1,80}", name) else "(other)"
            print("settings_secure:", label, "added" if not old else "removed" if not new else "changed", fields)


def validate_schedule_default(previous, current, transcript):
    """ScheduleConditionProvider persists the empty snooze set outside its schedule."""
    name = b"snoozed_schedule_condition_provider"
    if name in previous or name not in current:
        return  # Existing records remain subject to the unchanged-record check.
    fields = current[name]
    record_id = fields.get(b"id", (0, b""))
    if (not any("ConditionProviders.SCP: notifyCondition condition://android/schedule?" in line
                and line.endswith(" STATE_FALSE reason=!meetsSchedule")
                for line in transcript.splitlines())
            or record_id[0] != 2 or not record_id[1].isdigit()
            or any(other != name and row.get(b"id") == record_id for other, row in current.items())
            or fields != {b"name": (2, name), b"id": record_id, b"package": (2, b"android"),
                          b"value": (2, b""), b"defaultValue": (2, b""), b"defaultSysSet": (12, b"")}):
        raise ValueError("unexpected schedule provider default")
    return name


def provision_defaults(before, after, transcript):
    """Only the initial user setup, with no grant to the application.

    UserManager and SettingsProvider allocate record IDs as settings are
    published. A reopened application must still pass the whole-file oracle.
    """
    defaults = {b"default_device_input_method": None, b"default_input_method": b"",
                b"input_methods_subtype_history": None, b"selected_input_method_subtype": b"-1",
                b"selected_spell_checker": b"", b"selected_spell_checker_subtype": b"0",
                b"trust_agents_initialized": b"1", b"zen_settings_updated": b"1"}
    a, b = records(before), records(after)
    if not a.keys() <= b.keys() or not defaults.keys() <= b.keys():
        raise ValueError("missing user settings")
    initial_schedule = validate_schedule_default(a, b, transcript)
    for name, fields in b.items():
        if name == initial_schedule:
            continue
        if name not in defaults:
            if fields != a.get(name):
                raise ValueError("unexpected change outside initial user defaults")
            continue
        value = defaults[name]
        if fields.get(b"package") != (2, b"android") or not fields[b"id"][1].isdigit():
            raise ValueError("unexpected default owner or record id")
        for key in (b"value", b"defaultValue"):
            if fields.get(key) != (None if value is None else (2, value)):
                raise ValueError("unexpected initial default")
        if fields.get(b"defaultSysSet") != (None if value is None else (12, b"")):
            raise ValueError("unexpected system default flag")
        if b"preserve_in_restore" in fields and fields[b"preserve_in_restore"] != (12, b""):
            raise ValueError("unexpected restore flag")
        if set(fields) - {b"name", b"id", b"package", b"value", b"defaultValue", b"defaultSysSet", b"preserve_in_restore"}:
            raise ValueError("unexpected default attribute")
    return a, b


def recovered_defaults(before, after, transcript):
    """Interrupted first installation only. No change to identity or grants."""
    a, b = records(before), records(after)
    try:
        validate_recovery_records(a, b, transcript)
    except ValueError:
        # Interrupted installation has no app launch. Preserve the same
        # redacted field-level evidence as the launch path on mismatches.
        diagnose(before, after)
        raise


def validate_assistant_migration(previous, current, transcript):
    # Android 15 NotificationManagerService.resetDefaultAssistantsIfNecessary
    # writes a migration marker before approving the default. It is NOT an
    # assistant grant. Only a first install interrupted before persistence
    # can introduce this exact record during recovery.
    name = b"nas_settings_updated"
    if name in previous or name not in current:
        return None
    fields = current[name]
    record_id = fields.get(b"id", (0, b""))
    pattern = (r"^\d+-\d+ \d+:\d+:\d+\.\d+ +(\d+) +(\d+) ([ID]) "
               r"NotificationManagerService\$NotificationAssistants: (.+)$")
    reads = set()
    for pid, tid, level, message in re.findall(pattern, transcript, re.M):
        if level == "I" and message == "Read notification assistant permissions from xml":
            reads.add((pid, tid))
        if ((pid, tid) in reads and level == "D"
                and message == "Approving default notification assistant for user 0"):
            break
    else:
        raise ValueError("missing notification assistant migration evidence")
    if (record_id[0] != 2 or not record_id[1].isdigit()
            or any(other != name and row.get(b"id") == record_id for other, row in current.items())
            or fields != {b"name": (2, name), b"id": record_id, b"package": (2, b"android"),
                          b"value": (2, b"1"), b"defaultValue": (2, b"1"), b"defaultSysSet": (12, b"")}):
        raise ValueError("unexpected notification assistant marker")
    return name


def validate_recovery_records(a, b, transcript):
    # Recovery is still first-user setup. ScheduleConditionProvider may
    # publish the initial empty set before the protector is committed.
    schedule = validate_schedule_default(a, b, transcript)
    assistant = validate_assistant_migration(a, b, transcript)
    expected_names = set(a) | {b"accessibility_enabled"}
    if schedule is not None:
        expected_names.add(schedule)
    if assistant is not None:
        expected_names.add(assistant)
    if b"android_id" not in a or set(b) != expected_names:
        raise ValueError("unexpected recovery inventory")
    for name, fields in b.items():
        if name in (schedule, assistant) or fields == a.get(name):
            continue
        if name == b"accessibility_enabled" and name not in a:
            value = b"0"
        elif name == b"zen_settings_updated" and name in a:
            value = b"1"
        else:
            raise ValueError("unexpected setting changed during recovery")
        expected = {b"name": (2, name), b"package": (2, b"android"), b"value": (2, value),
                    b"defaultValue": (2, value), b"defaultSysSet": (12, b"")}
        if name in a:
            expected[b"preserve_in_restore"] = (12, b"")
        if not fields[b"id"][1].isdigit() or fields != expected | {b"id": fields[b"id"]}:
            raise ValueError("unexpected recovered default")
