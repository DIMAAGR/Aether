"""Render supervised clocks, AOSP timing spans and Darwin sample trees offline."""
from collections import Counter, defaultdict
from html import escape
import json
from pathlib import Path
import re
import sys

STAMP = re.compile(r"^\S+ (\d+):(\d+):(\d+)\.(\d+) +(\d+) +(\d+) ([DV]) (\w*Timing\w*): (.+)$")
END = re.compile(r"(.+) took to complete: (\d+)ms$")


def spans(text):
    # The guest switches timezone during startup. Use the reported duration
    # and end, never a subtraction across the timezone transition.
    stacks = defaultdict(list)
    closed = []
    for line in text.splitlines():
        match = STAMP.match(line)
        if not match:
            continue
        h,m,s,ms,pid,tid,level,tag,msg = match.groups()
        t = ((int(h)*60+int(m))*60+int(s))*1000+int(ms)
        stack = stacks[pid,tid,tag]
        if level == "D":
            stack.append(msg)
            continue
        match = END.fullmatch(msg)
        if not match or match[1] not in stack:
            continue
        index = len(stack)-1-stack[::-1].index(match[1])
        del stack[index:]
        if int(match[2]):
            closed.append((pid,tid,t-int(match[2]),t,match[1]))
    for lane in sorted(set(r[:2] for r in closed)):
        stack = []
        nodes = []
        for _,_,start,end,name in sorted((x for x in closed if x[:2]==lane), key=lambda x:(x[2],-x[3])):
            while stack and (start>=stack[-1][1] or end>stack[-1][1]):
                stack.pop()
            if stack:
                stack[-1][-1].append((start,end))
            stack.append([start,end,name,len(stack),[]])
            nodes.append(stack[-1])
        for start,end,name,depth,children in nodes:
            cursor = start
            own = end-start
            for lo,hi in children:
                own -= max(0,hi-max(lo,cursor))
                cursor = max(cursor,hi)
            yield (*lane,start,end,name,depth,own)


def folded(text):
    # sample already reports inclusive thread counts. Subtract immediate
    # children before folding across threads. Unknown ELF frames stay unknown.
    paths = Counter()
    stack = []
    for line in text.split("Call graph:",1)[1].splitlines():
        if line.startswith(("Total number", "Sort by", "Binary Images:")):
            break
        match = re.match(r"^([ +!:|]+)(\d+) (.+)$", line)
        if not match:
            continue
        depth = (len(match[1])-4)//2
        if depth < 0 or depth>len(stack):
            continue
        del stack[depth:]
        label = match[3].split("  (in ",1)[0].split("  [0x",1)[0]
        if not depth:
            label = "main" if "main-thread" in label else "workers"
        n = int(match[2])
        if stack:
            paths[tuple(stack)] -= n
        stack.append(label)
        paths[tuple(stack)] += n
    return +paths


def bar(x,y,w,label,title,hue):
    return (f'<g><title>{escape(title)}</title><rect x="{x:.2f}" y="{y}" width="{w:.2f}" height="17" '
            f'fill="hsl({hue},72%,68%)"/><text x="{x+2:.2f}" y="{y+13}">'
            f'{escape(label[:max(0,int((w-5)/7))])}</text></g>')


def flame(paths):
    tree = Counter()
    children = defaultdict(set)
    for path,n in paths.items():
        for i in range(len(path)+1):
            tree[path[:i]] += n
            if i:
                children[path[:i-1]].add(path[:i])
    def draw(path,x,depth):
        n = tree[path]
        width = 1200*n/tree[()]
        if width < .45:
            return
        name = path[-1] if path else "all threads"
        yield bar(x,depth*18,width,name,f"{name} · {n} / {tree[()]} samples", 12+depth%7*5)
        for child in sorted(children[path],key=lambda k:(-tree[k],k)):
            yield from draw(child,x,depth+1)
            x += 1200*tree[child]/tree[()]
    return ''.join(draw((),0,0)), 18*(1+max(map(len,paths)))


def svg(title,items,height):
    print(f'<h3>{escape(title)}</h3><svg width="1200" height="{height}">{items}</svg>')


