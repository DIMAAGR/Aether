"""AET-249. Synthetic Android inputs, private stream pairs and isolated allocation counters."""
import unittest

from .account_choice import counter, part
from .properties_area import METER
from .bundle import bundle_source
from .selecao import ROOT, function, pilot
from .settings_table import exercise
from .unix_retire import module


ANDROID = ROOT / "src/subsystems/android"


def production(name):
    return (ANDROID / (name + ".rs")).read_text().split("\n#[cfg(test)]\nmod tests")[0]


def xml():
    return (production("binary_xml").replace('#[cfg(feature = "keystore")]', '')
            .replace('#[cfg(any(test, feature = "keystore"))]', ''))


def web(body):
    src = production("web/mod").replace("pub(crate) mod provider;", "")
    src = counter(src, "fn encode(&self) -> Vec<u8> {", "ENCODE")
    pilot(METER + r"""
static ENCODE:AtomicUsize=AtomicUsize::new(0);
mod platforms{""" + module() + r"""pub mod fd_events{
    pub struct Interest<'a>{pub fd:std::os::fd::BorrowedFd<'a>,pub read:bool,pub write:bool}
    pub struct Ready{pub read:bool,pub hangup:bool,pub error:bool}
    pub fn poll_one(_:Interest<'_>,_:Option<std::time::Duration>)->std::io::Result<Ready>{unreachable!()}
}}
mod web{
""" + src + r"""
fn message()->Piece{Piece{kind:4,page:11,request:8,more:false,text:"é".into()}}
fn wait_for(f:impl Fn()->bool){
    let end=std::time::Instant::now()+std::time::Duration::from_secs(3);
    while !f(){assert!(std::time::Instant::now()<end,"writer did not drain");std::thread::yield_now()}
}
pub fn run(){
""" + body + "\n}}\nfn main(){web::run()}\n")


