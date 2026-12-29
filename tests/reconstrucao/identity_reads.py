"""Exercise the identity protocol without APKs, processes or external key material."""
import re
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot

ANDROID = ROOT / "src/subsystems/android"
PACKAGE = ANDROID / "package"
AUTH = PACKAGE / "authority"


def methods(source, names):
    parts = []
    for name in names.split():
        m = re.search(r"^    (?:pub\([^)]*\) )?fn " + name + r"\(.*?^    }", source, re.M | re.S)
        if not m:
            raise AssertionError(name)
        parts.append(m[0].replace("pub(in super::super)", "pub(super)"))
    return "\n".join(parts)


def fixture(source):
    # The reader, writer, lookup predicates and signing history come from
    # production. The inputs below stand in for admitted package records.
    wire = (ANDROID / "binder/wire.rs").read_text()
    writer = wire[wire.index("impl Writer {"):]
    admission = (AUTH / "others/admission.rs").read_text()
    projection = (AUTH / "projection.rs").read_text()
    owner = (AUTH / "mod.rs").read_text()
    info = (PACKAGE / "parcel_info/permission.rs").read_text()
    digest = (ROOT / "src/shared/algorithms/digest.rs").read_text()
    code = source[source.index("impl PackageAuthority {"):source.index("#[cfg(test)]")]
    code = code.replace("signing.certificate.clone()", "copy_der(&signing.certificate)")
    code = code.replace('format!("{byte:02x}")', '{ FORMATS.fetch_add(1,Relaxed); format!("{byte:02x}") }')
    return (FRESH_COUNTER + "\nuse std::io::{self, ErrorKind};\n"
            + wire[wire.index("fn invalid()"):wire.index("/// A strong binder")]
            + wire[wire.index("pub(crate) struct Reader"):wire.index("    pub(crate) fn take")]
            + methods(wire, "take i32 is_empty nullable_utf16 scalars nullable_string string")
            + "\n}\n#[derive(Default)]struct Writer{bytes:Vec<u8>}\nimpl Writer{\n"
            + methods(writer, "i32 string") + "\n}\n"
            + digest[digest.index("pub(crate) fn digest_hex"):digest.index("/// Read through EOF")]
            + "\nmod parcel_info {\n" + info[info.index("pub(crate) struct SigningInfo"):info.index(
                "impl PackageInfo", info.index("pub(crate) struct SigningInfo"))] + "\n}\n"
            + owner[owner.index("const EX_BAD_PARCELABLE"):owner.index("\n", owner.index("const EX_UNSUPPORTED_OPERATION:"))]
            + "\n"
            + owner[owner.index("enum Refusal {"):owner.index("impl Service for PackageAuthority")]
            + SETUP + "\nmod authority { use super::*;\nmod others {use super::*;\n"
            + source[source.index("const GET_NAME_FOR_UID"):source.index("/// Another app")]
            + source[source.index("enum Named"):source.index("/// What a request names")]
            + "\nimpl PackageAuthority {\n"
            + methods(admission, "everyone other seen named_app app_of").replace("pub(super) ", "")
            + methods(projection, "own absent") + "\n}\n" + code + "\n}\n"
            + RUN + "\n}\nfn main(){authority::run()}\n")


