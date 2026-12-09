#!/usr/bin/env python3
"""Syntactic map of SystemServer.java: every traceBegin section with the
conditions and try/catch blocks that enclose it.  Reading of source only."""
import json, re, sys

src = open(sys.argv[1]).read()

def strip(s):
    # blank out comments and string/char literals, keeping offsets
    out, i, n = list(s), 0, len(s)
    while i < n:
        if s.startswith("//", i):
            j = s.find("\n", i)
            j = n if j < 0 else j
            for k in range(i, j): out[k] = " "
            i = j
        elif s.startswith("/*", i):
            j = s.find("*/", i) + 2
            for k in range(i, j): out[k] = " " if s[k] != "\n" else "\n"
            i = j
        elif s[i] in "\"'":
            q, j = s[i], i + 1
            while s[j] != q:
                j += 2 if s[j] == "\\" else 1
            for k in range(i + 1, j): out[k] = " "
            i = j + 1
        else:
            i += 1
    return "".join(out)

code = strip(src)
rows = []
for fn in ("startBootstrapServices", "startCoreServices", "startOtherServices"):
    start = code.index(f"private void {fn}(")
    body_open = code.index("{", start)
    depth, i, stack = 0, body_open, []
    while True:
        c = code[i]
        if c == "{":
            # header = text since previous ; { or }
            j = max(code.rfind(";", 0, i), code.rfind("{", 0, i), code.rfind("}", 0, i))
            header = " ".join(src[j + 1:i].split())
            stack.append(header)
        elif c == "}":
            stack.pop()
            if not stack:
                break
        elif code.startswith("t.traceBegin(", i):
            name = re.match(r"t\.traceBegin\(\s*\"?([^\")]+)", src[i:]).group(1)
            end = code.find("t.traceEnd()", i)
            seg = src[i:end]
            conds = [h for h in stack[1:] if h.startswith(("if", "} else", "else"))]
            in_try = any(h.startswith("try") for h in stack[1:])
            # a try opened inside the section
            catches = re.findall(r"catch \((\w+(?:\s*\|\s*\w+)*) \w+\)", seg)
            wtf = "reportWtf" in seg
            starts = re.findall(r"(startService(?:FromJar)?|startBootPhase|ServiceManager\.addService|publishBinderService|LocalServices\.addService)\(\s*([^,;)]+)", seg)
            rows.append({"fn": fn, "name": name, "conditions": conds, "enclosing_try": in_try,
                         "catches": catches, "reportWtf": wtf, "starts": [s[1].strip() for s in starts][:4]})
        i += 1
json.dump(rows, open(sys.argv[2], "w"), indent=1)
fatal = [r for r in rows if not r["catches"] and not r["enclosing_try"]]
print(len(rows), "sections;", len(fatal), "without try/catch;",
      len([r for r in fatal if not r["conditions"]]), "of them unconditional")
