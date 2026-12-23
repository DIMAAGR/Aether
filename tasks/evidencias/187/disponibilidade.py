import subprocess
import concurrent.futures as c, urllib.request, urllib.error, re, html
A='''A com.google.android.calculator
A com.google.android.deskclock
A com.google.android.calendar
A com.google.android.contacts
A com.google.android.keep
A com.google.android.apps.nbu.files
A com.google.android.apps.tasks
A com.google.android.apps.translate
A com.google.android.apps.authenticator2
A com.google.android.inputmethod.latin
B com.google.android.gm
B com.google.android.apps.docs
B com.google.android.apps.docs.editors.docs
B com.google.android.apps.docs.editors.sheets
B com.google.android.apps.docs.editors.slides
B com.google.android.apps.photos
B com.google.android.apps.subscriptions.red
B com.google.android.apps.classroom
B com.google.android.apps.dynamite
B com.google.android.apps.magazines
C com.google.android.youtube
C com.google.android.apps.youtube.music
C com.google.android.apps.youtube.creator
C com.google.android.apps.youtube.kids
C com.google.android.videos
C com.google.android.apps.books
C com.google.android.apps.cultural
D com.google.android.apps.maps
D com.google.android.apps.mapslite
D com.google.earth
D com.waze
D com.google.android.street
E com.android.chrome
E com.google.android.googlequicksearchbox
E com.google.android.apps.bard
E com.google.ar.lens
E com.google.android.apps.googleassistant
E com.google.android.apps.labs.language.tailwind
F com.google.android.apps.tachyon
F com.google.android.apps.messaging
F com.google.android.dialer
F com.google.android.apps.chromecast.app
F com.google.android.apps.adm
F com.google.android.apps.fitness
F com.fitbit.FitbitMobile
F com.google.android.projection.gearhead
G com.google.android.gms
G com.android.vending
G com.google.android.gsf
G com.google.android.play.games
G com.google.android.apps.walletnfcrel
G com.google.android.webview'''.split('\n')
def get(row):
    g,p=row.split()
    r=subprocess.run(['curl','-sSL','--max-time','40','-A','generic-client','-w','\n%{http_code}',f'https://play.google.com/store/apps/details?id={p}&hl=en&gl=US'],capture_output=True)
    t,_,k=r.stdout.decode(errors='replace').rpartition('\n')
    n=re.search(r'<title[^>]*>(.*?) - Apps on Google Play',t); d=re.search(r'Updated on</div><div[^>]*>([^<]*)',t)
    return g,p,k,html.unescape(n[1]) if n else '',d[1] if d else ''
with c.ThreadPoolExecutor(4) as x:
    for r in x.map(get,A): print('\t'.join(r))
