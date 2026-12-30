"""Binder's Linux submission boundary, using synthetic guest memory and files."""
import re
import unittest

from .constant_modules import CORE
from .linux_words import WORDS
from .selecao import ROOT, function, pilot


SUBSYSTEMS = ROOT / "src/subsystems"
PARENT = SUBSYSTEMS / "linux/binder/mod.rs"
SUBMISSION = PARENT.parent / "submission.rs"


def fixture():
    parent = PARENT.read_text()
    android = "\n".join((SUBSYSTEMS / "android/binder/parcel" / f"{name}.rs").read_text()
                        for name in ("mod", "rights", "codec"))
    # Keep the pre-move baseline runnable and compile the complete child after the move.
    if SUBMISSION.exists():
        child = SUBMISSION.read_text()
    else:
        child = "use super::*;\n" + "\n".join(
            "pub(super) " + function(parent, name) for name in ("submit_parcel", "refused_reply")
        )
    constants = "\n".join(line for line in android.splitlines() if re.search(
        r"\bconst (MAX_OFFSETS|MAX_PARCEL|CLEAR_BUF|STATUS_CODE|FAILED_TRANSACTION|"
        r"TYPE_HANDLE|TYPE_BINDER|TYPE_FD|OBJECT_SIZE|ONE_WAY|ACCEPT_FDS):", line))
    methods = "\n".join(
        re.search(r"^    pub\(crate\) fn " + name + r"\b.*?^    }", android, re.M | re.S).group()
        for name in ("file_offset", "withhold")
    )
    return (CORE + WORDS + STUBS + constants + "\n" + function(android, "valid_transaction_flags")
            + "\nimpl Parcel {\n" + methods + "\n}\n" + function(parent, "u64_field")
            + "\nmod submission {\n" + child + "\n}\nuse submission::{submit_parcel, refused_reply};\n")


STUBS = r"""
use crate::core::constants::units::KIB;
use crate::core::constants::android::binder::{OBJECT_SIZE, TYPE_BINDER, TYPE_HANDLE, TYPE_FD};
use std::{io::{self,ErrorKind},sync::{Arc,Mutex},cell::RefCell};
const EFAULT:i64=14;
const EACCES:i64=13;
const EINVAL:i64=22;
const EIO:i64=5;
#[derive(Debug,PartialEq)]
struct Pending(&'static str);
mod threads {pub(super) fn tid()->Result<i64,super::Pending>{Ok(17)}}
mod subsystems { pub mod android { pub mod binder {
    pub(crate) use crate::{MAX_OFFSETS,MAX_PARCEL,Parcel,SharedRegion,Domain,Submission,
        CLEAR_BUF,STATUS_CODE,FAILED_TRANSACTION,valid_transaction_flags};
}}}
#[derive(Debug,PartialEq)]
enum Submission {Complete,TargetDied,Refused}
enum SharedRegion {Drawing(usize,u32),Settings(u32),Profile(u32),Fonts(usize)}
struct Region;
impl Region {
    fn is_bitmap(&self)->bool {false}
    fn drawing(&self,_:&[u8])->Option<(usize,Arc<()>)>{None}
    fn settings_reader(&self)->Option<(u32,Arc<()>)>{None}
    fn profile(&self)->Option<(u32,Arc<()>)>{None}
    fn font_map(&self)->Option<(usize,Arc<()>)>{None}
    fn graphics_credit(&self){}
}
struct Packet;
impl Packet {
    fn local(&self)->bool {false}
    fn export_channel(&self)->io::Result<()>{unreachable!()}
}
struct Files(Option<Arc<()>>);
static FILES:Mutex<Files>=Mutex::new(Files(None));
impl Files {
    fn shared_memory(&self,_:i32)->Option<Option<Region>>{None}
    fn unix_packets(&self,_:i32)->Option<(Packet,bool)>{None}
    fn binder_file(&self,fd:i32)->Option<Arc<()>>{assert_eq!(fd,9);self.0.clone()}
    fn private_reader(&self,_:i32)->Option<Arc<()>>{None}
    fn shareable(&self,_:i32)->Option<Arc<()>>{None}
    fn shareable_refusal(&self,_:i32)->u32{0}
}
#[derive(Default)]
struct Parcel {
    bytes:Vec<u8>, offsets:Vec<u64>, clear:bool, withheld:bool, graphics_credit:(),
    region:Option<SharedRegion>, file:Option<Arc<()>>, input_channel:bool, provided:bool, shared:bool,
}
impl Parcel {
    fn new(bytes:Vec<u8>, offsets:Vec<u64>)->Self{Self{bytes,offsets,..Self::default()}}
    fn window_channel(&self)->io::Result<bool>{unreachable!()}
}
type Call=(i64,bool,u32,u32,u32,Vec<u8>,Vec<u64>,bool,bool);
#[derive(Default)]
struct Domain{calls:RefCell<Vec<Call>>, error:Option<ErrorKind>}
impl Domain {
    fn is_system_server(&self)->bool{false}
    fn submit_parcel(&self,tid:i64,reply:bool,handle:u32,code:u32,flags:u32,p:&Parcel)->io::Result<()>{
        assert!(FILES.try_lock().is_ok());
        self.calls.borrow_mut().push((tid,reply,handle,code,flags,p.bytes.clone(),p.offsets.clone(),
                                       p.clear,p.file.is_some()));
        if let Some(e)=self.error {Err(e.into())} else {Ok(())}
    }
}
static GUEST:Mutex<Vec<Vec<u8>>>=Mutex::new(Vec::new());
fn load(flags:u32,bytes:&[u8],offsets:&[u64]){
    let mut header=vec![0u8;64];
    header[0..4].copy_from_slice(&7u32.to_le_bytes());
    header[16..20].copy_from_slice(&15u32.to_le_bytes());
    header[20..24].copy_from_slice(&flags.to_le_bytes());
    for (slot,v) in [bytes.len(),offsets.len()*8,1,2].into_iter().enumerate(){
        header[32+8*slot..40+8*slot].copy_from_slice(&(v as u64).to_le_bytes());
    }
    *GUEST.lock().unwrap()=vec![header,bytes.to_vec(),offsets.iter().flat_map(|v|v.to_le_bytes()).collect()];
}
fn read_bytes(address:usize,dst:&mut [u8])->Result<bool,Pending>{
    if let Some(s)=GUEST.lock().unwrap().get(address){dst.copy_from_slice(s);return Ok(true)}
    Ok(false)
}
"""


