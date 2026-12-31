"""AET-249. Keep Bundle validation, object lifetimes and byte costs distinct."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT
from .wire_text import HARNESS


ANDROID = ROOT / "src/subsystems/android"


def bundle_source(directory):
    # Keep the real child scope when injecting counters in the synthetic crate.
    root = directory / "bundle"
    source = (root / "mod.rs").read_text()
    for name in ("objects", "images", "validation"):
        inner = (root / (name + ".rs")).read_text()
        source = source.replace(f"mod {name};", f"mod {name} {{\n{inner}\n}}")
    return source


def check(main, *, choice=False, unique=False):
    directory = ANDROID / "binder"
    bundle = bundle_source(directory)
    parcel = (directory / "parcel/mod.rs").read_text().splitlines()
    limit = next(line for line in parcel if "const MAX_PARCEL:" in line)
    # Count bytes requested in large blocks. A growing allocation contributes
    # only its size increase, shrinking an allocation adds zero. No heap walks.
    meter = HARNESS.split("const VALUES:")[0]
    assert meter.count("ALLOC.fetch_add(1, Relaxed);") == 2
    meter = meter.replace("ALLOC.fetch_add(1, Relaxed);",
                          "ALLOC.fetch_add(1, Relaxed); large(layout.size(),0);")
    assert meter.count("GROW.fetch_add(1, Relaxed);") == 1
    meter = meter.replace("GROW.fetch_add(1, Relaxed);",
                          "GROW.fetch_add(1, Relaxed); large(new_size,layout.size());")
    extra = ""
    if choice:
        code = (ANDROID / "activity/authority/accounts/choice.rs").read_text()
        start = code.index("#[derive(Default)]\nstruct Accepts")
        end = code.index("pub(in super::super) fn is_screen", start)
        extra = "type Key=(String,String); struct Intent { extras:Option<PrivateExtras> }\n"
        extra += code[start:end]
        marker = "fn spans(&self, nested: bool) -> io::Result<Vec<Entry<'_>>> {"
        assert bundle.count(marker) == 1
        bundle = bundle.replace(marker, marker + " crate::VISITS.fetch_add(1, crate::Relaxed);")
    if unique:
        marker = "entries.iter().any(|(k, _)| *k == key)"
        assert bundle.count(marker) == 1
        bundle = bundle.replace(marker,
            "entries.iter().any(|(k, _)| {crate::VISITS.fetch_add(1,crate::Relaxed); *k == key})")
    pilot(meter + "use crate::core::constants::units::KIB;\n" + limit + '\n'
          + f'#[path="{directory}/wire.rs"] mod wire;\n'
          + f'#[path="{directory}/kept.rs"] mod kept;\n'
          + '#[allow(unfulfilled_lint_expectations)] mod bundle {\n' + bundle
          + '\nimpl PrivateExtras { pub(super) fn addr(&self)->usize { self.body.as_ptr() as usize } }\n}\n'
          + FIXTURE + extra + main)


FIXTURE = r"""
use std::io::{self,ErrorKind::Unsupported};
use bundle::{Extra,PrivateExtras};
use kept::{Kept,Released};
static VISITS: AtomicUsize = AtomicUsize::new(0);
static LARGE: AtomicUsize = AtomicUsize::new(0);
fn large(size:usize,previous:usize) {
    if size >= 16*1024 { LARGE.fetch_add(size.saturating_sub(previous),Relaxed); }
}
const MAGIC:i32 = 0x4c44_4e42;
const BLOCK:usize = 20*1024;
fn wrap(body:&[u8])->Vec<u8> {
    let mut w=Writer::default();
    w.i32(body.len() as i32);
    if !body.is_empty() { w.i32(MAGIC).bytes.extend_from_slice(body); }
    w.bytes
}
fn private(w:&Writer, positions:&[u64])->PrivateExtras {
    let bytes=wrap(&w.bytes);
    PrivateExtras::read(&mut Reader::with_objects(&bytes,positions)).unwrap().unwrap()
}
fn emit(value:&PrivateExtras)->(Vec<u8>,Vec<u64>) {
    let mut w=Writer::default();
    let mut positions=Vec::new();
    value.write_with_objects(&mut w,&mut positions,|_|false);
    (w.bytes,positions)
}
fn opaque(w:&mut Writer,key:&str,kind:u32,id:i64)->u64 {
    w.string(key).i32(4).i32(BLOCK as i32);
    let at=w.bytes.len();
    w.i32(kind as i32).i32(0).i64(id).i64(if kind==0x73622a85 {id} else {0});
    w.bytes.resize(at+BLOCK,0x61);
    (8+at) as u64
}
fn fails<T>(value:io::Result<T>,kind:io::ErrorKind) {
    assert_eq!(value.err().map(|e|e.kind()),Some(kind));
}
"""


class BundleCost(unittest.TestCase):
    def test_rebuild(self):
        check(r"""
