"""AET-249. Exercise the actual pre-transfer window, provider and profile decisions."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot


def check(body):
    binder = ROOT / "src/subsystems/android/binder"
    domain = ((binder / "domain/request.rs").read_text().replace("pub(in super::super)", "pub(super)")
              + (binder / "domain/authorization.rs").read_text().replace("pub(super) fn ", "fn "))
    call = domain[domain.index("    pub(super) fn send_call("):domain.index("    pub(super) fn send_reply(")]
    block = call[call.index("        // Hosted ISurfaceComposer"):call.index("        source.settings_read =")]
    helpers = []
    for name in ("window_peers", "activity_region_peers", "window_add", "provider_file", "profile_request"):
        source = function(domain, name)
        if name in ("window_peers", "activity_region_peers"):
            counter = "WINDOW" if name == "window_peers" else "REGION"
            source = source.replace("{", "{ " + counter + ".fetch_add(1,Relaxed);", 1)
        helpers.append(source)
    wire = (binder / "wire.rs").read_text().split("#[cfg(test)]")[0]
    marker = "pub(crate) fn interface(&mut self, descriptor: &str) -> io::Result<()> {"
    assert wire.count(marker) == 1
    wire = wire.replace(marker, marker + " super::READ.fetch_add(1,super::Relaxed);")
    pilot(r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static WINDOW:AtomicUsize=AtomicUsize::new(0);
static REGION:AtomicUsize=AtomicUsize::new(0);
static READ:AtomicUsize=AtomicUsize::new(0);
fn counters()->[usize;3] {[WINDOW.swap(0,Relaxed),REGION.swap(0,Relaxed),READ.swap(0,Relaxed)]}
const TYPE_FD:u32=0x6664_2a85;
mod wire {
""" + wire + r"""
}
mod parcel {pub const ONE_WAY:u32=1;}
mod domain {
use super::*;
use std::io::ErrorKind;
pub type AdmittedApp=u8;
#[derive(Clone,Copy,Debug)]
pub enum FixturePrincipal {SystemServer,SystemUi,HomeProbe,ActivityProbe,VisualProbe(u8),
    HostedActivity(u8),SurfaceFlinger}
impl FixturePrincipal {
    pub fn name(self)->&'static str {
        use FixturePrincipal::*;
        match self {ActivityProbe=>"probe", VisualProbe(7)=>"visual", HomeProbe=>"home", _=>"other"}
    }
}
pub struct Endpoint {pub principal:FixturePrincipal}
pub struct Authority {pub hosted_windows:Option<AdmittedApp>}
pub struct Node {pub binder:u64}
pub struct Parcel {pub bytes:Vec<u8>,pub offsets:Vec<u64>,pub file:Option<()>,pub local:bool}
impl Parcel {
    fn local_export(&self,offset:u64)->bool {assert_eq!(offset,24);self.local}
}
struct Caller {window_add:bool,provider_file:bool,profile_request:bool}
""" + "\n".join(helpers) + r"""
impl Authority {
    pub fn scope(&self, endpoint:Endpoint,target:Endpoint,node:Node,code:u32,flags:u32,
                 parcel:&Parcel)->Result<[bool;3],ErrorKind>{
        let mut source=Caller{window_add:true,provider_file:true,profile_request:true};
""" + block + r"""
        Ok([source.window_add,source.provider_file,source.profile_request])
    }
}
}
use domain::{*,FixturePrincipal::*};
fn data(desc:&str, name:&str)->Vec<u8>{
    let mut w=wire::Writer::default();
    w.interface(desc);
    if !name.is_empty() {w.string(name);}
    w.bytes
}
fn call(hosted:Option<u8>,from:FixturePrincipal,to:FixturePrincipal,node:u64,
        code:u32,flags:u32,bytes:&[u8],objects:usize,file:bool,local:bool)
        ->Result<[bool;3],std::io::ErrorKind>{
    let p=Parcel{bytes:bytes.to_vec(),offsets:(0..objects as u64).map(|i|24*i).collect(),
        file:file.then_some(()),local};
    Authority{hosted_windows:hosted}.scope(Endpoint{principal:from},Endpoint{principal:to},
                                            Node{binder:node},code,flags,&p)
}
fn main(){
    use std::io::ErrorKind::PermissionDenied;
    let app=VisualProbe(7);
""" + body + "\n}")


