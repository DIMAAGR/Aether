"""Memory of the process topologies, outside Aether: N apps, each with a provider that draws, a mixer and a window.
A = three GPU processes per app, B = provider and a window that also mixes, D = one process with a queue pair per app.
Every process draws one frame per refresh at 600x1334. Prints footprint of all processes, and wired memory of the system.
A round stops at critical memory pressure. usage: metal_topology.py ROUNDS METAL_COST_BINARY [MOST_APPS]"""
import subprocess,os,re,sys,time,json,statistics as st
ROOT=os.path.dirname(os.path.abspath(__file__))+'/../../..'; M=ROOT+'/src/platforms/macos/metal/compose.metal'; COST=sys.argv[2]
sh=lambda *a:subprocess.run(a,capture_output=True,text=True).stdout
level=lambda:int(sh('sysctl','-n','kern.memorystatus_vm_pressure_level'))
def wired(): return int(re.search(r'wired down:\s+(\d+)',sh('vm_stat'))[1])*16384/2**20
def foot(p):
    m=re.search(r'Footprint: ([\d.]+) ([KMG])B',sh('footprint','-p',str(p))); return float(m[1])*{'K':1/1024,'M':1,'G':1024}[m[2]] if m else 0
base='dqabgrRelfps'
one=lambda k:base+'sStT'+'Dw'*900
def roles(t,n):
    if t=='A': return [one(0)]*(3*n)
    if t=='B': return [one(0)]*(2*n)
    # one device and set of pipelines; per app a queue, its own pictures and canvases
    return ['dqabgrRelfpsStT'+'nqabgrResStT'*(n-1)+('DN'*n+'w')*900] if t=='D' else []
def run(t,n):
    if level()==4: return dict(t=t,n=n,skipped='critical')
    w0=wired(); c0=time.time()
    P=[subprocess.Popen([COST,M,s],env={**os.environ,'SIZE':'600x1334'},stdout=subprocess.DEVNULL) for s in roles(t,n)]
    peak=0
    for _ in range(16):
        time.sleep(.25); peak=max(peak,level())
        if peak==4: break
    f=[foot(p.pid) for p in P]; w=wired(); alive=sum(p.poll() is None for p in P)
    for p in P: p.terminate()
    for p in P: p.wait()
    time.sleep(2.5)
    return dict(t=t,n=n,processes=len(P),alive=alive,footprint=round(sum(f)),each=round(st.mean(f),1),wired=round(w-w0),pressure=peak)
most=int(sys.argv[3]) if len(sys.argv)>3 else 8
order=[(t,n) for n in(1,2,4,8) if n<=most for t in 'ABD']
for r in range(int(sys.argv[1])):
    for t,n in(order if r%2==0 else sorted(order,key=lambda x:(x[1],-ord(x[0])))):
        x=run(t,n); print(json.dumps(x),flush=True)
        if x.get('pressure')==4: print(json.dumps(dict(stop='critical pressure'))); break