SETUP = r"""
static READS:AtomicUsize=AtomicUsize::new(0);
static COPIES:AtomicUsize=AtomicUsize::new(0);
static FORMATS:AtomicUsize=AtomicUsize::new(0);
static PROVIDER:AtomicUsize=AtomicUsize::new(0);
static HASHES:AtomicUsize=AtomicUsize::new(0);
static POLICY:AtomicUsize=AtomicUsize::new(0);
const FIRST_APPLICATION_UID:u32=10000;
const SYSTEM_PACKAGE_NAMES:&[&str]=&["android"];
mod manifest {pub fn is_package_name(name:&str)->bool{name.contains('.')}}
struct Evidence(Option<parcel_info::SigningInfo>);
impl Evidence {
    fn as_ref(&self)->Option<&parcel_info::SigningInfo>{
        READS.fetch_add(1,Relaxed);
        self.0.as_ref()
    }
}
fn copy_der(cert:&[u8])->Vec<u8>{COPIES.fetch_add(1,Relaxed);cert.to_vec()}
struct Call<'a>{uid:u32,code:u32,parcel:&'a [u8]}
struct Manifest{package:String}
struct State{app_id:i32}
struct Installed{manifest:Manifest,state:State,signing:Evidence}
struct Other{installed:Installed}
struct PackageAuthority{
    packages:Vec<Installed>,others:Vec<Other>,microg_compat_enabled:bool,
    single_app_image:bool,system:fn()->Option<()>,
}
fn app(name:&str,id:i32,tag:u8,past:&[u8])->Installed{
    let signing=Evidence((tag!=0).then(||parcel_info::SigningInfo{
        scheme:3, certificate:vec![tag;4096],
        past:past.iter().map(|v|(vec![*v;4096],0)).collect()
    }));
    Installed{manifest:Manifest{package:name.into()},state:State{app_id:id},signing}
}
fn sha256_hex(cert:&[u8])->String{
    assert_eq!(cert.len(),4096);
    HASHES.fetch_add(1,Relaxed);
    digest_hex(&[cert[0];32])
}
mod microg {
    use super::*;
    pub const GOOGLE_SIGNER_DER:&[u8]=b"synthetic";
    pub const GOOGLE_SIGNER_SHA256:&str="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    pub fn may_report_google_signature(enabled:bool,name:&str,digest:&str)->bool{
        POLICY.fetch_add(1,Relaxed);
        enabled && name=="own.test" && digest=="ab".repeat(32)
    }
}
"""


