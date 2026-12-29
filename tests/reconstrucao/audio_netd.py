"""Local audio and network controls. No Binder peer, HAL, DNS or IP traffic."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

ANDROID = ROOT / "src/subsystems/android"
AUDIO = ANDROID / "audio"
NETD = ANDROID / "netd"
WIRE = (ANDROID / "binder/wire.rs").read_text().split("#[cfg(test)]")[0]
BINDER = FRESH_COUNTER + "const TYPE_FD:u32=0;mod wire {\n" + WIRE + "\n}\nuse wire::{Reader,Writer};\n"


class AudioNetd(unittest.TestCase):
    def test_groups(self):
        root = (AUDIO / "mod.rs").read_text()
        types = root[root.index("struct Strategy {"):root.index("#[derive(Debug, PartialEq)]\nenum Request")]
        module = (AUDIO / "attributes.rs").read_text().replace("pub(super) fn ", "fn ")
        groups = function(module, "write_volume_groups")
        probe = ".flat_map(|s| s.attributes)"
        self.assertEqual(groups.count(probe),1)
        groups = groups.replace(probe,probe + ".inspect(|_|{VISITS.fetch_add(1,Relaxed);})")
        pilot(BINDER + types + function(module, "write_attributes")
              + "\nmod strategies {\n" + (AUDIO / "strategies.rs").read_text() + "\n}\n"
              + groups + r'''
use strategies::STRATEGIES;
static VISITS:AtomicUsize=AtomicUsize::new(0);
fn main(){
    let mut got=Writer::default();
    got.i32(99);
    write_volume_groups(&mut got);
    let mut expected=Writer::default();
    expected.i32(99).i32(strategies::VOLUME_GROUPS.len() as i32);
    let all:Vec<_>=STRATEGIES.iter().flat_map(|s|s.attributes).collect();
    for &(id,name,stream) in strategies::VOLUME_GROUPS{
        let attrs:Vec<_>=all.iter().filter(|a|a.group==id).collect();
        expected.parcelable(|w|{
            w.i32(id).string(name).i32(attrs.len() as i32);
            for a in attrs {write_attributes(w,a);}
            w.i32(1).i32(stream);
        });
    }
    assert_eq!(got.bytes,expected.bytes);
    assert_eq!(VISITS.load(Relaxed),strategies::VOLUME_GROUPS.len()*all.len());
}
''')

    def test_identity(self):
        identity = (AUDIO / "identity.rs").read_text().split("#[cfg(test)]")[0]
        pilot(BINDER + r'''
use std::collections::BTreeMap;
type Key=(u64,u32,u32);
struct Client{sessions:identity::Sessions}
#[derive(Default)]
struct Clients(BTreeMap<Key,Client>);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
impl Clients {
    fn get_mut(&mut self,key:&Key)->Option<&mut Client>{
        LOOKUPS.fetch_add(1,Relaxed); self.0.get_mut(key)
    }
    fn iter_mut(&mut self)->impl Iterator<Item=(&Key,&mut Client)>{self.0.iter_mut()}
}
struct Call<'a>{node:u64,uid:u32,pid:u32,code:u32,objects:&'a[u64],parcel:&'a[u8]}
mod parameters{pub const NODE:u64=2;pub const DESCRIPTOR:&str="android.media.IAudioFlingerService";}
fn system_server(_: &Call<'_>)->bool{false}
fn app(c:&Call<'_>)->bool{c.uid==10001 && c.pid!=0}
mod identity {
''' + identity + r'''
pub fn count(s:&Sessions)->u32{s.0.get(&9).map_or(0,|n|n.get())}
}
fn main(){
    use identity::*;
    let mut ids=UniqueIds::new(1);
    let mut clients=Clients::default();
    let owner=(2,10001,7);
    clients.0.insert(owner,Client{sessions:Sessions::default()});
    let mut invoke=|clients:&mut Clients,code,pid,values:&[i32],live:bool|{
        let mut w=Writer::default();
        w.interface(parameters::DESCRIPTOR);
        for &v in values {w.i32(v);}
        let call=Call{node:2,uid:10001,pid,code,objects:&[],parcel:&w.bytes};
        answer(&call,live.then_some(&mut ids),clients).map(|w|w.bytes)
    };
    assert_eq!(invoke(&mut clients,ALLOCATE,0,&[1],true),Err(-1));
    assert_eq!(invoke(&mut clients,ALLOCATE,7,&[1],false),Err(-38));
    assert_eq!(invoke(&mut clients,ACQUIRE,7,&[9],true),Err(-22));
    assert_eq!(LOOKUPS.load(Relaxed),0);
    for (pid,id) in [(7,9i32),(8,17)]{
        assert_eq!(invoke(&mut clients,ALLOCATE,pid,&[1],true).unwrap(),[0i32.to_le_bytes(),id.to_le_bytes()].concat());
    }
    let allocated=LOOKUPS.swap(0,Relaxed);
    for (code,pid,refs) in [(ACQUIRE,7,1),(ACQUIRE,7,2),(RELEASE,8,2),(RELEASE,7,1),(RELEASE,7,0)]{
        let args:&[i32]=if code==ACQUIRE{&[9,7,10001]}else{&[9,7]};
        assert_eq!(invoke(&mut clients,code,pid,args,true).unwrap(),[0;4]);
        assert_eq!(count(&clients.0[&owner].sessions),refs);
    }
    assert_eq!(LOOKUPS.load(Relaxed),5);
    assert_eq!(allocated,0);
}
''')

    def test_query(self):
        apps = (NETD / "apps.rs").read_text()
        answer = function(apps,"answer_query")
        limit = next(line for line in apps.splitlines() if line.startswith("const MAX_QUERY:"))
        pilot(FRESH_COUNTER + limit + answer + r'''
use std::io::{self,Read,Write,ErrorKind};
static QUESTIONS:AtomicUsize=AtomicUsize::new(0);
fn resolve(question:&str)->Option<Vec<u8>>{
    QUESTIONS.fetch_add(1,Relaxed);
    (question=="ok").then(||b"222\0\0\0\0\0".to_vec())
}
struct UnixStream<'a>{input:&'a[u8],chunk:usize,output:Vec<u8>,fail_read:bool,fail_write:bool}
impl Read for UnixStream<'_>{
    fn read(&mut self,b:&mut [u8])->io::Result<usize>{
        assert_eq!(b.len(),256);
        if self.fail_read{return Err(ErrorKind::Interrupted.into())}
        let n=b.len().min(self.chunk);
        self.input.read(&mut b[..n])
    }
}
impl Write for UnixStream<'_>{
    fn write(&mut self,b:&[u8])->io::Result<usize>{
        if self.fail_write{return Err(ErrorKind::BrokenPipe.into())}
        self.output.write(&b[..b.len().min(2)])
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
fn main(){
    let mut worst=0;
    let mut exact=[b'q';1024];exact[1023]=0;
    let mut extra=[b'q';1025];extra[1024]=0;
    let failed=&b"401\0\0\0\0\0"[..];
    for (input,chunk,calls,output) in [
        (&b"bad\0"[..],1,1,failed), (b"\xff\0",2,0,failed),(&exact,256,1,failed),
        (&extra,256,0,b""), (b"ok\0",1,1,b"222\0\0\0\0\0"), (b"xx",1,0,b""),
        (b"xx\0yy\0",256,1,failed),(b"",8,0,b"")] {
        let mut c=UnixStream{input,chunk,output:Vec::with_capacity(8),fail_read:false,fail_write:false};
        QUESTIONS.store(0,Relaxed);
        FRESH.store(0,Relaxed);
        answer_query(&mut c).unwrap();
        let cost=FRESH.load(Relaxed);
        assert_eq!(QUESTIONS.load(Relaxed),calls);
        assert_eq!(c.output,output);
        if output==failed{worst=worst.max(cost)}
    }
    let mut c=UnixStream{input:b"bad\0",chunk:2,output:vec![],fail_read:true,fail_write:true};
    assert_eq!(answer_query(&mut c).unwrap_err().kind(),ErrorKind::Interrupted);
    c.fail_read=false;
    assert_eq!(answer_query(&mut c).unwrap_err().kind(),ErrorKind::BrokenPipe);
    assert_eq!(worst,0);
}
''')

    def test_keys(self):
        control = (NETD / "control.rs").read_text()
        pilot(FRESH_COUNTER + function(control,"next_key") + r'''
use std::{cmp::Ordering,collections::BTreeMap,io};
#[derive(Clone,Copy,Eq,PartialEq)]
struct Key(u64);
impl From<Key> for u64 {fn from(k:Key)->Self{k.0}}
static COMPS:AtomicUsize=AtomicUsize::new(0);
impl Ord for Key{
    fn cmp(&self,o:&Self)->Ordering{COMPS.fetch_add(1,Relaxed);self.0.cmp(&o.0)}
}
impl PartialOrd for Key{fn partial_cmp(&self,o:&Self)->Option<Ordering>{Some(self.cmp(o))}}
fn main(){
    let mut map:BTreeMap<u32,()>=BTreeMap::new();
    assert_eq!(next_key(&map,None).unwrap_err().kind(),io::ErrorKind::NotFound);
    for id in [0,4,u32::MAX]{map.insert(id,());}
    assert_eq!(next_key(&map,None).unwrap(),0);
    assert_eq!(next_key(&map,Some(0)).unwrap(),4);
    assert_eq!(next_key(&map,Some(4)).unwrap(),u32::MAX as u64);
    assert_eq!(next_key(&map,Some(u32::MAX)).unwrap_err().kind(),io::ErrorKind::NotFound);
    map.remove(&4);
    assert_eq!(next_key(&map,Some(4)).unwrap(),0);
    let mut keys:BTreeMap<_,_>=(1..4000).map(|i|(Key(i*2),())).collect();
    keys.insert(Key(u64::MAX),());
    assert_eq!(next_key(&keys,Some(Key(0))).unwrap(),2);
    assert_eq!(next_key(&keys,Some(Key(7998))).unwrap(),u64::MAX);
    let cursor=Key(7970);
    COMPS.store(0,Relaxed);
    let oracle=keys.range(cursor..).nth(1).unwrap().0.0;
    let budget=COMPS.swap(0,Relaxed);
    assert_eq!(next_key(&keys,Some(cursor)).unwrap(),oracle);
    let actual=COMPS.load(Relaxed);
    assert!(actual<=budget+1,"comparisons={actual} budget={budget}");
}
''')