class BinderSubmission(unittest.TestCase):
    def test_boundary(self):
        parent = PARENT.read_text()
        self.assertIn("mod submission;", parent)
        child = SUBMISSION.read_text()
        self.assertNotIn("use super::*", child)
        self.assertIn("fn read_bytes(", parent)
        self.assertIn("fn write_read(", parent)
        self.assertIn("mod delivery;", parent)
        for name in ("submit_parcel", "refused_reply"):
            self.assertNotIn(f"fn {name}(", parent)
            self.assertEqual(child.count(f"pub(super) fn {name}("), 1)
            self.assertIn(f"{name}(domain", function(parent, "write_read"))

    def test_submission(self):
        pilot(fixture() + r"""
fn main(){
    let mut d=Domain::default();
    let data=b"message";
    load(CLEAR_BUF,data,&[]);
    assert_eq!(submit_parcel(&d,0,false),Ok(Ok(Submission::Complete)));
    load(0,data,&[]);
    assert_eq!(submit_parcel(&d,0,true),Ok(Ok(Submission::Complete)));
    for (i,call) in d.calls.borrow().iter().enumerate(){
        assert_eq!(call,&(17,i==1,7,15,if i==0 {CLEAR_BUF}else{0},data.to_vec(),vec![],i==0,false));
    }
    assert_eq!(submit_parcel(&d,3,false),Ok(Err(-EFAULT)));
    load(CLEAR_BUF,data,&[]);
    assert!(submit_parcel(&d,0,true).is_err());
    load(0,data,&[]);
    GUEST.lock().unwrap()[0][32..40].copy_from_slice(&(MAX_PARCEL as u64+1).to_le_bytes());
    assert!(submit_parcel(&d,0,false).is_err());
    assert_eq!(d.calls.borrow().len(),2);
    load(0,data,&[]);
    d.error=Some(ErrorKind::NotConnected);
    assert_eq!(submit_parcel(&d,0,false),Ok(Ok(Submission::TargetDied)));
    assert_eq!(submit_parcel(&d,0,true),Ok(Ok(Submission::Complete)));
    for (kind,status) in [(ErrorKind::WouldBlock,-11),(ErrorKind::PermissionDenied,-EACCES),
                          (ErrorKind::InvalidInput,-EINVAL),(ErrorKind::Other,-EIO)]{
        d.error=Some(kind);
        assert_eq!(submit_parcel(&d,0,false),Ok(Err(status)));
    }
    assert_eq!(d.calls.borrow().len(),8);
}
""")

    def test_refusal(self):
        pilot(fixture() + r"""
fn main(){
    let mut d=Domain::default();
    let mut bytes=vec![0;OBJECT_SIZE*2];
    bytes[..4].copy_from_slice(&TYPE_BINDER.to_le_bytes());
    bytes[OBJECT_SIZE..OBJECT_SIZE+4].copy_from_slice(&TYPE_FD.to_le_bytes());
    bytes[OBJECT_SIZE+8..OBJECT_SIZE+12].copy_from_slice(&9i32.to_le_bytes());
    let offsets=[0,OBJECT_SIZE as u64];
    load(0,&bytes,&offsets);
    assert_eq!(submit_parcel(&d,0,false),Ok(Err(-EACCES)));
    assert_eq!(submit_parcel(&d,0,true),Ok(Err(-EACCES)));
    assert!(d.calls.borrow().is_empty());
    assert_eq!(refused_reply(&d),Ok(true));
    assert_eq!(d.calls.borrow()[0],(17,true,0,0,STATUS_CODE,FAILED_TRANSACTION.to_le_bytes().to_vec(),
                                    vec![],false,false));
    d.error=Some(ErrorKind::NotConnected);
    assert_eq!(refused_reply(&d),Ok(false));
    d.error=None;
    let file=Arc::new(());
    FILES.lock().unwrap().0=Some(file.clone());
    assert_eq!(submit_parcel(&d,0,false),Ok(Ok(Submission::Complete)));
    assert_eq!(d.calls.borrow()[2],(17,false,7,15,0,bytes,offsets.to_vec(),false,true));
    assert_eq!(Arc::strong_count(&file),2);
    FILES.lock().unwrap().0=None;
    assert_eq!(Arc::strong_count(&file),1);
}
""")