RUN = r"""
pub fn run(){
    let mut a=PackageAuthority{
        packages:vec![app("own.test",10009,0xab,&[1,2,0xab])],
        others:vec![
            Other{installed:app("rot.test",10010,3,&[1,3])},
            Other{installed:app("other.test",10011,4,&[])},
            Other{installed:app("none.test",10012,0,&[])},
        ],microg_compat_enabled:false,single_app_image:true,
        system:||{PROVIDER.fetch_add(1,Relaxed);Some(())},
    };
    let mut expected_reads=0;
    let mut ask=|owner:&PackageAuthority,uid,code,w:Writer,reads,expected:Result<i32,(i32,&str)>| {
        expected_reads+=reads;
        let call=Call{code,uid,parcel:&w.bytes};
        let mut reply=Writer::default();
        reply.i32(0);
        let fresh=FRESH.load(Relaxed);
        let actual=owner.identity(&call,&mut Reader::new(call.parcel),&mut reply);
        let allocations=FRESH.load(Relaxed)-fresh;
        let mut wanted=Writer::default();
        match expected {
            Ok(n)=>{wanted.i32(0).i32(n);}
            Err((code,message))=>{wanted.i32(code).string(message).i32(0);}
        }
        if let Err(Refusal::Exception(code,reason))=actual {
            reply=Writer::default();
            reply.i32(code).string(&reason).i32(0);
        }
        assert_eq!(reply.bytes,wanted.bytes,"transaction {code}");
        allocations
    };
    let own=10009;
    let has=|name:&str,uid:i32,bytes:&[u8],kind:i32|{
        let mut w=Writer::default();
        if name.is_empty(){w.i32(uid);}else{w.string(name);}
        w.i32(bytes.len() as i32);
        w.bytes.extend_from_slice(bytes);
        w.bytes.resize(w.bytes.len().next_multiple_of(4),0);
        w.i32(kind);
        w
    };
    let check=|one:&str,two:&str,user|{
        let mut w=Writer::default();
        w.string(one).string(two).i32(user);
        w
    };
    let uids=|one,two|{let mut w=Writer::default();w.i32(one).i32(two);w};
    let direct=ask(&a,own,170,has("",10009,&[0xab;4096],0),1,Ok(1));
    ask(&a,own,169,has("own.test",0,&[1;4096],0),1,Ok(1));
    ask(&a,own,170,has("",10009,&[0xab;32],1),1,Ok(1));
    assert_eq!(HASHES.load(Relaxed),1);
    ask(&a,own,169,has("own.test",0,&[2;32],1),1,Ok(1));
    assert_eq!(HASHES.load(Relaxed),4);
    ask(&a,own,170,has("",10009,b"synthetic",0),1,Ok(0));
    ask(&a,own,170,has("",10009,b"x",9),1,Ok(0));
    ask(&a,own,170,has("",10012,b"x",9),1,Err((-7,"an unread signature")));
    ask(&a,own,169,has("android",0,&[],0),0,Err((-7,"the platform certificate")));
    ask(&a,own,169,has("hidden.test",0,&[],0),0,Ok(0));
    ask(&a,own,170,uids(10009,-1),0,Err((-4,"certificate")));
    ask(&a,own,170,uids(10009,12),0,Err((-2,"malformed request")));
    let mut tail=has("",10012,b"x",0);
    tail.i32(0);
    ask(&a,own,170,tail,0,Err((-2,"trailing request data")));
    ask(&a,1000,170,has("",10009,b"x",0),0,Err((-7,"uid 10009")));
    assert_eq!(PROVIDER.load(Relaxed),1);
    assert_eq!(POLICY.load(Relaxed),0);
    a.microg_compat_enabled=true;
    ask(&a,own,169,has("own.test",0,b"synthetic",0),1,Ok(1));
    ask(&a,own,170,has("",10009,&[0xbb;32],1),1,Ok(1));
    ask(&a,own,170,has("",10011,&[0xbb;32],1),1,Ok(0));
    ask(&a,own,170,has("",10009,&[1;4096],0),1,Ok(1));
    assert_eq!(POLICY.load(Relaxed),3);
    ask(&a,own,17,check("own.test","rot.test",0),2,Ok(0));
    ask(&a,own,17,check("own.test","other.test",0),2,Ok(-3));
    ask(&a,own,17,check("own.test","own.test",0),2,Ok(0));
    ask(&a,own,17,check("hidden.test","hidden.test",0),0,Ok(-4));
    ask(&a,own,17,check("hidden.test","none.test",1),0,Err((-7,"another user")));
    assert_eq!(PROVIDER.load(Relaxed),3);
    ask(&a,own,18,uids(1000,1000),0,Ok(0));
    ask(&a,own,18,uids(1000,10009),0,Ok(-3));
    ask(&a,own,18,uids(10012,10009),1,Err((-7,"an unread signature")));
    ask(&a,own,18,uids(10009,10012),2,Err((-7,"an unread signature")));
    ask(&a,own,18,uids(10009,10011),2,Ok(-3));
    assert_eq!(POLICY.load(Relaxed),3);
    let mut uid=Writer::default();
    uid.i32(10012);
    let call=Call{code:21,uid:own,parcel:&uid.bytes};
    let mut reply=Writer::default();
    reply.i32(0);
    assert!(a.identity(&call,&mut Reader::new(call.parcel),&mut reply).is_ok());
    let mut wanted=Writer::default();
    wanted.i32(0).string("none.test");
    assert_eq!(reply.bytes,wanted.bytes);
    let cost=(COPIES.load(Relaxed),READS.load(Relaxed),FORMATS.load(Relaxed),direct);
    eprintln!("copies/reads/format/uid_allocs={cost:?} expected_reads={expected_reads}");
    assert_eq!(cost,(0,expected_reads,0,0));
}
"""


class IdentityReads(unittest.TestCase):
    def test_identity_reads(self):
        source = (AUTH / "others.rs").read_text()
        # Require the shared encoder in production, not just its test stand-in.
        self.assertIn("digest_hex(wanted)", source.split("#[cfg(test)]")[0])
        pilot(fixture(source))