fn main() {
    let mut w=Writer::default();
    w.i32(6).string("discard").i32(0).string("removed");
    let b=opaque(&mut w,"BB",0x73682a85,7);
    let a=opaque(&mut w,"Aa",0x73622a85,11);
    let z=opaque(&mut w,"z",0x73682a85,7);
    let n=opaque(&mut w,"n",0x73622a85,0);
    w.string("x").i32(1).i32(99);
    let mut original=private(&w,&[b,a,z,n]);
    let old=Released::default();
    original.keep(Kept::new(original.handles(),&old),|node|node==11);
    let mut expected=Writer::default();
    expected.i32(6).string("A").i32(9).i32(1);
    let null=opaque(&mut expected,"n",0x73622a85,0);
    expected.string("x").i32(6).i64(-1);
    let h1=opaque(&mut expected,"z",0x73682a85,7);
    // Equal Java hashes. Never break the tie by key text.
    let h2=opaque(&mut expected,"BB",0x73682a85,7);
    let local=opaque(&mut expected,"Aa",0x73622a85,11);
    let bytes=wrap(&expected.bytes);
    LARGE.store(0,Relaxed);
    let (result,cost)=measured(|| original.with(&["discard"],&[
        ("x",Extra::Long(-1)),("A",Extra::Boolean(true))]));
    let large=LARGE.load(Relaxed);
    let mut shown=result.unwrap();
    assert_eq!(shown.nodes(),[0,11]);
    assert_eq!(shown.handles(),[7,7]);
    assert_eq!(emit(&shown),(bytes.clone(),vec![null]));
    assert!(old.take().is_empty());
    drop(original);
    assert_eq!(old.take(),[7,7]);
    let released=Released::default();
    shown.keep(Kept::new(shown.handles(),&released),|node|node==11);
    assert_eq!(emit(&shown),(bytes.clone(),vec![null,h1,h2,local]));
    let omitted=shown.with(&["Aa","BB","z","n"],&[]).unwrap();
    assert!(omitted.nodes().is_empty() && omitted.handles().is_empty());
    drop(shown);
    assert_eq!(released.take(),[7,7]);
    fails(omitted.with(&[],&[("a",Extra::Other)]),Unsupported);
    let mut bad=Writer::default();
    bad.i32(1).string("bad").i32(4).i32(-1);
    fails(PrivateExtras::of(bad.bytes).with(&["bad"],&[("x",Extra::Other)]),InvalidData);
    println!("rebuild large growth {large}, output {}, calls {cost:?}",bytes.len());
    assert!(large <= bytes.len()*3/2);
}
""")

    def test_fill(self):
        check(r"""
fn main() {
    let mut base=Writer::default();
    base.i32(1);
    let at=opaque(&mut base,"id",0x73682a85,17);
    let mut own=private(&base,&[at]);
    let released=Released::default();
    own.keep(Kept::new(vec![17],&released),|_|false);
    let before=own.addr();
    let mut other=Writer::default();
    other.i32(1).string("id").i32(1).i32(42);
    let shadowed=PrivateExtras::of(other.bytes);
    LARGE.store(0,Relaxed);
    let (result,cost)=measured(|| own.filled(shadowed));
    let large=LARGE.load(Relaxed);
    let both=result.unwrap();
    assert_eq!(emit(&both),(wrap(&base.bytes),vec![at]));
    let same=before==both.addr();
    let mut more=Writer::default();
    more.i32(2).string("y").i32(1).i32(1).string("y").i32(1).i32(2);
    let extended=both.filled(PrivateExtras::of(more.bytes)).unwrap();
    let entries=extended.asked_entries().unwrap();
    assert_eq!(entries.len(),3);
    assert_eq!(entries[1].1,Extra::Integer(1));
    assert_eq!(entries[2].1,Extra::Integer(2));
    assert_eq!(emit(&extended).1,[at]);
    assert!(released.take().is_empty());
    drop(extended);
    assert_eq!(released.take(),[17]);
    assert!(PrivateExtras::default().filled(private(&base,&[at])).is_none());
    let bad=|| PrivateExtras::of(vec![1,0,0,0]);
    assert!(bad().filled(PrivateExtras::default()).is_none());
    assert!(private(&base,&[]).filled(bad()).is_none());
    // Empty receiver currently takes over the opaque other directly.
    assert_eq!(PrivateExtras::default().filled(bad()),Some(bad()));
    let many=|n:i32| {
        let mut w=Writer::default();
        w.i32(n);
        for k in 0..n { w.string(&format!("k{k}")).i32(-1); }
        PrivateExtras::of(w.bytes)
    };
    assert!(many(511).filled(private(&base,&[])).is_some());
    assert!(many(512).filled(private(&base,&[])).is_none());
    println!("fill unchanged {same}, large growth {large}, calls {cost:?}");
    assert!(same && large==0);
}
""")

    def test_metadata(self):
        check(r"""