class BinderDomain(unittest.TestCase):
    def test_window_cost(self):
        check(r"""
    let none:Result<[bool;3],std::io::ErrorKind>=Ok([false;3]);
    let owner=HostedActivity(7);
    let window=data("android.view.IWindowSession","");
    let provider=data("android.content.IContentProvider","");
    let mut visits=Vec::new();
    for (code,flags,n) in [(77,0,0),(8,1,2),(8,0,1),(8,0,2),(2,1,0),(2,0,0)] {
        let expected=if code==2 && flags==0 {Ok([true,false,false])}else{none};
        assert_eq!(call(Some(7),app,SurfaceFlinger,3,code,flags,&window,n,false,true),expected);
        visits.push(counters());
    }
    for (code,flags) in [(77,0),(14,1),(14,0)] {
        let expected=if code==14 && flags==0 {Ok([false,true,false])}else{none};
        assert_eq!(call(Some(7),owner,app,1,code,flags,&provider,0,false,true),expected);
        visits.push(counters());
    }
    eprintln!("window, region, descriptors {visits:?}");
    assert_eq!(visits,[[0;3],[0;3],[0;3],[1,0,0],[0;3],[1,0,1],[0;3],[0;3],[0,1,1]]);
""")

    def test_profile_cost(self):
        check(r"""
    let mut reads=vec![];
    for (client,name,ok) in [(HomeProbe,"home",false),(ActivityProbe,"probe",true),
                              (app,"visual",true),(app,"probe",false)]{
        let bytes=data("android.view.IGraphicsStats",name);
        assert_eq!(call(None,client,SystemServer,3,1,0,&bytes,1,false,true),Ok([false,false,ok]));
        reads.push(counters()[2]);
    }
    eprintln!("profile descriptors {reads:?}");
    assert_eq!(reads,[0,1,1,1]);
""")

    def test_call_scope(self):
        check(r"""
    let none:Result<[bool;3],std::io::ErrorKind>=Ok([false;3]);
    let owner=HostedActivity(7);
    let window=data("android.view.IWindowSession","");
    let provider=data("android.content.IContentProvider","");
    for plan in [None,Some(7),Some(8)] {
        for target in [SystemServer,SurfaceFlinger] {
            for flags in [0,1,16,17] {
                let hosted=plan==Some(7) && matches!(target,SurfaceFlinger);
                let pair=hosted || (plan.is_none() && matches!(target,SystemServer));
                let sync=flags&1==0;
                for binder in [2,3] {
                    for n in 0..=3 {
                        for local in [false,true] {
                            let refused=hosted && sync && binder==3 && n==2 && !local;
                            assert_eq!(call(plan,app,target,binder,8,flags,&window,n,false,local),
                                if refused {Err(PermissionDenied)}else{none});
                        }
                    }
                }
                for end in 0..=window.len() {
                    assert_eq!(call(plan,app,target,2,2,flags,&window[..end],0,false,true),
                        Ok([pair && sync && end==window.len(),false,false]));
                }
            }
        }
    }
    for end in 0..=provider.len(){
        assert_eq!(call(None,owner,app,0,14,16,&provider[..end],0,false,true),
            Ok([false,end==provider.len(),false]));
    }
    assert_eq!(call(None,owner,VisualProbe(8),0,14,0,&provider,0,false,true),none);
    assert_eq!(call(None,app,owner,0,14,0,&provider,0,false,true),none);
    let profile=data("android.view.IGraphicsStats","visual");
    for end in 0..=profile.len(){
        for (flags,count,file) in [(0,1,false),(1,1,false),(0,2,false),(0,1,true)] {
            assert_eq!(call(None,app,SystemServer,3,1,flags,&profile[..end],count,file,true),
                Ok([false,false,end==profile.len() && flags==0 && count==1 && !file]));
        }
    }
    assert_eq!(call(None,app,SystemServer,3,1,0,&window,1,false,true),none);
""")
