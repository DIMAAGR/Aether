"""notice.py <audit cli> <apk> <script> <out> [tap|once|none] [delay] [allow|deny]: the app as its launcher runs it, answering each notice."""
import os,re,sys,time,json,shutil,struct,subprocess,tempfile,threading
from pathlib import Path
ROOT=Path(__file__).resolve().parents[3]; sys.path.insert(0,str(ROOT/'tasks/evidencias/172'))
from idle import window
cli,apk,script,out=[Path(a).resolve() for a in sys.argv[1:5]]; answer=(sys.argv[5:]+['tap'])[0]; delay=float((sys.argv[6:]+['2'])[0])
shutil.rmtree(out,ignore_errors=True); out.mkdir(parents=True)
with tempfile.TemporaryDirectory(prefix='aether-flow-') as tmp:
    env={k:v for k,v in os.environ.items() if not k.startswith('AETHER_')}|{'HOME':str(Path(tmp).resolve()),'AETHER_AUDIT_OWN_VOLUME':'1','ANDROID_HOME':str(Path.home()/'Library/Android/sdk')}
    subprocess.run([cli,'install','--yes',apk],env=env,check=True,capture_output=True)
    app,=(Path(env['HOME'])/'Library/Application Support/Aether/Applications').glob('*.aet')
    if sys.argv[7:]: subprocess.run([cli,'permission',sys.argv[7],app.stem,'android.permission.POST_NOTIFICATIONS'],env=env,check=True,capture_output=True)
    env|={'AETHER_APP_SCRIPT':str(script),'AETHER_LAUNCHER_PACKAGE':app.stem,'AETHER_LAUNCHER_CONTROL':'1','AETHER_AUDIT_PERMISSION':'allow'}
    with window(4,600):
        t0=time.monotonic(); p=subprocess.Popen([cli,'run',app,'--regime','quickcore','-l','--hold','280'],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=False)
        log=open(out/'cli.log','w')
        asked=[]
        def reply(n):
            time.sleep(delay)
            try: p.stdin.write(b'\x01'); p.stdin.flush(); p.stdin.write(b'\x02'+struct.pack('>Q',n)+b'\x00'); p.stdin.flush(); print(f'{time.monotonic()-t0:.1f} tapped {n}',flush=True)
            except Exception as e: print('reply',e)
        for raw in p.stdout:
            line=raw.decode(errors='replace'); log.write(f'{time.monotonic()-t0:7.2f} {line}'); log.flush()
            if line.startswith('AETHER_NOTICE'):
                print(f'{time.monotonic()-t0:.1f}',line.strip()[:90],flush=True)
                if line.startswith('AETHER_NOTICE ') and (answer=='tap' or answer=='once' and not asked): asked.append(1); threading.Thread(target=reply,args=(int(line.split()[1]),),daemon=True).start()
        print('exit',p.wait())
    text=(out/'cli.log').read_text(); a=re.findall(r'activity-[0-9a-f]{32}',text); print(a[:1])
    if a:
        logs=ROOT/'target/differential'/a[0]
        for f in list(logs.glob('*.std*'))+list(logs.glob('*-*.png')): shutil.copy(f,out)
        print('\n'.join(l for l in (logs/'preview.stdout').read_text(errors='replace').splitlines() if l.startswith('script'))[-700:])
