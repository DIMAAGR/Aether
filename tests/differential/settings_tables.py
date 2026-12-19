#!/usr/bin/env python3 -I
"""AET-169 G8: the predefined and readable keys of android.provider.Settings.

SettingsProvider (r1) builds sAll*Settings from every declared String field
of Settings.Global, Settings.Secure and Settings.System, read by
reflection (Settings.getPublicSettingsForClass), and sReadable*Settings from
those annotated with @Readable, with an optional maxTargetSdk. This script
reproduces that from the r1 Settings.java source and refuses any field it
cannot resolve, and any non-public String field (reflection would throw
IllegalAccessException and end the enumeration there).

Usage: settings_tables.py Settings.java CLASS [EXTERN.java ...] > table.tsv
A reference to a class outside Settings (Telephony.SimInfo.X) is resolved
only when exactly one `String X = "literal"` exists in the extern sources.
Output: name<TAB>readable<TAB>max_target_sdk (0 when absent), sorted by name.
"""
import hashlib
import re
import sys

VERSION_CODES = {
    "BASE": 1, "CUPCAKE": 3, "DONUT": 4, "ECLAIR": 5, "FROYO": 8, "GINGERBREAD": 9,
    "HONEYCOMB": 11, "ICE_CREAM_SANDWICH": 14, "JELLY_BEAN": 16, "JELLY_BEAN_MR1": 17,
    "KITKAT": 19, "LOLLIPOP": 21, "M": 23, "N": 24, "O": 26, "P": 28, "Q": 29, "R": 30,
    "S": 31, "S_V2": 32, "TIRAMISU": 33, "UPSIDE_DOWN_CAKE": 34, "VANILLA_ICE_CREAM": 35,
}


def strip(src):
    """Blank out comments and the contents of string and char literals,
    keeping offsets, so braces are counted only in code."""
    out = list(src)
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            out[i:j] = " " * (j - i)
            i = j
        elif src.startswith("/*", i):
            j = src.find("*/", i + 2) + 2
            out[i:j] = [ch if ch == "\n" else " " for ch in src[i:j]]
            i = j
        elif c in "\"'":
            j = i + 1
            while src[j] != c:
                j += 2 if src[j] == "\\" else 1
            out[i + 1:j] = " " * (j - i - 1)
            i = j + 1
        else:
            i += 1
    return "".join(out)


def class_body(src, code, name):
    m = re.search(r"\n    public static final class " + name + r" extends NameValueTable \{", code)
    if not m:
        sys.exit(f"class {name} not found")
    start = m.end()
    depth, j = 1, start
    while depth:
        if code[j] == "{":
            depth += 1
        elif code[j] == "}":
            depth -= 1
        j += 1
    return start, j - 1


def statements(code, start, end):
    """Top-level statements (fields) of a class body, skipping nested
    blocks. Yields (start, end) offsets of each statement text."""
    depth, s = 0, start
    for j in range(start, end):
        c = code[j]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                s = j + 1  # a method, initializer or nested class ends
        elif c == ";" and depth == 0:
            yield s, j
            s = j + 1


def main():
    path, name = sys.argv[1], sys.argv[2]
    src = open(path, encoding="utf-8").read()
    externs = [open(p, encoding="utf-8").read() for p in sys.argv[3:]]
    code = strip(src)
    start, end = class_body(src, code, name)
    fields = {}
    for s, e in statements(code, start, end):
        text, plain = src[s:e], code[s:e]
        m = re.search(r"\bString\s+(\w+)\s*=", plain)
        if not m:
            continue
        mods = plain[: m.start()]
        if not re.search(r"\bstatic\b", mods):
            continue
        if not (re.search(r"\bpublic\b", mods) and re.search(r"\bfinal\b", mods)):
            sys.exit(f"{name}.{m.group(1)}: non-public static String field")
        readable = re.search(r"@Readable(\s*\(\s*maxTargetSdk\s*=\s*([\w.]+)\s*\))?", text)
        max_sdk = 0
        if readable and readable.group(2):
            key = readable.group(2).split(".")[-1]
            max_sdk = int(key) if key.isdigit() else VERSION_CODES[key]
        fields[m.group(1)] = (src[s + m.end():e].strip(), bool(readable), max_sdk)

    def value(expr, seen=()):
        expr = expr.strip()
        lit = re.fullmatch(r'"((?:[^"\\]|\\.)*)"', expr)
        if lit:
            return lit.group(1).encode().decode("unicode_escape")
        if not re.fullmatch(r"[\w.]+", expr):
            sys.exit(f"{name}: cannot resolve {expr!r}")
        parts = expr.split(".")
        if parts[0] == "Settings":
            parts = parts[1:]
        key = parts[-1]
        owner = parts[-2] if len(parts) > 1 else name
        if key in seen:
            sys.exit(f"{name}: cycle through {key}")
        if owner == name and len(parts) <= 2:
            if key in fields:
                return value(fields[key][0], seen + (key,))
            sys.exit(f"{name}: cannot resolve {expr!r}")
        if owner in ("Global", "Secure", "System") and len(parts) == 2:
            other_start, other_end = class_body(src, code, owner)
            for s, e in statements(code, other_start, other_end):
                m = re.search(r"\bString\s+" + key + r"\s*=\s*", code[s:e])
                if m:
                    return value(src[s + m.end():e], seen + (key,))
            sys.exit(f"{name}: cannot resolve {expr!r}")
        found = [
            m.group(1)
            for text in externs
            for m in re.finditer(
                r"\bString\s+" + key + r'\s*=\s*"((?:[^"\\]|\\.)*)"\s*;', text
            )
        ]
        if len(found) == 1:
            return found[0]
        sys.exit(f"{name}: cannot resolve {expr!r} ({len(found)} candidates)")

    rows = {}
    for field, (expr, readable, max_sdk) in fields.items():
        key = value(expr)
        if key in rows and rows[key] != (readable, max_sdk):
            # Reflection adds the key to every set it qualifies for.
            readable = readable or rows[key][0]
        rows[key] = (readable, max_sdk if readable else 0)
    digests = " ".join(hashlib.sha256(t.encode()).hexdigest()[:16] for t in [src] + externs)
    print(f"# android-15.0.0_r1 Settings.java+externs sha256/16 {digests} class {name}: {len(rows)} keys")
    for key in sorted(rows):
        readable, max_sdk = rows[key]
        print(f"{key}\t{int(readable)}\t{max_sdk}")


if __name__ == "__main__":
    main()