fn metadata(body:&[u8])->Vec<u8> {
    let mut w=Writer::default();
    w.i32(1).bytes.extend(wrap(body));
    w.i32(4096).i32(71);
    w.bytes
}
fn picture(w:&mut Writer,key:&str,kind:i32) {
    let mut part=Writer::default();
    part.string("android.graphics.Bitmap").i32(12);
    w.string(key).i32(kind).i32(part.bytes.len() as i32).bytes.extend(part.bytes);
}
fn common(w:&mut Writer) {
    let mut part=Writer::default();
    part.string("example.Metadata");
    part.bytes.resize(BLOCK,0x5a);
    w.string("title").i32(0).string("🙂");
    w.string("opaque").i32(4).i32(BLOCK as i32).bytes.extend(part.bytes);
    // A field with a length but no readable class name stays opaque.
    w.string("odd").i32(4).i32(3).i32(-1);
}
fn main() {
    use bundle::without_pictures as clean;
    for data in [vec![0,0,0,0,7],metadata(&[]),metadata(&0i32.to_le_bytes())] {
        assert_eq!(clean(&data).unwrap(),data);
    }
    let mut all=Writer::default();
    all.i32(3);
    for kind in [4,11,2] {picture(&mut all,"art",kind);}
    assert_eq!(clean(&metadata(&all.bytes)).unwrap(),metadata(&0i32.to_le_bytes()));
    let mut body=Writer::default();
    body.i32(5);
    picture(&mut body,"a",4);
    common(&mut body);
    picture(&mut body,"b",4);
    let mut wanted=Writer::default();
    wanted.i32(3);
    common(&mut wanted);
    let expected=metadata(&wanted.bytes);
    let input=metadata(&body.bytes);
    LARGE.store(0,Relaxed);
    let (result,cost)=measured(|| clean(&input));
    let large=LARGE.load(Relaxed);
    assert_eq!(result.unwrap(),expected);
    assert_eq!(clean(&expected).unwrap(),expected);
    for (kind,error) in [(99,Unsupported),(4,InvalidData),(10,InvalidData)] {
        let mut w=Writer::default();
        w.i32(1).string("bad").i32(kind).i32(-1);
        fails(clean(&metadata(&w.bytes)),error);
    }
    let mut extra=Writer::default();
    extra.i32(1).string("x").i32(-1).i32(45);
    fails(clean(&metadata(&extra.bytes)),InvalidData);
    let mut partial=expected.clone();
    partial.pop();
    fails(clean(&partial),InvalidData);
    let mut unusual=input.clone();
    unusual[0]=2;
    assert_eq!(clean(&unusual).unwrap(),expected);
    println!("metadata large growth {large}, output {}, calls {cost:?}",expected.len());
    assert!(large <= expected.len()*3/2);
}
""")

    def test_choice(self):
        check(r"""
