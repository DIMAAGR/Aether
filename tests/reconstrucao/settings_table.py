"""AET-249. Session settings, generation ownership and binding projection."""
import unittest

from .account_choice import counter, part
from .selecao import ROOT, pilot
from .wire_text import HARNESS


SETTINGS = ROOT / "src/subsystems/android/settings"


def generation():
    source = (SETTINGS / "generation.rs").read_text()
    return (
        "use std::{collections::BTreeMap,fs::File,io,sync::{Arc,atomic::{AtomicI32,Ordering}}};\n"
        + part(source, "const SLOTS:", "/// The writable mapping")
        + part(source, "pub(super) type Region", "impl Backing {")
        + r"""
struct Array([AtomicI32;SLOTS]);
impl Array{
    fn slot(&self,i:usize)->&AtomicI32{
        crate::SLOTS_READ.fetch_add(1,crate::Relaxed);
        &self.0[i]
    }
}
impl Backing{
    fn create()->io::Result<Self>{
        crate::CREATES.fetch_add(1,crate::Relaxed);
        Ok(Self{array:Array([const {AtomicI32::new(0)};SLOTS]),
            region:([42;36],Arc::new(File::open("pilot.rs")?))})
    }
}
"""
        + part(source, "impl Generations {", "\n#[cfg(test)]\nmod tests")
    )


COUNTERS = """
static SLOTS_READ:AtomicUsize=AtomicUsize::new(0);
static CREATES:AtomicUsize=AtomicUsize::new(0);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static ENTRY_GROW:AtomicUsize=AtomicUsize::new(0);
"""


def exercise(case):
    pilot(provider_source(case))


def provider_source(case, *, dispatch=False, generation_probe=""):
    # Fold the service boundary only for tests that exercise Binder replies.
    binder = SETTINGS.parent / "binder"
    limit = next(l for l in (binder / "parcel/mod.rs").read_text().splitlines() if "const MAX_PARCEL:" in l)
    mod = (SETTINGS / "mod.rs").read_text()
    table = (SETTINGS / "table.rs").read_text()
    table = (part(table, "use std::{", "    /// " + chr(96) + "SettingsState.readStateSyncLocked")
             + part(table, "    pub(super) fn prefix", "\n#[cfg(test)]"))
    table = table.replace('env!("CARGO_MANIFEST_DIR")', f'"{ROOT}"')
    table = counter(table, "fn get(&self, name: &str) -> Option<&[u16]> {", "LOOKUPS")
    core = (SETTINGS / "core_settings.rs").read_text()
    # Fold just the provider pieces used by this standalone fixture.
    retained = (SETTINGS / "retained.rs").read_text().replace("pub(super) fn ", "fn ")
    request = (SETTINGS / "request.rs").read_text().replace("pub(in super::super)", "pub(super)")
    # Private fixture types and these helpers share one module here.
    request = request.replace("pub(super) fn unanswered(", "fn unanswered(")
    request = request.replace("pub(super) fn reply(", "fn reply(")
    owner = (part(mod, "use bundle::Reply;", "#[cfg(test)]\nmod tests;")
             + part(retained, "impl Kept {", "    /// Single ordinary process")
             + retained[retained.index("    fn keys(&self"):]
             + part(request, "impl Table {", "impl Service for SettingsAuthority"))
    owner = owner.replace("let offsets = bundle::write(&mut reply, entries);",
                          "crate::ENTRY_GROW.store(crate::GROW.load(Relaxed),Relaxed);"
                          "let offsets = bundle::write(&mut reply, entries);")
    if dispatch:
        owner += request[request.index("impl Service for SettingsAuthority"):]
    return (HARNESS.split("const VALUES:")[0] + COUNTERS + limit + "\n"
          + f'#[path="{binder}/wire.rs"] pub(crate) mod wire;\n'
          + f'#[path="{binder}/kept.rs"] mod kept;\n'
          + f'#[allow(unfulfilled_lint_expectations)] #[path="{binder}/bundle/mod.rs"] pub(crate) mod bundle;\n'
          + r"""
use subsystems::android;
mod subsystems{pub mod android{
pub mod activity{pub mod bind{
    #[derive(Debug,PartialEq)] pub(crate) enum CoreSetting{Integer(i32),Float(f32),String(Vec<u16>)}
}}
pub mod binder{pub(crate) use crate::{bundle,wire};}
pub mod settings{
use crate::{Reader,Writer,bundle,LOOKUPS,CREATES,Relaxed,measured};
const NODE:u64=1;
const STATUS_CODE:u32=8;
trait Service{
    fn answer(&mut self,call:&Call<'_>)->Parcel;
    fn oneway(&mut self,call:&Call<'_>);
    fn reply_flags(&self,node:u64,code:u32)->u32;
}
struct Call<'a>{uid:u32,node:u64,code:u32,parcel:&'a [u8],objects:&'a [u64]}
enum SharedRegion{Settings([u8;36])}
struct Parcel{bytes:Vec<u8>, offsets:Vec<u64>,region:Option<SharedRegion>,file:Option<std::sync::Arc<std::fs::File>>}
impl Parcel{
    fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{Self{bytes,offsets,file:None,region:None}}
}
"""
          + "mod generation{\n" + generation() + generation_probe + "}\nmod table{\n" + table + "}\n"
          + "mod core_settings{\n" + core + "}\n" + owner
          + r"""
fn owner()->SettingsAuthority{
    SettingsAuthority::new(Store::default(), Box::new(|uid|(uid==10101).then_some(
        Caller{target_sdk:35,test_only:false,privileged:false})))
}
fn get(a:&mut SettingsAuthority,uid:u32,method:&str,key:&str,tracked:bool)->Result<Parcel,Refusal>{
    let mut w=Writer::default();
    w.interface(DESCRIPTOR).i32(4).string("settings").string(method).string(key);
    let mut extras=vec![];
    if tracked{extras.push((TRACK_GENERATION,Reply::String(None)));}
    bundle::write(&mut w,extras);
    a.call(&Call{uid,node:NODE,code:CALL,parcel:&w.bytes,objects:&[]})
}
""" + case + "\n}}}\nfn main(){android::settings::run()}")


