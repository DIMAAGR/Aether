"""R249-BDC. Real parcel ownership, codec and authorization under counters."""
import unittest

from .account_choice import part
from .selecao import ROOT, function
from .constant_modules import pilot
from .linux_words import WORDS

BINDER = ROOT / "src/subsystems/android/binder"


def read(name):
    return (BINDER / f"{name}.rs").read_text()


def owner(run):
    """The production Endpoint, Parcel and codec, with counted host edges."""
    front = read("parcel/mod").split("\n#[cfg(test)]\nmod tests")[0]
    parts = {name: read(f"parcel/{name}") for name in ("codec", "inbox", "lifetime", "rights")}
    for name in parts:
        front = front.replace(f"\nmod {name};\n", "\n", 1)
    parts["lifetime"] = parts["lifetime"].replace("Arc::ptr_eq(", "crate::same(")
    inner = "".join(f"\nmod {name}{{\n{text}\n}}\n" for name, text in parts.items())
    front = front.replace("    os::unix::net::UnixStream,\n", "", 1).replace(
        "\nuse std::{", "\nuse crate::net::UnixStream;\nuse std::{", 1).replace(
        "\n#[cfg(test)]\n", "\n")
    body = front + inner
    pilot("#![allow(unused_imports)]\n" + WORDS + r"""
use std::sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}};
static SAME:AtomicUsize=AtomicUsize::new(0);
static READS:AtomicUsize=AtomicUsize::new(0);
fn same<T>(a:&Arc<T>,b:&Arc<T>)->bool{SAME.fetch_add(1,Relaxed);Arc::ptr_eq(a,b)}
mod net{
    use std::{io::{self,Read,Write},os::fd::{AsFd,BorrowedFd}};
    pub struct UnixStream(pub std::os::unix::net::UnixStream);
    impl Read for &UnixStream{fn read(&mut self,b:&mut [u8])->io::Result<usize>{
        crate::READS.fetch_add(1,crate::Relaxed);(&self.0).read(b)}}
    impl Write for UnixStream{fn write(&mut self,b:&[u8])->io::Result<usize>{self.0.write(b)}
        fn flush(&mut self)->io::Result<()>{Ok(())}}
    impl AsFd for UnixStream{fn as_fd(&self)->BorrowedFd<'_>{self.0.as_fd()}}
}
mod platforms{
    pub mod fd_events{use std::{io,os::fd::{BorrowedFd,OwnedFd}};
        pub fn read_marker(_:BorrowedFd<'_>)->io::Result<()>{Ok(())}
        pub fn write_marker(_:BorrowedFd<'_>)->io::Result<()>{Ok(())}
        pub fn pipe(_:bool)->io::Result<[OwnedFd;2]>{unimplemented!()}}
    pub mod unix_rights{use std::{fs::File,io,os::fd::BorrowedFd};
        thread_local!{pub static FILES:std::cell::RefCell<Vec<File>> = const{std::cell::RefCell::new(Vec::new())};}
        pub fn receive_marked_descriptor(_:BorrowedFd<'_>)->io::Result<File>{
            FILES.with(|f|f.borrow_mut().pop()).ok_or(io::ErrorKind::UnexpectedEof.into())}
        pub fn receive_marked_file(fd:BorrowedFd<'_>)->io::Result<File>{receive_marked_descriptor(fd)}}
    pub mod memory{pub mod file{use std::{fs::File,io};
        pub fn readonly_shm(_:&File,_:u64)->io::Result<bool>{Ok(true)}
        pub fn writable_shm(_:&File,_:u64)->io::Result<bool>{Ok(true)}}}
}
mod android{pub mod graphics_allocator{pub fn valid_buffer_size(_:u64)->bool{true}}}
mod binder{
    pub const RECEIVER_BYTES:usize=1024*1024;
    #[derive(Clone,Copy,Debug)]pub struct ContextNode{pub flags:u32,pub binder:u64,pub cookie:u64}
    #[derive(Clone,Copy)]pub enum FixturePrincipal{Shell}
    pub mod wire{pub struct Reader<'a>(&'a [u8]);impl<'a> Reader<'a>{
        pub fn new(b:&'a [u8])->Self{Self(b)}
        pub fn i32(&mut self)->std::io::Result<i32>{unimplemented!()}
        pub fn i64(&mut self)->std::io::Result<i64>{unimplemented!()}
        pub fn take(&mut self,_:usize)->std::io::Result<&'a [u8]>{unimplemented!()}
        pub fn string(&mut self)->std::io::Result<String>{unimplemented!()}
        pub fn is_empty(&self)->bool{self.0.is_empty()}}}
    pub mod node_refs{
""" + read("node_refs") + "\n}\npub mod parcel{\n" + body + "\npub mod run{\nuse super::*;\n" + run + r"""
}}}
fn main(){binder::parcel::run::run().unwrap()}
""")


