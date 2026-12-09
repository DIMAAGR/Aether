#!/usr/bin/env python3
"""Minimal DEX reader: defined members (with hidden-API flags) and references."""
import struct, zipfile, re, sys, json

def uleb(b, i):
    r = s = 0
    while True:
        c = b[i]; i += 1
        r |= (c & 0x7F) << s; s += 7
        if c < 0x80:
            return r, i

def mutf8(b, off):
    _, i = uleb(b, off)
    j = b.index(0, i)
    return b[i:j].decode("utf-8", "replace")

HIDDEN = {0: "sdk", 1: "unsupported", 2: "blocked", 3: "max-target-o", 4: "max-target-p",
          5: "max-target-q", 6: "max-target-r", 7: "max-target-s"}

def parse(b):
    (string_ids_size, string_ids_off, type_ids_size, type_ids_off, proto_ids_size, proto_ids_off,
     field_ids_size, field_ids_off, method_ids_size, method_ids_off, class_defs_size,
     class_defs_off) = struct.unpack_from("<12I", b, 0x38)
    map_off = struct.unpack_from("<I", b, 0x34)[0]
    strings = [mutf8(b, struct.unpack_from("<I", b, string_ids_off + 4 * k)[0]) for k in range(string_ids_size)]
    types = [strings[struct.unpack_from("<I", b, type_ids_off + 4 * k)[0]] for k in range(type_ids_size)]
    protos = []
    for k in range(proto_ids_size):
        _, ret, poff = struct.unpack_from("<III", b, proto_ids_off + 12 * k)
        params = []
        if poff:
            n = struct.unpack_from("<I", b, poff)[0]
            params = [types[struct.unpack_from("<H", b, poff + 4 + 2 * x)[0]] for x in range(n)]
        protos.append("(" + "".join(params) + ")" + types[ret])
    fields = []
    for k in range(field_ids_size):
        c, t, n = struct.unpack_from("<HHI", b, field_ids_off + 8 * k)
        fields.append((types[c], strings[n], types[t]))
    methods = []
    for k in range(method_ids_size):
        c, p, n = struct.unpack_from("<HHI", b, method_ids_off + 8 * k)
        methods.append((types[c], strings[n], protos[p]))
    hidden_off = None
    n = struct.unpack_from("<I", b, map_off)[0]
    for k in range(n):
        t, _, size, off = struct.unpack_from("<HHII", b, map_off + 4 + 12 * k)
        if t == 0xF000:
            hidden_off = off
    defined = {}
    for k in range(class_defs_size):
        (cidx, acc, _, _, _, _, data_off, _) = struct.unpack_from("<8I", b, class_defs_off + 32 * k)
        cls = types[cidx]
        members = []
        if data_off:
            i = data_off
            sf, i = uleb(b, i); inf, i = uleb(b, i); dm, i = uleb(b, i); vm, i = uleb(b, i)
            for count, table, kind in ((sf, fields, "F"), (inf, fields, "F"), (dm, methods, "M"), (vm, methods, "M")):
                idx = 0
                for _ in range(count):
                    d, i = uleb(b, i); idx += d
                    a, i = uleb(b, i)
                    if kind == "M":
                        _, i = uleb(b, i)
                    members.append([kind, table[idx], a, None])
        if hidden_off is not None and members:
            o = struct.unpack_from("<I", b, hidden_off + 4 + 4 * k)[0]
            if o:
                i = hidden_off + o
                for m in members:
                    f, i = uleb(b, i)
                    m[3] = HIDDEN.get(f & 0x7, str(f & 0x7))
        defined[cls] = {"access": acc, "members": members}
    return defined, fields, methods

def load(jar):
    out = []
    with zipfile.ZipFile(jar) as z:
        for n in sorted(z.namelist()):
            if re.fullmatch(r"classes\d*\.dex", n):
                out.append(parse(z.read(n)))
    return out
