import zipfile,lzma,tarfile,io,os,struct,json,subprocess,re,sys
S,B=sys.argv[1:3]; Z=os.path.expanduser('~/Downloads/open_gapps-arm64-11.0-super-20220215.zip'); T=S+'/gapps/one.apk'; out=[]
def run(*a):
    p=subprocess.run(a,capture_output=True,text=True,errors='replace'); return p.returncode,p.stdout+p.stderr
z=zipfile.ZipFile(Z)
for i in z.infolist():
    if not i.filename.endswith('.tar.lz'): continue
    b=z.read(i); c=b[5]; d=1<<(c&31); d-=(d//16)*(c>>5); size=struct.unpack('<Q',b[-16:-8])[0]
    t=lzma.LZMADecompressor(lzma.FORMAT_RAW,filters=[{'id':lzma.FILTER_LZMA1,'dict_size':d,'lc':3,'lp':0,'pb':2}]).decompress(b[6:-20],max_length=size)
    tf=tarfile.open(fileobj=io.BytesIO(t))
    for m in tf:
        if not m.name.endswith('.apk'): continue
        open(T,'wb').write(tf.extractfile(m).read()); r=dict(path=m.name,size=m.size)
        rc,o=run(B+'/apksigner','verify','--verbose','--print-certs','--min-sdk-version','28',T); r['ok']=rc==0
        r['schemes']=re.findall(r'(v[\d.]+) scheme.*?: true',o); r['cert']=sorted(set(re.findall(r'certificate SHA-256 digest: (\w+)',o))); r['err']=[l[:160] for l in o.splitlines() if l.startswith(('ERROR','DOES'))][:2]
        rc,o=run(B+'/apksigner','verify','--print-certs','--min-sdk-version','21','--max-sdk-version','23',T); r['v1ok']=rc==0; r['v1cert']=sorted(set(re.findall(r'certificate SHA-256 digest: (\w+)',o)))
        rc,o=run(B+'/aapt2','dump','badging',T); g=re.search(r"package: name='([^']*)' versionCode='(\d*)' versionName='([^']*)'",o); r['pkg']=g.groups() if g else None
        r['sdk']=re.findall(r"(?:minSdkVersion|targetSdkVersion|maxSdkVersion):'(\d+)'",o); r['abi']=re.findall(r"native-code: (.*)",o); r['libs']=re.findall(r"uses-library(-not-required)?:'([^']*)'",o); r['static']=re.findall(r"uses-static-library: name='([^']*)' version='(\d+)'",o)
        r['launch']=bool(re.search('^launchable-activity',o,re.M))
        rc,o=run(B+'/aapt2','dump','xmltree','--file','AndroidManifest.xml',T); g=re.search(r'sharedUserId\(0x\w+\)="([^"]*)"',o); r['uid']=g and g.group(1)
        r['perms']=re.findall(r'E: uses-permission[^\n]*\n(?:\s+A:[^\n]*\n)*?\s+A:[^\n]*:name\(0x01010003\)="([^"]*)"',o); r['splits']='requiredSplitTypes' in o or 'isSplitRequired' in o
        r['ntree']=dict(activities=len(re.findall('E: activity ',o)),services=len(re.findall('E: service ',o)),receivers=len(re.findall('E: receiver ',o)),providers=len(re.findall('E: provider ',o)))
        r['processes']=sorted(set(re.findall(r':process\(0x\w+\)="([^"]*)"',o))); r['isolated']=len(re.findall(r'isolatedProcess\(0x\w+\)=(?:true|\(type 0x12\)0xf)',o))
        out.append(r); json.dump(out,open(S+'/gapps/ver.json','w')); print(len(out),m.name,r['ok'],flush=True)
open(T,'wb').close()
