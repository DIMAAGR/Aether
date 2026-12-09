import sys,glob,re
ap,cap=sys.argv[1],sys.argv[2]
rel={}
for f in glob.glob(f'{ap}/**/*.textproto',recursive=True):
    for m in re.finditer(r'package:\s*"([^"]+)"\s*name:\s*"([^"]+)"\s*state:\s*(\w+)(?:\s*permission:\s*(\w+))?',open(f).read()):
        rel[f'{m.group(1)}.{m.group(2)}']=(m.group(3),m.group(4))
def varint(b,i):
    r=s=0
    while True:
        c=b[i];i+=1;r|=(c&0x7f)<<s;s+=7
        if c<0x80:return r,i
def msgs(b):
    i=0;out=[]
    while i<len(b):
        k,i=varint(b,i);f,w=k>>3,k&7
        if w==0:v,i=varint(b,i)
        elif w==2:
            l,i=varint(b,i);v=b[i:i+l];i+=l
        elif w==5:v=b[i:i+4];i+=4
        else:v=b[i:i+8];i+=8
        out.append((f,w,v))
    return out
STATE={1:'ENABLED',2:'DISABLED'};PERM={1:'READ_ONLY',2:'READ_WRITE'}
for mod in ('permission','adservices'):
    flags=[]
    for f,w,v in msgs(open(f'{cap}/{mod}/payload/etc/aconfig_flags.pb','rb').read()):
        if f==1:
            d={}
            for f2,w2,v2 in msgs(v):
                if w2==2 and f2 in (1,2): d[f2]=v2.decode()
                elif w2==0 and f2 in (6,7): d[f2]=v2
            flags.append(d)
    c={'same':0,'differs':0,'default':0};bad=[]
    for d in flags:
        k=f'{d[1]}.{d[2]}';g=STATE[d[6]]
        r=rel.get(k)
        if r is None:
            c['default']+=1
            if g!='DISABLED': bad.append((k,g,'r1 sem valor de release'))
        elif r[0]==g: c['same']+=1
        else: c['differs']+=1; bad.append((k,g,r))
    print(mod, len(flags), c, 'perms', sorted({PERM[d[7]] for d in flags}), 'divergentes:', bad)
