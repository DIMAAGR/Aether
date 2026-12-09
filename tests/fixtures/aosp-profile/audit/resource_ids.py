import sys,struct,zipfile,re,subprocess,collections
import os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import dexapi
jar,aosp_res,google_res,aapt2=sys.argv[1:5]
def svals(b,off):
    out=[];n,i=dexapi.uleb(b,off)
    for _ in range(n):
        h=b[i];i+=1;t=h&0x1f;a=h>>5
        if t in (0x04,0x06,0x02,0x03,0x10,0x11,0x17,0x18,0x19,0x1a,0x1b,0x1c,0x00):
            if t==0x1c:  # array
                raise ValueError
            sz=a+1; v=int.from_bytes(b[i:i+sz],'little',signed=(t in (0x00,0x02,0x04,0x06)));i+=sz
            out.append(v if t in (0x04,0x06) else None)
        elif t==0x1e: out.append(None)
        elif t==0x1f: out.append(None)
        else:
            sz=a+1;i+=sz;out.append(None)
    return out
R={}
with zipfile.ZipFile(jar) as z:
    for name in z.namelist():
        if not re.fullmatch(r'classes\d*\.dex',name):continue
        b=z.read(name)
        (si,so,ti,to,pi,po,fi,fo,mi,mo,ci,co)=struct.unpack_from('<12I',b,0x38)
        strs=lambda k: dexapi.mutf8(b,struct.unpack_from('<I',b,so+4*k)[0])
        types=[strs(struct.unpack_from('<I',b,to+4*k)[0]) for k in range(ti)]
        for k in range(ci):
            cidx,acc,_,_,_,_,data,sv=struct.unpack_from('<8I',b,co+32*k)
            c=types[cidx]
            if not c.startswith('Lcom/android/internal/R$') or not data or not sv: continue
            sf,i=dexapi.uleb(b,data); _,i=dexapi.uleb(b,i);_,i=dexapi.uleb(b,i);_,i=dexapi.uleb(b,i)
            idx=0;names=[]
            for _ in range(sf):
                d,i=dexapi.uleb(b,i);idx+=d;_,i=dexapi.uleb(b,i)
                fcls,ftype,fname=struct.unpack_from('<HHI',b,fo+8*idx);names.append((strs(fname),types[ftype]))
            try: vals=svals(b,sv)
            except ValueError: continue
            typ=c[len('Lcom/android/internal/R$'):-1]
            for (n,t),v in zip(names,vals):
                if t=='I' and v is not None: R[(typ,n)]=v & 0xffffffff
def table(apk):
    out=subprocess.run([aapt2,'dump','resources',apk],capture_output=True,text=True).stdout
    t={};typ=None
    for line in out.splitlines():
        m=re.match(r'\s*type (\S+) id=',line)
        if m: typ=m.group(1).lstrip('^').replace('attr-private','attr');continue
        m=re.match(r'\s*resource 0x([0-9a-f]{8}) (\S+)',line)
        if m and typ: t[(typ,re.sub(r'[.:]','_',m.group(2).split('/',1)[-1]))]=int(m.group(1),16)
    return t
A=table(aosp_res);G=table(google_res)
def cmp(T,label):
    ok=miss=diff=0;ex=collections.Counter();samples=[]
    for (typ,n),v in R.items():
        if typ=='styleable' or v==0: continue
        k=(typ,n)
        if k not in T: miss+=1;ex[typ]+=1;samples.append(('missing',typ,n,hex(v)))
        elif T[k]!=v: diff+=1;samples.append(('id',typ,n,hex(v),hex(T[k])))
        else: ok+=1
    print(f'{label}: R_fields={len([k for k in R if k[0]!="styleable"])} same={ok} different_id={diff} missing={miss}')
    return samples
cmp(G,'google framework-res (controle)')
s=cmp(A,'aosp r1 framework-res')
c=collections.Counter(x[0]+':'+x[1] for x in s);print(c.most_common(12))
for x in s[:15]:print(' ',x)
