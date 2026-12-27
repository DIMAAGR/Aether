# Stages of one token request, from the logs of both sessions. Prints times only.
import re,sys,os,glob
D='target/differential/'
def sec(t): h,m,s=t.split(':'); return int(h)*3600+int(m)*60+float(s)
def find(f,p):
    for l in open(f,errors='replace'):
        m=re.match(r'12-27 (\S+)',l)
        if m and re.search(p,l): return sec(m[1])
probe=g=None
for d in sorted(glob.glob(D+'activity-*/'),key=os.path.getmtime)[-3:]:
    if os.path.exists(d+'companion-2.stderr'): g=d
    elif os.path.exists(d+'activity-probe.stderr') and find(d+'activity-probe.stderr','GoogleAccountProbe'): probe=d
req=find(probe+'activity-probe.stderr','seen after'); end=find(probe+'activity-probe.stderr','token failed|token=')
A=g+'authority.stderr'; us=lambda p:next(int(re.search(r'us=(\d+)',l)[1])/1e6 for l in open(A) if re.search(p,l))
c=g+'companion-2.stderr'; m=g+'activity-probe.stderr'; any_='.'
auth=find(c,'getAuthToken: Account'); t0=auth-us(r'name=account code=1 ')
pts=[('pedido',req),('sessão existe',t0),('installd pronto',t0+us('name=installd')),('ART do 1º processo',find(m,any_)),('app do 1º pronto',find(m,'Installing application')),('ART do 2º processo',find(c,any_)),('app do 2º pronto',find(c,'Installing application')),('microG recebe',find(c,'hasFeatures')),('sai para a rede',find(c,'-- Request --')),('resposta do Google',find(c,'Error was')),('app recebe',end)]
pts=[x for x in pts if x[1] is not None]  # a process that did not start has none
print('\t'.join(f'{b[0]}={b[1]-a[1]:.2f}' for a,b in zip(pts,pts[1:])),f'\tTOTAL={end-req:.2f}')