class BinderCosts(unittest.TestCase):
    def test_known_object_found_without_a_scan(self):
        owner(r"""
pub fn run()->io::Result<()>{
    let make=|pid|Endpoint::new(pid,FixturePrincipal::Shell,None);
    let (owner,client)=(make(1),make(2));
    let send=|binder:u64|->io::Result<Parcel>{
        let mut data=vec![0;24];
        data[..4].copy_from_slice(&TYPE_BINDER.to_le_bytes());
        data[8..16].copy_from_slice(&binder.to_le_bytes());
        data[16..].copy_from_slice(&binder.to_le_bytes());
        let mut parcel=Parcel::new(data,vec![0]);
        parcel.transfer(&owner,1,&client,|_|Ok(true))?;
        // Reference work of the owner is taken as its looper would.
        for message in owner.drain(true){if let Message::NodeWork(node,_)=message{
            let (acquire,_)=node.take_transitions();
            for kind in [WEAK,STRONG]{if acquire&kind!=0{node.acknowledge(kind)?;}}}}
        owner.inbox.lock().unwrap().alive=true;
        Ok(parcel)
    };
    let handle=|parcel:&Parcel|u32::from_le_bytes(parcel.bytes[8..12].try_into().unwrap());
    let mut held=(1..=512).map(&send).collect::<io::Result<Vec<_>>>()?;
    assert_eq!(held.iter().map(handle).collect::<Vec<_>>(),(1..=512).collect::<Vec<_>>());
    crate::SAME.store(0,crate::Relaxed);
    let again=send(512)?;
    let scanned=crate::SAME.load(crate::Relaxed);
    assert_eq!(handle(&again),512);
    // Both parcels hold the reference: it ends with the last of them, and a
    // later import of the same node never revives the retired handle.
    drop(again);
    assert!(client.object(512).is_ok());
    held.pop();
    assert!(client.object(512).is_err());
    assert_eq!(handle(&send(512)?),513);
    // A weak count keeps the handle while the strong hold is gone.
    client.change_reference(7,1)?;
    drop(held.remove(6));
    assert!(client.object(7).is_err());
    assert_eq!(handle(&send(7)?),7);
    client.change_reference(7,4)?;
    assert_eq!(handle(&send(7)?),514);
    assert!(client.change_reference(7,1).is_err());
    // A new context starts without the previous references.
    client.revoke_exports();
    assert_eq!(handle(&send(9)?),515);
    println!("512 references: {scanned} compared for a known one");
    assert_eq!(scanned,0);
    Ok(())
}
""")

    def test_offsets_in_one_read(self):
        owner(r"""
use std::io::Write as _;
fn cost(count:usize,clear:bool)->io::Result<(usize,Parcel)>{
    let (a,b)=std::os::unix::net::UnixStream::pair()?;
    let mut parcel=Parcel::new((0..count*24).map(|i|i as u8).collect(),(0..count).map(|i|i as u64*24).collect());
    parcel.clear=clear;
    write_parcel(crate::net::UnixStream(a),&parcel)?;
    crate::READS.store(0,crate::Relaxed);
    let copy=read_parcel(&crate::net::UnixStream(b),0)?;
    assert_eq!((&copy.bytes,&copy.offsets,copy.clear),(&parcel.bytes,&parcel.offsets,clear && count==0));
    Ok((crate::READS.load(crate::Relaxed),copy))
}
pub fn run()->io::Result<()>{
    let empty=cost(0,false)?.0;
    cost(0,true)?;
    let reads=cost(MAX_OFFSETS,false)?.0;
    let raw=|bytes:&[u8]|->io::Error{
        let (mut a,b)=std::os::unix::net::UnixStream::pair().unwrap();
        a.write_all(bytes).unwrap();drop(a);
        read_parcel(&crate::net::UnixStream(b),0).err().unwrap()
    };
    assert_eq!(raw(&[65,0]).kind(),io::ErrorKind::InvalidData);
    assert_eq!(raw(&[2,0,1,2,3,4,5,6,7,8,9]).kind(),io::ErrorKind::UnexpectedEof);
    println!("reads: no object {empty}, {MAX_OFFSETS} objects {reads}");
    assert_eq!(reads,4);
    Ok(())
}
""")

    def test_socket_kinds(self):
        owner(r"""
pub fn run()->io::Result<()>{
    use crate::platforms::unix_rights::FILES;
    use std::os::fd::OwnedFd;
    let socket=||File::from(OwnedFd::from(std::os::unix::net::UnixStream::pair().unwrap().0));
    let file=||File::open("/dev/null").unwrap();
    let mut fd=vec![0;24];fd[..4].copy_from_slice(&TYPE_FD.to_le_bytes());
    let mut tube=vec![0u8,0,0,0,1,0,0,0];
    for _ in 0..2{tube.extend(&fd);}
    let decode=|kind:u8,bytes:&[u8],offsets:&[u64],extra:&[u8],files:Vec<File>|{
        let (mut a,b)=std::os::unix::net::UnixStream::pair().unwrap();
        a.write_all(&[offsets.len() as u8,kind]).unwrap();
        for o in offsets{a.write_all(&o.to_le_bytes()).unwrap();}
        write_payload(&mut a,bytes).unwrap();a.write_all(extra).unwrap();drop(a);
        FILES.with(|f|*f.borrow_mut()=files.into_iter().rev().collect());
        read_parcel(&crate::net::UnixStream(b),0).map_err(|e|e.kind())
    };
    let bad=Some(io::ErrorKind::InvalidData);
    for kind in [5,17]{
        let good=decode(kind,&fd,&[0],&[],vec![socket()]).unwrap();
        assert!(good.file.is_some() && (good.input_channel,good.bridge)==(kind==5,kind==17));
        assert_eq!(decode(kind,&fd,&[0],&[],vec![file()]).err(),bad);
        assert_eq!(decode(kind,&fd,&[],&[],vec![socket()]).err(),bad);
        assert_eq!(decode(kind,&fd,&[],&[],vec![]).err(),Some(io::ErrorKind::UnexpectedEof));
        assert_eq!(decode(kind,&fd,&[2],&[],vec![socket()]).err(),Some(io::ErrorKind::InvalidInput));
    }
    assert!(decode(3,&tube,&[8,32],&[],vec![socket(),socket()]).unwrap().tube.is_some());
    assert_eq!(decode(3,&tube,&[8,32],&[],vec![socket(),file()]).err(),bad);
    let size=16384u64.to_le_bytes();
    let graphics=decode(10,&fd,&[0],&size,vec![file(),file(),socket()]).unwrap();
    assert!(graphics.graphics_credit.is_some() && graphics.graphics_reader.is_some());
    assert_eq!(decode(10,&fd,&[0],&size,vec![file(),file(),file()]).err(),bad);
    Ok(())
}
""")
        # One owner of the kind check of a received socket.
        self.assertEqual(read("parcel/codec").count(".is_socket()"), 1)

    def test_one_transfer_decision(self):
        source = read("domain/request")
        once = function(source, "once") if "fn once(" in source else ""
        for name, start in (("call", "        parcel.transfer(endpoint, source.tid"),
                            ("reply", "        parcel.transfer(endpoint, tid, recipient")):
            with self.subTest(name):
                before = source[:source.index(start)].rsplit(";\n", 1)[1]
                lead = "        let mut transfer = None;\n" if "let mut transfer = None;" in source[:source.index(start)][-90:] else ""
                site = before + lead + part(source, start, "\n        })?;") + "\n        })?;\n"
                pilot(r"""
use std::io;
const FLAT_BINDER_FLAG_ACCEPTS_FDS:u32=0x100;
#[derive(Clone,Copy,Debug,PartialEq)]enum Role{From,To}
struct Endpoint{principal:Role}
struct Source{tid:i64}
struct Node{flags:u32}
struct Policy{asked:Vec<(&'static str,Role,Role)>,answers:Vec<io::Result<bool>>}
impl Policy{
    fn next(&mut self,kind:&'static str,a:Role,b:Role)->io::Result<bool>{
        self.asked.push((kind,a,b));if self.answers.is_empty(){Ok(true)}else{self.answers.remove(0)}}
    fn fd_use(&mut self,a:Role,b:Role)->io::Result<bool>{self.next("fd",a,b)}
    fn binder_transfer(&mut self,a:Role,b:Role)->io::Result<bool>{self.next("object",a,b)}
}
struct Parcel{file:bool,objects:usize,moved:usize}
trait To_{fn end(&self)->&Endpoint;}
impl To_ for Endpoint{fn end(&self)->&Endpoint{self}}
impl To_ for &Endpoint{fn end(&self)->&Endpoint{self}}
impl Parcel{
    // The order of the production transfer, one question per object.
    fn transfer(&mut self,_:&Endpoint,_:i64,_:&impl To_,mut ask:impl FnMut(bool)->io::Result<bool>)->io::Result<()>{
        if self.file && !ask(true)? {return Err(io::ErrorKind::PermissionDenied.into());}
        for _ in 0..self.objects{
            if !ask(false)? {return Err(io::ErrorKind::PermissionDenied.into());}
            self.moved+=1;
        }
        Ok(())
    }
}
""" + once + r"""
#[allow(unused_variables)]
fn site(policy:&mut Policy,parcel:&mut Parcel,flags:u32,allows_files:bool)->io::Result<()>{
    let (from,to)=(Endpoint{principal:Role::From},Endpoint{principal:Role::To});
    let (endpoint,target,recipient,source,node,tid)=(&from,&to,&to,Source{tid:1},Node{flags},1);
""" + site + r"""
    Ok(())
}
fn main(){
    let run=|file,objects,answers|{
        let mut policy=Policy{asked:vec![],answers};
        let mut parcel=Parcel{file,objects,moved:0};
        let result=site(&mut policy,&mut parcel,0x100,true).map_err(|e|e.kind());
        (policy.asked,parcel.moved,result)
    };
    let object=("object",Role::From,Role::To);let fd=("fd",Role::To,Role::From);
    let (asked,moved,result)=run(true,16,vec![]);
    println!("16 objects and a file: {} policy exchanges",asked.len());
    assert_eq!((moved,result),(16,Ok(())));
    assert_eq!(asked,[fd,object]);
    assert_eq!(run(false,0,vec![]),(vec![],0,Ok(())));
    let denied=Err(io::ErrorKind::PermissionDenied);
    assert_eq!(run(false,4,vec![Ok(false)]),(vec![object],0,denied));
    assert_eq!(run(true,4,vec![Ok(false)]),(vec![fd],0,denied));
    let broken=Err(io::Error::from(io::ErrorKind::InvalidData));
    assert_eq!(run(false,4,vec![broken]),(vec![object],0,Err(io::ErrorKind::InvalidData)));
    // Nothing is kept for the next parcel.
    let mut policy=Policy{asked:vec![],answers:vec![Ok(true),Ok(false)]};
    let mut next=||site(&mut policy,&mut Parcel{file:false,objects:3,moved:0},0,true).is_ok();
    assert_eq!([next(),next()],[true,false]);
}
""")

    def test_closed_stderr_never_stops_the_broker(self):
        """The real reporting paths run twice with and without a reader."""
        device = read("device")
        delivery = read("context_transport/delivery")
        revoke = part(read("domain/context"), "    pub(in super::super) fn revoke(", "\n    }") + "\n    }\n"
        looper = part(device, "    pub(crate) fn looper_command(", "\n    }") + "\n    }\n"
        late = part(delivery, "pub(super) fn late_pickup(", "\n}") + "\n}\n"
        consts = "\n".join(line for text in (device, delivery) for line in text.splitlines()
                           if line.startswith(("const SLOW_SPAWN:", "const LATE_PICKUP:")))
        pilot(r"""
#![allow(unused_imports)]
use std::{collections::BTreeMap,io::{self,Read,Write},process::{Command,Stdio},
    sync::Mutex,time::{Duration,Instant}};
const ONE_WAY:u32=1;
#[derive(Default)]struct Looper{entered:bool,registered:bool,exited:bool}
enum LooperCommand{Register,Enter,Exit}
#[derive(Default)]struct OpenFile{loopers:BTreeMap<i64,Looper>,spawn_pending:bool,spawn_requested:Option<Instant>}
struct Principal;impl Principal{fn uid(&self)->u32{1000}}
struct Endpoint{pid:u32,principal:Principal}
struct Reply{endpoint:Endpoint}
struct Incoming{queued:Instant,code:u32,reply:Reply,flags:u32}
struct Lease<'a>(&'a Mutex<u32>);
impl Drop for Lease<'_>{fn drop(&mut self){*self.0.lock().unwrap()+=1}}
struct Property;impl Property{fn update(&mut self,_:bool)->io::Result<()>{Err(io::ErrorKind::BrokenPipe.into())}}
struct Authority{context:Mutex<()>,readiness:Option<Mutex<Property>>}
""" + consts + "\nimpl OpenFile{\n" + looper.replace("pub(crate) ", "") + "}\n"
            + late.replace("pub(super) ", "").replace("super::parcel::", "")
            + "impl Authority{\n" + revoke.replace("pub(in super::super) ", "").replace("Option<Lease>", "Option<Lease<'_>>") + r"""}
fn child(){
    let mut file=OpenFile::default();
    let long=Instant::now()-Duration::from_secs(1);
    let end=|pid|Endpoint{pid,principal:Principal};
    let drops=Mutex::new(0);
    let authority=Authority{context:Mutex::new(()),readiness:Some(Mutex::new(Property))};
    for tid in 1..=2{
        file.spawn_pending=true;file.spawn_requested=Some(long);
        file.looper_command(tid,LooperCommand::Register);
        assert!(!file.spawn_pending && file.loopers[&tid].registered);
        late_pickup(&end(7),tid,&Incoming{queued:long,code:9,reply:Reply{endpoint:end(8)},flags:ONE_WAY});
        authority.revoke(Some(Lease(&drops)));
        authority.revoke(None);
        assert_eq!(*drops.lock().unwrap(),tid as u32);
        assert!(!authority.context.is_poisoned());
    }
    println!("done");
}
fn main(){
    if std::env::args().nth(1).is_some(){return child();}
    for closed in [false,true]{
        let mut command=Command::new(std::env::current_exe().unwrap());
        command.arg("child");
        if closed{let (reader,writer)=io::pipe().unwrap();drop(reader);command.stderr(writer);}
        else{command.stderr(Stdio::piped());}
        let out=command.output().unwrap();
        assert!(out.status.success() && out.stdout==b"done\n","closed={closed}: {}",out.status);
        if !closed{
            let log=String::from_utf8(out.stderr).unwrap();
            let lines:Vec<_>=log.lines().collect();
            assert_eq!(lines.len(),6);
            assert!(lines[0].starts_with("binder: thread do pool registrada "));
            assert!(lines[1].starts_with("binder: entrega tardia ") && lines[1].contains("para pid=7 tid=1 code=9 de pid=8 uid=1000 oneway=true"));
            assert!(lines[2].starts_with("binder readiness revocation: "));
        }
    }
}
""")
        # The host loop and its supervisor follow the same rule.
        for name in ("device", "domain/context", "context_transport/delivery",
                     "host_service/client", "host_service/contract"):
            with self.subTest(name):
                self.assertNotIn("eprintln!", read(name))
        front = read("context_transport/mod")
        self.assertNotIn("eprintln!", front[front.index("fn supervise_observed("):front.index("\n#[test]\nfn local_channels")])

    def test_one_remote_owner(self):
        """Every private channel request asks one helper for its connection."""
        source = read("domain/connection")
        self.assertEqual(source.count("let ContextOwner::Remote(remote) = &self.owner else"), 2)
        self.assertEqual(source.count("self.connected()?"), 18)
        helper = part(source, "    fn connected(", "\n    }") + "\n    }\n"
        pilot(r"""
use std::sync::Arc;
struct RemoteContext(u8);
enum ContextOwner{Local,Remote(Arc<RemoteContext>)}
struct Domain{owner:ContextOwner}
impl Domain{
""" + helper + r"""
}
fn main(){
    let local=Domain{owner:ContextOwner::Local};
    assert_eq!(local.connected().err().unwrap().kind(),std::io::ErrorKind::NotConnected);
    let remote=Domain{owner:ContextOwner::Remote(Arc::new(RemoteContext(7)))};
    assert_eq!(remote.connected().unwrap().0,7);
}
""")