fn options(w:&mut Writer) -> u64 {
    w.string("addAccountOptions").i32(3);
    let mut inner=Writer::default();
    inner.i32(1).string("enabled").i32(9).i32(1);
    let at=w.bytes.len() as u64+8;
    w.bytes.extend(wrap(&inner.bytes));
    at
}
fn request(w:&Writer, places:&[u64])->io::Result<Accepts> {
    Accepts::read(&Intent{extras:Some(private(w,places))})
}
fn main() {
    assert!(Accepts::read(&Intent{extras:None}).unwrap().options.is_none());
    let mut value=Writer::default();
    value.string("android.accounts.Account").string("A").string("T");
    let mut list=Writer::default();
    list.i32(1).i32(4).i32(value.bytes.len() as i32).bytes.extend(&value.bytes);
    let mut w=Writer::default();
    w.i32(6).string("allowableAccounts").i32(11).i32(list.bytes.len() as i32)
        .bytes.extend(list.bytes);
    w.string("allowableAccountTypes").i32(14).i32(1).string("T");
    w.string("selectedAccount").i32(4).i32(value.bytes.len() as i32).bytes.extend(value.bytes);
    w.string("authTokenType").i32(0).string("access");
    w.string("addAccountRequiredFeatures").i32(14).i32(1).string("music");
    options(&mut w);
    VISITS.store(0,Relaxed);
    let result=request(&w,&[]).unwrap();
    let with=VISITS.load(Relaxed);
    assert_eq!(result.accounts.unwrap(),[("T".to_string(),"A".to_string())]);
    assert_eq!(result.types.unwrap(),["T"]);
    assert_eq!(result.selected,Some(("T".into(),"A".into())));
    assert_eq!(result.kind.as_deref(),Some("access"));
    assert_eq!(result.features.unwrap(),["music"]);
    assert_eq!(result.options.unwrap().whole_entries().unwrap(),
        [("enabled".into(),Extra::Boolean(true))]);
    let mut absent=Writer::default();
    absent.i32(1).string("irrelevant").i32(-1);
    VISITS.store(0,Relaxed);
    assert!(request(&absent,&[]).unwrap().options.is_none());
    let without=VISITS.load(Relaxed);
    let mut duplicate=Writer::default();
    duplicate.i32(2).string("addAccountOptions").i32(-1);
    options(&mut duplicate);
    assert!(request(&duplicate,&[]).unwrap().options.is_none());
    let mut wrong=Writer::default();
    wrong.i32(1).string("addAccountOptions").i32(1).i32(0);
    fails(request(&wrong,&[]),InvalidData);
    let mut truncated=Writer::default();
    truncated.i32(1).string("addAccountOptions").i32(3).i32(40).i32(MAGIC);
    fails(request(&truncated,&[]),InvalidData);

    // Valid nested envelope containing a listed object. Filter errors first.
    for invalid_filter in [false,true] {
        let mut outer=Writer::default();
        outer.i32(3);
        let outside=opaque(&mut outer,"other",0x73682a85,3);
        outer.string("addAccountOptions").i32(3);
        let mut nested=Writer::default();
        nested.i32(1);
        let inside=8+outer.bytes.len() as u64+opaque(&mut nested,"obj",0x73682a85,4);
        outer.bytes.extend(wrap(&nested.bytes));
        outer.string(if invalid_filter {"allowableAccounts"} else {"ordinary"}).i32(1).i32(7);
        if invalid_filter { fails(request(&outer,&[inside]),InvalidData); }
        else {
            fails(request(&outer,&[inside]),Unsupported);
            assert!(request(&outer,&[outside]).unwrap().options.is_some());
        }
    }
    println!("outer spans with options {with}, without {without}");
    assert_eq!((with,without),(1,1));
}
""",choice=True)

    def test_unique(self):
        check(r"""
fn field(w:&mut Writer,key:&str) { w.string(key).i32(1).i32(7); }
fn decode(w:&Writer) -> io::Result<Option<Vec<(String,bundle::Value)>>> {
    bundle::read(&mut Reader::new(&wrap(&w.bytes)))
}
// A cost model on decoded keys, independent from production. Count shifted
// indices too, to make the cost of reverse order explicit.
fn indexed(keys:&[(String,bundle::Value)]) -> (usize,usize) {
    let mut order:Vec<usize>=Vec::with_capacity(keys.len());
    let (mut comparisons,mut shifted)=(0,0);
    for (i,(key,_)) in keys.iter().enumerate() {
        let at=order.binary_search_by(|&prior| {
            comparisons+=1;
            keys[prior].0.cmp(key)
        }).unwrap_err();
        shifted+=order.len()-at;
        order.insert(at,i);
    }
    (comparisons,shifted)
}
fn main() {
    for n in [0,1,2,8,512] {
        for reverse in [false,true] {
            let mut w=Writer::default();
            w.i32(n);
            for i in 0..n {
                let index=if reverse {n-1-i} else {i};
                field(&mut w,&format!("same.prefix.{index:04}"));
            }
            let bytes=wrap(&w.bytes);
            VISITS.store(0,Relaxed);
            let (result,cost)=measured(||bundle::read(&mut Reader::new(&bytes)));
            let checks=VISITS.load(Relaxed);
            let entries=result.unwrap().unwrap();
            assert_eq!(entries.len(),n as usize);
            let (index_cost,alloc)=measured(||indexed(&entries));
            if n==512 { assert!(index_cost.0 < checks); }
            println!("n={n} reverse={reverse} checks={checks} calls={cost:?} index={index_cost:?} index_calls={alloc:?}");
        }
    }
    let mut distinct=Writer::default();
    distinct.i32(2);
    field(&mut distinct,"BB");
    field(&mut distinct,"Aa");
    let parsed=decode(&distinct).unwrap().unwrap();
    assert_eq!(parsed[0].0,"BB");
    assert_eq!(parsed[1].0,"Aa");
    for malformed_first in [true,false] {
        let mut w=Writer::default();
        w.i32(3);
        field(&mut w,"x");
        if malformed_first { w.string("x").i32(99); field(&mut w,"x"); }
        else { field(&mut w,"x"); w.string("x").i32(99); }
        fails(decode(&w),if malformed_first {Unsupported} else {InvalidData});
    }
    let mut excess=Writer::default();
    excess.i32(513);
    for i in 0..513 { field(&mut excess,&format!("{i}")); }
    fails(decode(&excess),InvalidData);
    let mut trailing=Writer::default();
    trailing.i32(1);
    field(&mut trailing,"x");
    trailing.i32(9);
    fails(decode(&trailing),InvalidData);
}
""",unique=True)
