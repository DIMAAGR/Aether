"""One look at the table decides what a number is and where a new one goes."""
import re
import unittest

from .linux_volume import method
from .selecao import pilot
from .syscall_lookups import LINUX, production, reader

DESCRIPTORS = LINUX / "descriptors"


def text(name):
    return (DESCRIPTORS / name).read_text()


CLASSES = r"""
use std::{cell::Cell,collections::BTreeMap,sync::Arc,os::fd::OwnedFd};
const O_PATH:u32=0x200000;
static LOOKS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
struct Table(BTreeMap<i32,Descriptor>);
impl Table{fn get(&self,n:&i32)->Option<&Descriptor>{
    LOOKS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);self.0.get(n)}}
struct Descriptor{content:Content,status_flags:u32}
struct Descriptors{opened:Table}
mod linux{
    use super::*;
    pub mod sockets{
        use super::super::*;
        pub struct Endpoint;
        pub enum Route{Inet((Arc<u8>,bool)),Packets((Arc<u16>,bool)),Stream(Arc<Endpoint>,bool)}
    }
    pub mod inotify{pub struct Observer;}
    pub mod timerfd{pub struct Timer;}
    pub mod eventfd{pub struct Counter;}
    pub mod file_syscalls{ pub use io::ReadSource; mod io{ use std::{os::fd::OwnedFd,sync::Arc};
SOURCE
    }}
    pub mod descriptors{ pub mod io{
        use super::super::super::*;
        use Content::*;
        impl Descriptors{
METHOD
        }
    }}
}
use linux::{*,file_syscalls::ReadSource as Is,sockets::Route};
enum Content{Inet(Arc<u8>),UnixPackets(Arc<u16>),UnixStream(Arc<sockets::Endpoint>),
    Pipe(Arc<OwnedFd>,Option<()>),Observer(Arc<inotify::Observer>),Timer(Arc<timerfd::Timer>),
    EventCounter(Arc<eventfd::Counter>),File,Proc}
fn main(){
    let pipe:Arc<OwnedFd>=Arc::new(std::fs::File::open("pilot.rs").unwrap().into());
    for waits in [true,false] {
        let base=if waits {0} else {0o4000};
        let mut kinds:Vec<(Content,u32)>=vec![(Content::Inet(Arc::new(1)),2),(Content::UnixPackets(Arc::new(1)),2),
            (Content::UnixStream(Arc::new(sockets::Endpoint)),2),(Content::Pipe(pipe.clone(),None),1),
            (Content::Observer(Arc::new(inotify::Observer)),0),(Content::Timer(Arc::new(timerfd::Timer)),2),
            (Content::EventCounter(Arc::new(eventfd::Counter)),2),(Content::Proc,0),(Content::File,0)];
        kinds.push((Content::Proc,O_PATH));
        let table=Descriptors{opened:Table(kinds.into_iter().enumerate()
            .map(|(n,(content,flags))|(n as i32,Descriptor{content,status_flags:flags|base})).collect())};
        for n in 0..=10 {
            LOOKS.store(0,std::sync::atomic::Ordering::Relaxed);
            let found=table.read_source(n);
            assert_eq!(LOOKS.load(std::sync::atomic::Ordering::Relaxed),1,"fd={n}");
            assert!(match (n,found) {
                (0,Some(Is::Socket(Route::Inet((_,w))))) | (1,Some(Is::Socket(Route::Packets((_,w)))))
                    | (2,Some(Is::Socket(Route::Stream(_,w)))) => w==waits,
                (3,Some(Is::Pipe(end,access)))=>Arc::ptr_eq(&end,&pipe)&&access==1,
                (4,Some(Is::Observer(_,nonblocking))) | (6,Some(Is::Counter(_,nonblocking)))=>nonblocking!=waits,
                (5,Some(Is::Timer(_))) | (7|8,Some(Is::Table)) | (9|10,None)=>true,
                _=>false,
            },"fd={n} waits={waits}");
        }
    }
}
"""


class DescriptorClasses(unittest.TestCase):
    def test_read_looks(self):
        pilot(reader(r"""
    let costs=[4,5,6,8,10,11,12,13,14,7,99,15,3].map(|fd|(fd,run(fd,8,16,None).2[0]));
    println!("fd lookups {costs:?}");
    // The kind and what it carries come from one look. The rest moves bytes.
    assert_eq!(costs.map(|(_,n)|n),[2,2,2,2,2,2,2,4,4,4,2,2,3]);
"""))

    def test_source_kinds(self):
        source = production("file_syscalls/io.rs", "/// What read(2) acts on", "\npub(in super::super) fn read(")
        found = method(text("io.rs"), "read_source")
        pilot(CLASSES.replace("SOURCE", source.replace("pub(in super::super)", "pub")).replace(
            "METHOD", "pub " + found))
