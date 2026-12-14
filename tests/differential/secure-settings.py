"""Diagnose a byte mismatch without printing secure settings values.

Android 15 r1 BinaryXmlSerializer, FastDataInput and SettingsState. Keep raw
modified UTF-8 strings opaque. Only the settings records are compared here,
after the independent whole-file oracle has already found a mismatch.
"""
from io import BytesIO


def records(data):
    stream = BytesIO(data)
    strings, stack, result = [], [], {}

    def take(n):
        value = stream.read(n)
        if len(value) != n:
            raise ValueError("short input")
        return value

    def size():
        return int.from_bytes(take(2), "big")

    def intern():
        index = size()
        if index != 65535:
            return strings[index]
        text = take(size())
        if len(strings) < 65535:
            strings.append(text)
        return text

    if take(4) != b"ABX\0":
        raise ValueError("expected ABX")
    while stream.tell() < len(data):
        kind, token = divmod(take(1)[0], 16)
        if token in (0, 1) and kind == 1:
            continue
        if token == 2 and kind == 3:
            stack.append((intern(), {}))
        elif token == 3 and kind == 3:
            tag, fields = stack.pop()
            if intern() != tag:
                raise ValueError("unbalanced tags")
            if tag == b"setting":
                name = fields[b"name"][1]
                if name in result:
                    raise ValueError("duplicate setting")
                result[name] = fields
        elif token == 15:
            key = intern()
            if kind == 3:
                value = intern()
            elif kind in (2, 4, 5):
                value = take(size())
            else:
                value = take({1: 0, 6: 4, 7: 4, 8: 8, 9: 8, 10: 4, 11: 8, 12: 0, 13: 0}[kind])
            if key in stack[-1][1]:
                raise ValueError("duplicate attribute")
            stack[-1][1][key] = kind, value
        else:
            raise ValueError("unsupported token")
    if stack or b"android_id" not in result:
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
            import re
            label = name.decode("ascii") if re.fullmatch(rb"[a-z_]{1,80}", name) else "(other)"
            print("settings_secure:", label, "added" if not old else "removed" if not new else "changed", fields)