class AndroidInputs(unittest.TestCase):
    def test_intent(self):
        binder = ANDROID / "binder"
        bundle = counter(bundle_source(binder),
                         "pub(crate) fn asked_entries(&self) -> io::Result<Vec<(String, Extra<'_>)>> {", "ASK")
        limit = next(l for l in (binder / "parcel/mod.rs").read_text().splitlines() if "const MAX_PARCEL:" in l)
        pilot(METER + limit + "\n"
              + f'#[path="{binder}/wire.rs"] pub mod wire;\n'
              + f'#[path="{binder}/kept.rs"] mod kept;\n'
              + '#[allow(unfulfilled_lint_expectations)] pub mod bundle {\n' + bundle + '\n}\n'
              + f'#[path="{ANDROID}/intent/mod.rs"] mod intent;\n' + r"""
mod subsystems{pub mod android{pub mod binder{pub use crate::{wire,bundle};}}}
static ASK:AtomicUsize=AtomicUsize::new(0);
use wire::{Reader,Writer};
use intent::{Intent,HostRequest};
fn main(){
    let mut w=Writer::default();
    w.i32(1).string("android.intent.extra.TEXT").i32(0).string("sample");
    let extras=bundle::PrivateExtras::from_body_with_objects(&w.bytes,&[]).unwrap();
    let mut ask=Intent{action:Some("android.intent.action.OTHER".into()),extras:Some(extras),
        mime_type:Some("text/plain".into()),..Default::default()};
    assert!(ask.host_request().is_none());
    let skipped=ASK.load(Relaxed);
    ask.action=Some("android.intent.action.SEND".into());
    assert_eq!(ask.host_request(),Some(HostRequest::Share(Some("sample".into()),vec![])));
    ask.write(&mut Writer::default());
    let mut full=Writer::default();ask.write(&mut full);
    full.bytes.truncate(full.bytes.len()-8);
    assert!(Intent::read_activity(&mut Reader::new(&full.bytes)).is_err());
    ask.extras=None;ask.categories=vec!["BB".into()];
    let mut wire=Writer{bytes:Vec::with_capacity(512)};
    let (_,cost)=measured(||ask.write(&mut wire));
    assert_eq!(Intent::read_activity(&mut Reader::new(&wire.bytes)).unwrap(),ask);
    for values in [["BB","Aa","A"],["Aa","BB","A"]]{
        ask.categories=values.map(String::from).into();
        wire.bytes.clear();ask.write(&mut wire);
        let read=Intent::read_activity(&mut Reader::new(&wire.bytes)).unwrap();
        assert_eq!(read.categories,["A",values[0],values[1]]);
    }
    println!("irrelevant projections {skipped} single category {cost:?}");
    assert_eq!((skipped,cost.0),(0,0));
}
""")

    def test_xml(self):
        src = xml()
        writer = part(src,"pub(super) fn intern<'a>(", "\n}")
        for op in ["get","insert","entry"]:
            writer = writer.replace("strings."+op+"(", "access(strings)."+op+"(")
        # Count only writer map searches, with the original borrowed map.
        writer = writer.replace("access(strings).insert(text, strings.len() as u16);",
                                "{let n=strings.len() as u16;access(strings).insert(text,n);}")
        original = part(src,"pub(super) fn intern<'a>(", "\n}")
        pilot(METER + "mod xml{\n" + src.replace(original,writer) + r"""
fn access<'a,'b>(map:&'a mut BTreeMap<&'b[u8],u16>)->&'a mut BTreeMap<&'b[u8],u16>{
    crate::LOOKUPS.fetch_add(1,crate::Relaxed);map
}
}
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
fn doc(id:&str)->Vec<u8>{
    let mut bytes=b"ABX\0\x10".to_vec();let mut keys=Default::default();
    for (op,key,value) in [(0x32,"package-state",None),(0x2f,"packageName",Some("p")),
            (0x2f,"id",Some(id)),(0x33,"package-state",None)]{
        bytes.push(op);xml::intern(&mut keys,&mut bytes,key.as_bytes()).unwrap();
        if let Some(v)=value{bytes.extend((v.len() as u16).to_be_bytes());bytes.extend(v.as_bytes());}
    }
    bytes.push(0x11);bytes
}
fn main(){
    let mut keys=Default::default();let mut out=vec![];
    for k in [b"A",b"A",b"B"]{xml::intern(&mut keys,&mut out,k).unwrap()}
    let lookups=LOOKUPS.load(Relaxed);
    assert_eq!(out,b"\xff\xff\0\x01A\0\0\xff\xff\0\x01B");
    let bytes=doc("0123456789abcdef");
    let (ids,cost)=measured(||xml::domain_ids(&bytes).unwrap());
    assert_eq!(ids[b"p".as_slice()],0x0123456789abcdefu128.to_be_bytes());
    for id in ["0123-456789abcdef","+123456789abcdef","0-123-456789abcdef-"]{
        assert_eq!(xml::domain_ids(&doc(id)).unwrap(),ids);
    }
    for bad in ["","nothex","fffffffffffffffffffffffffffffffff"]{
        assert!(xml::domain_ids(&doc(bad)).is_err());
    }
    let mut twice=bytes.clone();twice.pop();twice.extend_from_slice(&bytes[5..]);
    assert!(xml::domain_ids(&twice).is_err());
    println!("map operations {lookups}, domain {cost:?}");
    assert_eq!((lookups,cost.0),(3,2));
}
""")

    def test_user(self):
        source = production("user_settings")
        compare = part(source,"fn changed_names(", "\n}")
        for name in ("before","after"):
            for op in ("get","contains_key"):
                compare = compare.replace(name+"."+op+"(", "counted(&"+name+")."+op+"(")
        source = source.replace(part(source,"fn changed_names(", "\n}"),compare)
        source = source.replace("old != Some(row)", "{crate::COMPARE.fetch_add(1,crate::Relaxed);old != Some(row)}")
        pilot(METER + "mod binary_xml{\n" + xml() + "\n}\nmod user{\n" + source + r"""
fn counted<'a,'b>(r:&'a Records<'b>)->&'a Records<'b>{
    crate::LOOKUPS.fetch_add(1,crate::Relaxed);r
}
fn data(rows:&[(&str,&str)])->Vec<u8>{
    let mut bytes=b"ABX\0\x10".to_vec();let mut keys=Default::default();
    for &(name,val) in rows{
        bytes.push(0x32);crate::binary_xml::intern(&mut keys,&mut bytes,b"setting").unwrap();
        for (key,text) in [("name",name),("package","android"),("value",val)]{
            bytes.push(0x2f);crate::binary_xml::intern(&mut keys,&mut bytes,key.as_bytes()).unwrap();
            bytes.extend((text.len() as u16).to_be_bytes());bytes.extend(text.as_bytes());
        }
        bytes.push(0x33);crate::binary_xml::intern(&mut keys,&mut bytes,b"setting").unwrap();
    }
    bytes.push(0x11);bytes
}
pub fn run(){
    let valid=data(&[("volume_music","5")]);
    let (_,base)=crate::measured(||named_records(&valid,b"setting",None).unwrap());
    let (_,extra)=crate::measured(||audio(&valid).unwrap());
    assert!(audio(&data(&[("volume_music","6")])).is_err());
    assert!(audio(&data(&[("volume_music","5"),("volume_music_usb_headset","3")])).is_err());
    let mut all=vec![("volume_music","5"),("volume_music_usb_headset","3")];
    for name in ["volume_music_ble_broadcast","volume_music_bt_a2dp_hp","volume_music_bt_a2dp","volume_music_ble_headset"]{
        all.push((name,"2"));
    }
    audio(&data(&all)).unwrap();all.push(("volume_music_custom","2"));
    assert!(audio(&data(&all)).is_err());
    let first=data(&[("android_id","same"),("hidden!","old"),("key","left")]);
    let second=data(&[("android_id","same"),("hidden!","new"),("key","right")]);
    assert_eq!(changed_names(&first,&second).unwrap(),"<unnamed>,key");
    let queries=crate::LOOKUPS.load(crate::Relaxed);
    assert_eq!(changed_names(&first,&first).unwrap(),"<layout>");
    let p=Previous::capture(first.clone()).unwrap();
    assert!(p.verify(&second,false,"").is_err());assert!(p.verify(&first,false,"").unwrap().is_empty());
    let mut same=secure(&first).unwrap();
    for (key,value) in DEFAULTS{
        let mut row=Attributes::new();
        for (k,v) in [(b"name".as_slice(),key),(b"id",b"1"),(b"package",b"android")]{row.insert(k,(2,v));}
        if let Some(v)=value{row.insert(b"value",(2,v));row.insert(b"defaultValue",(2,v));row.insert(b"defaultSysSet",(12,b""));}
        same.insert(key,row);
    }
    assert!(provision(&same,&same,"").unwrap().is_empty());
    let comparisons=crate::COMPARE.load(crate::Relaxed);
    println!("audio {base:?}->{extra:?}, common row queries {queries}, comparisons {comparisons}");
    assert_eq!(extra,base);assert!(queries<=6);assert!(comparisons<=same.len());
}
}
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static COMPARE:AtomicUsize=AtomicUsize::new(0);
fn main(){user::run()}
""")

    def test_flags(self):
        exercise(r"""
pub(crate) fn run(){
    use crate::android::activity::bind::CoreSetting::{Float,Integer};
    let a=owner();let defaults=core_settings::image_defaults();
    let mut device=Store::default();let empty=Store::default();
    let (binding,cost)=measured(||a.binding_settings(&empty,&empty,&device,&defaults).unwrap());
    let mut expected=binding.core;assert_eq!(expected.len(),18);
    for (index,(name,value)) in expected.iter_mut().enumerate(){
        let key=match index{
            0..10=>format!("widget:CursorControlFeature__{}",name.strip_prefix("widget__").unwrap()),
            10=>"widget:AnalogClockFeature__analog_clock_seconds_hand_fps".to_owned(),
            11=>"text:TextEditing__enable_new_context_menu".to_owned(),
            _=>format!("text:{}",name.strip_prefix("text__").unwrap()),
        };
        let text=match index{
            0|3|7|11..=17=>{*value=Integer(1);"true"}
            6|8|9=>{*value=Float(2.5);"2.5"}
            _=>{*value=Integer(8);"8"}
        };
        device.set(&key.replace(':',"/"),"bad");
        device.set(&format!("device_config_overrides/{key}"),text);
    }
    assert_eq!(a.binding_settings(&empty,&empty,&device,&defaults).unwrap().core,expected);
    device.set("device_config_overrides/widget:CursorControlFeature__line_slop_ratio","invalid");
    assert!(matches!(a.binding_settings(&empty,&empty,&device,&defaults),Err(e)
        if e.kind()==io::ErrorKind::Unsupported));
    assert!(a.keys.iter().all(|k|k.get().is_none()));assert_eq!(CREATES.load(Relaxed),0);
    println!("flags {cost:?}");assert_eq!(cost.0,20);
}
""")

    def test_backlog(self):
        web(r"""
    use crate::{ENCODE,Relaxed,measured};
    let (own,_peer)=UnixStream::pair().unwrap();
    let mut pages=Pages::new(own);
    let (tx,rx)=channel();pages.writer=Some(tx);
    let piece=message();let size=HEAD+piece.text.len();
    let mut bad=message();bad.kind=GONE;
    pages.backlog.store(BACKLOG,Relaxed);
    assert_eq!(pages.send(&bad).unwrap_err().kind(),io::ErrorKind::InvalidInput);
    let (full,cost)=measured(||pages.send(&piece));
    assert_eq!(full.unwrap_err().kind(),io::ErrorKind::StorageFull);
    let refused=(pages.backlog.load(Relaxed),ENCODE.load(Relaxed),cost.0);
    pages.backlog.store(BACKLOG-size,Relaxed);
    let successes=std::thread::scope(|s|{
        let calls=(0..8).map(|_|s.spawn(||pages.send(&piece))).collect::<Vec<_>>();
        calls.into_iter().map(|call|match call.join().unwrap(){
            Ok(())=>1,Err(e) if e.kind()==io::ErrorKind::StorageFull=>0,_=>panic!()
        }).sum::<usize>()
    });
    let pending=pages.backlog.load(Relaxed);
    assert_eq!(successes,1);drop(rx.recv().unwrap());let after=pages.backlog.load(Relaxed);
    pages.backlog.store(0,Relaxed);
    let (tx,queue)=channel();pages.writer=Some(tx);
    pages.send(&piece).unwrap();let (_,enqueue)=measured(||pages.send(&piece).unwrap());
    let owners=Arc::strong_count(&pages.backlog);
    drop(queue);
    let discarded=pages.backlog.load(Relaxed);
    assert_eq!(pages.send(&piece).unwrap_err().kind(),io::ErrorKind::BrokenPipe);
    let broken=pages.backlog.load(Relaxed);
    println!("refusal {refused:?}, pending {pending}, after {after}, dropped {discarded}, broken {broken}, owners {owners}, enqueue {enqueue:?}");
    assert_eq!(refused,(BACKLOG,0,0));assert_eq!((pending,after),(BACKLOG,BACKLOG-size));
    assert_eq!((discarded,broken,owners,enqueue.0),(0,0,3,1));
    assert_eq!(Arc::strong_count(&pages.backlog),1);
    pages.backlog.store(usize::MAX,Relaxed);
    assert_eq!(pages.send(&piece).unwrap_err().kind(),io::ErrorKind::StorageFull);
    assert_eq!(pages.backlog.load(Relaxed),usize::MAX);

    // The writer owns pending frames. A broken stream must return its
    // active frame and all queued frames, even before dropping Pages.
    let (own,mut peer)=UnixStream::pair().unwrap();
    peer.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
    let mut live=Pages::new(own);live.attach(19,true).unwrap();
    peer.read_exact(&mut [0;HEAD+17]).unwrap();
    wait_for(||live.backlog.load(Relaxed)==0);
    let mut big=message();big.text="x".repeat(PIECE);
    for _ in 0..8{live.send(&big).unwrap()}
    drop(peer);
    // The kernel may have buffered every frame before the peer closed.
    wait_for(||{
        std::thread::sleep(std::time::Duration::from_millis(1));
        matches!(live.send(&piece),Err(e) if e.kind()==io::ErrorKind::BrokenPipe)
    });
    wait_for(||live.backlog.load(Relaxed)==0 && Arc::strong_count(&live.backlog)==1);
    assert_eq!(live.backlog.load(Relaxed),0);
    assert_eq!(live.end(),Some(19));
""")

    def test_probe(self):
        src = production("zygote/profile").replace("super::super::admission::", "super::admission::")
        methods = src[src.index("pub(super) const SYSTEM_UI:"):]
        pilot(METER + r"""
mod admission{
    #[derive(Clone,Copy)]pub struct AdmittedApp;
    impl AdmittedApp{
        pub fn registered_launch(package:&str,sdk:u16)->Option<Self>{(package=="demo.launch" && sdk==36).then_some(Self)}
        pub fn tag(self)->u64{2}
    }
}
mod zygote{
const INSTRUCTION_SET:&str="--instruction-set=arm64";
""" + methods + r"""
pub fn run(){
    let mut args=PROBE.iter().map(|s|s.to_string()).collect::<Vec<_>>();
    args.extend(["--pkg-data-info-map=dev.aether.activityprobe,null,57","--bind-mount-data-dirs",
        "android.app.ActivityThread","seq=13"].map(String::from));
    let (accepted,regular)=crate::measured(||probe(&args));assert_eq!(accepted,Some([13,57,0,0]));
    let mut home=args.clone();for (dst,src) in home.iter_mut().zip(HOME){*dst=src.to_string()}
    home[12]="--pkg-data-info-map=dev.aether.home,null,57".into();
    assert_eq!(probe(&home),Some([13,57,0,1]));home.insert(9,INSTRUCTION_SET.into());assert!(probe(&home).is_none());
    for (index,wrong) in [(1,"--setuid=1000"),(7,"--nice-name=other"),(12,"--pkg-data-info-map=dev.aether.activityprobe,null,+57"),
            (12,"--pkg-data-info-map=dev.aether.activityprobe,null,057"),(15,"seq=0"),(15,"seq=013"),(15,"seq=+13")]{
        let mut bad=args.clone();bad[index]=wrong.into();assert!(probe(&bad).is_none());
    }
    let mut visual=args.iter().map(|s|s.replace("dev.aether.activityprobe","demo.launch")
        .replace("version=35","version=36").replace("Version=35","Version=36")).collect::<Vec<_>>();
    assert_eq!(probe(&visual),Some([13,57,0,2]));
    visual.insert(9,INSTRUCTION_SET.into());
    let (accepted,native)=crate::measured(||probe(&visual));assert_eq!(accepted,Some([13,57,0,2]));
    for index in 0..visual.len(){
        let mut bad=visual.clone();bad[index].push('!');assert!(probe(&bad).is_none());
    }
    visual.swap(9,10);assert!(probe(&visual).is_none());
    println!("probe {regular:?} native {native:?}");assert_eq!((regular,native),((0,0),(0,0)));
}
}
fn main(){zygote::run()}
""")

    def test_exchange(self):
        from .unix_retire import implementation
        channel = production("zygote/channel")
        pilot(METER + r"""
use std::{io::{self,Read,Write},net::Shutdown,os::unix::net::UnixStream};
""" + implementation() + function(channel,"exchange") + r"""
fn main(){
    let (mut own,mut peer)=UnixStream::pair().unwrap();
    let frame=[0x12345678_abcdef01,2,3,u64::MAX];
    peer.write_all(&123i32.to_le_bytes()).unwrap();
    let (reply,cost)=measured(||exchange(&mut own,frame));
    assert_eq!(reply.unwrap(),123);
    let mut bytes=[0;32];peer.read_exact(&mut bytes).unwrap();
    for (chunk,value) in bytes.chunks_exact(8).zip(frame){assert_eq!(chunk,value.to_le_bytes())}
    peer.write_all(&[1,2,3]).unwrap();peer.shutdown(Shutdown::Write).unwrap();
    assert_eq!(exchange(&mut own,[0;4]).unwrap_err().kind(),io::ErrorKind::UnexpectedEof);
    peer.read_exact(&mut bytes).unwrap();assert_eq!(bytes,[0;32]);assert_eq!(peer.read(&mut bytes).unwrap(),0);
    assert!(exchange(&mut own,[1;4]).is_err());
    println!("exchange {cost:?}");assert_eq!(cost,(0,0));
}
""")

    def test_web_end(self):
        web(r"""
    let (own,mut peer)=UnixStream::pair().unwrap();
    peer.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
    let mut pages=Pages::new(own);
    assert!(pages.signal().is_none());
    assert_eq!(pages.send(&message()).unwrap_err().kind(),io::ErrorKind::NotConnected);
    pages.attach(7,true).unwrap();
    assert_eq!(pages.attach(8,false).unwrap_err().kind(),io::ErrorKind::AlreadyExists);
    pages.send(&message()).unwrap();
    let mut bytes=[0;HEAD+17+HEAD+2];peer.read_exact(&mut bytes).unwrap();
    assert_eq!(&bytes[HEAD..HEAD+17],b"{\"internet\":true}");
    assert_eq!(&bytes[HEAD+17..],message().encode());
    wait_for(||pages.backlog.load(Ordering::Relaxed)==0);
    drop(peer);
    let mut big=message();big.text="x".repeat(PIECE);
    let _=pages.send(&big);
    wait_for(||{
        std::thread::sleep(std::time::Duration::from_millis(1));
        matches!(pages.send(&message()),Err(e) if e.kind()==io::ErrorKind::BrokenPipe)
    });
    let backlog=pages.backlog.clone();
    assert_eq!(pages.end(),Some(7));assert_eq!(pages.end(),None);
    assert!(pages.signal().is_none());
    drop(pages);wait_for(||Arc::strong_count(&backlog)==1);
    println!("diagnostic residual after disconnect {}",backlog.load(Ordering::Relaxed));
""")