class SettingsTable(unittest.TestCase):
    def test_slots(self):
        pilot("use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};\n" + COUNTERS
              + "mod generation{\n" + generation() + r"""
pub(super) fn run(){
    let mut g=Generations::default();
    assert!(g.track_with("missing",||Err(io::ErrorKind::Other.into())).is_none());
    assert!(g.backing.is_none() && g.indices.is_empty());
    let (i,n,(_,first))=g.track("").unwrap();assert_eq!((i,n),(0,1));
    for j in 1..SLOTS{
        let (i,n,(_,fd))=g.track(&j.to_string()).unwrap();
        assert_eq!((i,n),(j,1));
        assert!(Arc::ptr_eq(&fd,&first));
        assert_eq!(g.backing.as_ref().unwrap().array.0[j].load(Ordering::Acquire),1);
    }
    assert!(g.track("overflow").is_none());
    assert_eq!(g.indices.len(),SLOTS);
    g.backing.as_ref().unwrap().array.0[0].store(7,Ordering::Release);
    let (i,n,(_,fd))=g.track("").unwrap();
    assert_eq!((i,n),(0,7));assert!(Arc::ptr_eq(&fd,&first));
    let weak=Arc::downgrade(&first);drop((g,fd,first));assert!(weak.upgrade().is_none());
    assert_eq!(crate::CREATES.load(crate::Relaxed),1);
    let calls=crate::SLOTS_READ.load(crate::Relaxed);
    println!("slot calls {calls}");assert!(calls<=2*SLOTS+1);
}}
fn main(){generation::run()}
""")

    def test_lookup(self):
        exercise(r"""
pub(crate) fn run(){
    let mut a=owner();
    a.global.set("a_known_key","tiny");
    a.secure=Store::default();
    assert!(matches!(get(&mut a,10102,"GET_global","a_known_key",true),Err(Refusal::Database(..))));
    assert!(matches!(get(&mut a,10101,"GET_global","adb_disconnect_sessions_on_revoke",true),
        Err(Refusal::Exception(EX_SECURITY,_))));
    assert!(matches!(get(&mut a,10101,"GET_secure",ANDROID_ID,true),Err(Refusal::Database(..))));
    assert!(get(&mut a,10101,"GET_global","a_known_key",false).ok().unwrap().file.is_none());
    assert_eq!(CREATES.load(Relaxed),0);
    a.secure.set(ANDROID_ID,"fixture");
    let mut counts=vec![];
    for (method,key) in [("GET_global","a_known_key"),("GET_global","unset_1"),
                        ("GET_global","unset_2"),("GET_secure",ANDROID_ID)]{
        LOOKUPS.store(0,Relaxed);
        let p=get(&mut a,10101,method,key,true).ok().unwrap();
        counts.push(LOOKUPS.load(Relaxed));
        assert!(p.file.is_some());assert_eq!(p.offsets.len(),1);
        let (index,value)=match key{
            "a_known_key"=>(0,Some("tiny")),ANDROID_ID=>(0,Some("fixture")),_=>(1,None)
        };
        let units=value.map(|v|v.encode_utf16().collect::<Vec<_>>());
        let expected=SettingsAuthority::reply(Reply::String(units.as_deref()),
            Some((index,1,([42;36],p.file.unwrap()))));
        assert_eq!((p.bytes,p.offsets),(expected.bytes,expected.offsets));
    }
    assert_eq!(CREATES.load(Relaxed),2);assert!(a.keys[Table::System as usize].get().is_none());
    assert_eq!(counts,[1,1,1,1]);
}
""")

    def test_reply(self):
        exercise(r"""
pub(crate) fn run(){
    use std::sync::Arc;
    let fd=Arc::new(std::fs::File::open("pilot.rs").unwrap());
    let v=[0xd800,0,0x0041];
    for tracking in [false,true]{
        let t=tracking.then(|| (1023,7,([42;36],fd.clone())));
        crate::ENTRY_GROW.store(99,Relaxed);
        let (p,_)=measured(||SettingsAuthority::reply(Reply::String(Some(&v)),t));
        let grow=crate::ENTRY_GROW.load(Relaxed);
        let mut w=Writer::default();w.i32(0);
        let mut entries=vec![(VALUE,Reply::String(Some(&v)))];
        if tracking{
            entries.extend([(TRACK_GENERATION,Reply::IntArray),(GENERATION_INDEX,Reply::Integer(1023)),
                (GENERATION,Reply::Integer(7))]);
            assert!(Arc::ptr_eq(p.file.as_ref().unwrap(),&fd));
            assert!(matches!(p.region,Some(SharedRegion::Settings(label)) if label==[42;36]));
        }else{assert!(p.file.is_none() && p.region.is_none());}
        let offsets=bundle::write(&mut w,entries);
        assert_eq!(p.bytes,w.bytes);assert_eq!(p.offsets,offsets);
        assert_eq!(grow,0,"tracking={tracking}");
    }
    assert_eq!(Arc::strong_count(&fd),1);
}
""")

    def test_kept(self):
        exercise(r"""
fn put(a:&mut SettingsAuthority,method:&str,name:&str,value:Option<String>)->Option<Parcel>{
    let data=[(VALUE.to_owned(),value.map(bundle::Value::String).unwrap_or(bundle::Value::Null))];
    a.kept_reply(method,name,Some(&data))
}
pub(crate) fn run(){
    let mut a=owner();
    assert!(put(&mut a,"PUT_global","private",Some("v".into())).is_none());
    a.keep_for_itself();a.keep_for_itself();
    a.global.set("existing","v");
    for name in ["existing","device_provisioned"]{
        assert!(put(&mut a,"PUT_global",name,Some("x".into())).is_none());
    }
    let s="🙂".repeat(2048);
    assert!(put(&mut a,"PUT_secure","private",Some(s.clone())).is_some());
    assert!(put(&mut a,"PUT_secure","private",Some(s.clone()+"a")).is_none());
    let units=s.encode_utf16().collect::<Vec<_>>();
    let (p,c)=measured(||a.kept_reply("GET_secure","private",None).unwrap());
    let (e,d)=measured(||SettingsAuthority::reply(Reply::String(Some(&units)),None));
    assert_eq!(p.bytes,e.bytes);assert!(p.file.is_none());
    assert_eq!(a.kept_reply("GET_global","private",None).unwrap().bytes,
        SettingsAuthority::reply(Reply::String(None),None).bytes);
    for index in 1..KEPT_NAMES{
        assert!(put(&mut a,"PUT_global",&format!("new_{index}"),Some(String::new())).is_some());
    }
    let data=[(VALUE.to_owned(),bundle::Value::String(s))];
    let (denied,cost)=measured(||a.kept_reply("PUT_global","new",Some(&data)));
    assert!(denied.is_none());
    assert!(put(&mut a,"PUT_secure","private",Some("replaced".into())).is_some());
    assert!(put(&mut a,"PUT_secure","private",None).is_some());
    assert!(put(&mut a,"PUT_global","new",Some(String::new())).is_some());
    assert_eq!(a.kept.as_ref().unwrap().len(),KEPT_NAMES);
    assert_eq!(CREATES.load(Relaxed),0);
    println!("extra read allocations {}, rejected {cost:?}",c.0-d.0);
    assert_eq!((c,cost),(d,(0,0)));
}
""")

    def test_projection(self):
        exercise(r"""
pub(crate) fn run(){
    use crate::android::activity::bind::CoreSetting::{Float,Integer};
    let a=owner();let defaults=core_settings::image_defaults();
    let mut device=Store::default();let empty=Store::default();
    let (binding,(alloc,grow))=measured(||a.binding_settings(&empty,&empty,&device,&defaults).unwrap());
    assert_eq!(binding.core.len(),18);
    assert_eq!(binding.core[0],("widget__enable_cursor_drag_from_anywhere".into(),Integer(1)));
    assert_eq!(binding.core[17],("text__com.android.text.flags.fix_misaligned_context_menu".into(),Integer(1)));
    device.set("widget/CursorControlFeature__line_slop_ratio","bad");
    assert!(matches!(a.binding_settings(&empty,&empty,&device,&defaults),Err(e)
        if e.kind()==io::ErrorKind::Unsupported));
    device.set("device_config_overrides/widget:CursorControlFeature__line_slop_ratio","0.625");
    device.set("device_config_overrides/text:TextEditing__enable_new_context_menu","");
    device.set("text/com.android.text.flags.fix_misaligned_context_menu","false");
    device.set("input_native_boot/velocitytracker_strategy","valid");
    assert_eq!(device.velocity_tracker_strategy(),Some("valid".encode_utf16().collect::<Vec<_>>().as_slice()));
    let second=a.binding_settings(&empty,&empty,&device,&defaults).unwrap();
    let mut expected=binding.core;
    expected[6].1=Float(0.625);expected[11].1=Integer(0);expected[17].1=Integer(0);
    assert_eq!(second.core,expected);
    assert!(a.keys.iter().all(|k|k.get().is_none()));assert_eq!(CREATES.load(Relaxed),0);
    println!("empty projection alloc={alloc} grow={grow}");
    assert!(alloc<=40);
}
""")
