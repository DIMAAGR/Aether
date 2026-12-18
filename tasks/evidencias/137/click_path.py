"""Per-click path of the instrumented Counter (AET-137), from the JSON of
tests/differential/counter_clicks.py. Host times share mach_absolute_time;
guest dispatch durations are reported as durations only, never subtracted
from host times.
usage: click_path.py <clicks.json>...
"""
import json, sys
ms = lambda ns: ns / 1e6
for path in sys.argv[1:]:
    d = json.load(open(path))
    frames = {f["id"]: f for f in d["frames"]}
    counts = {c["value"]: c for c in d["counts"]}
    dispatch = {(x["id"], x["action"]): x for x in d["dispatch"]}
    for click in d["clicks"]:
        cid = click["id"]; down, up = click["down"], click["up"]
        frame = frames[counts[cid]["frame"]]
        between = [f for f in d["frames"] if up["received_ns"] < f["received_ns"] < frame["received_ns"]]
        gd, gu = dispatch[(cid, 0)], dispatch[(cid, 1)]
        print(f"{d['session'][9:17]} click {cid}: "
              f"down→up {ms(up['received_ns'] - down['received_ns']):6.1f} | "
              f"up→relay {ms(up['relay']['forwarded_ns'] - up['received_ns']):5.1f} | "
              f"up→frame arrives {ms(frame['received_ns'] - up['received_ns']):6.1f} "
              f"(+{len(between)} frames before) | arrive→submit {ms(frame['submit_ns'] - frame['received_ns']):5.1f} | "
              f"submit→presented {ms(frame['presented_ns'] - frame['submit_ns']):5.1f} | "
              f"TOTAL down→presented {ms(frame['presented_ns'] - down['received_ns']):6.1f} ms || guest DOWN inject "
              f"{ms(gd['durations_ns']['inject']):5.1f} auth {ms(gd['durations_ns']['authorization']):4.1f} · "
              f"UP inject {ms(gu['durations_ns']['inject']):5.1f} auth {ms(gu['durations_ns']['authorization']):4.1f}")
