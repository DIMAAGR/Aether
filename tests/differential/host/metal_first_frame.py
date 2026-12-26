"""Time of each step until the first mixed frame, in new processes (AET-213).
new = an executable that macOS has not seen, seen = the same again, text = a shader text that it has not seen.
usage: metal_first_frame.py ROUNDS METAL_COST_BINARY EMPTY_DIRECTORY"""
import os, re, shutil, statistics as st, subprocess, sys, time
SHADER = os.path.dirname(os.path.abspath(__file__)) + '/../../../src/platforms/macos/metal/compose.metal'
def run(binary, shader):
    out = subprocess.run([binary, shader, 'dqabgrRelfpsStTDD'], env={**os.environ, 'SIZE': '600x1334'}, capture_output=True, text=True, check=True).stdout
    row = {}
    for line in out.splitlines()[1:-1]:
        m = re.match(r'(.{26})\s+([\d.]+)', line); name = m[1].strip()
        row[name if name not in row else name + ' 2'] = float(m[2])
    return row
rounds, binary, work = int(sys.argv[1]), sys.argv[2], sys.argv[3]
seen = {'new': [], 'seen': [], 'text': []}
for i in range(rounds):
    tag = f'{time.time_ns()}'; copy = f'{work}/m{tag}'; shutil.copy(binary, copy)
    text = f'{work}/m{tag}.metal'; open(text, 'w').write(open(SHADER).read() + f'\nconstant float unused{tag} = 1;\n')
    seen['new'].append(run(copy, SHADER)); seen['seen'].append(run(copy, SHADER)); seen['text'].append(run(copy, text))
print('ms, median (worst)'.ljust(26), *(k.rjust(18) for k in seen))
own = [k for k in seen['new'][0] if k not in ('2 pictures of apps', 'frame 2')]
for k in own: print(k.ljust(26), *(f"{st.median(r[k] for r in R):9.2f} ({max(r[k] for r in R):6.2f})" for R in seen.values()))
print('sum of a process'.ljust(26), *(f"{st.median(sum(r[k] for k in own) for r in R):9.2f} ({max(sum(r[k] for k in own) for r in R):6.2f})" for R in seen.values()))