def breakdown(directory):
    # PROC_PIDTHREADINFO returns ns on Darwin. State 1 includes runnable
    # threads, state 3 is waiting. Neither implies scheduler latency.
    previous, totals = {}, {}
    for line in (directory/"threads.jsonl").read_text().splitlines():
        stamp, role, pid, threads = json.loads(line)
        for slot,user,kernel,state in threads:
            key = role,pid,slot
            item = totals.setdefault(key,Counter())
            item["observations"] += 1
            item["running"] += int(state==1)
            item["waiting"] += int(state==3)
            if key in previous:
                t,u,k = previous[key]
                if user>=u and kernel>=k:
                    item.update(span=stamp-t,user=user-u,kernel=kernel-k)
                else:
                    item["resets"] += 1
            previous[key] = stamp,user,kernel
    return totals


def render(d,start):
    print('<h2>'+d.name[-8:]+'</h2>')
    marks = [json.loads(x) for x in (d/"activation.jsonl").read_text().splitlines()]
    points = [("command",start)] + [(m["event"],m["monotonic_ns"]) for m in marks if not m["event"].startswith("worker.")]
    points.sort(key=lambda p:p[1])
    bars = []
    for i,((name,t),(_,stop)) in enumerate(zip(points,points[1:])):
        label = f"{name} · {(stop-t)/1e6:.1f} ms"
        bars.append(bar(320+870*(t-start)/(points[-1][1]-start),18*i,
                        max(1,870*(stop-t)/(points[-1][1]-start)),"",label,170+i%4*12))
        bars.append(f'<text x="0" y="{18*i+13}">{escape(label)}</text>')
    svg("Supervisor · monotonic · exclusive intervals",''.join(bars),18*len(points))
    rows = list(spans((d/"managed.stderr").read_text(errors="replace")))
    for pid,tid in sorted(set(r[:2] for r in rows)):
        lane = [r for r in rows if r[:2]==(pid,tid)]
        lo,hi = min(r[2] for r in lane),max(r[3] for r in lane)
        if max(r[3]-r[2] for r in lane)<50:
            continue
        items = ''.join(bar((a-lo)*1200/(hi-lo),depth*18,(b-a)*1200/(hi-lo),name,
                            f"{name} +{a-lo} ms · inclusive {b-a} ms · exclusive {own} ms",200+depth*12)
                        for _,_,a,b,name,depth,own in lane)
        svg(f"SystemServer PID {pid} TID {tid} · {hi-lo} ms",items,18*(1+max(r[5] for r in lane)))
    if (d/"threads.jsonl").exists():
        print("<h3>Darwin · most CPU between observations</h3><pre>role PID slot · user + kernel ms · running / waiting / samples")
        for (role,pid,slot),stats in sorted(breakdown(d).items(), key=lambda x: -x[1]["user"]-x[1]["kernel"])[:20]:
            print(f'{escape(role)} {pid} {slot} · {stats["user"]/1e6:.2f} + {stats["kernel"]/1e6:.2f} · '
                  f'{stats["running"]} / {stats["waiting"]} / {stats["observations"]}')
        print("</pre>")
    for path in sorted(d.glob("*.sample")):
        svg(path.stem+" · Darwin sampled stacks",*flame(folded(path.read_text(errors="replace"))))


if __name__ == "__main__":
    print('<!doctype html><meta charset="utf-8"><title>Aether · AET-119</title>'
          '<style>body{font:14px system-ui;margin:32px;background:#fafafa;color:#123}'
          'text{font:11px monospace;pointer-events:none}g:hover rect{fill:#5dc}</style>'
          '<h1>Aether · AET-119</h1><p>Hover for detail. Each lane uses its own scale. '
          'Wall time includes waits. Sample counts include blocked threads and are not CPU time. '
          '??? denotes unresolved frames.</p>')
    for line in Path(sys.argv[1]).read_text().splitlines():
        row = json.loads(line)
        print(f'<h2>{escape(row["mode"])} · metrics off {row["optimized"]}</h2>')
        render(Path(row["directory"]),row["start"])
