"""T10. Exercise the encoder used by list permissions and the Settings client."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot
from .custo_json import codec


def encode(test):
    command = (ROOT / "src/interfaces/cli/permissions.rs").read_text()
    library = (ROOT / "src/lib.rs").read_text()
    digest = (ROOT / "src/shared/algorithms/digest.rs").read_text()
    exposed = ""
    if "pub fn append_hex(" in library:
        exposed = function(library.replace("pub fn append_hex(", "fn append_hex("), "append_hex")
    counter = FRESH_COUNTER.replace(
        "unsafe { System.realloc(ptr, layout, size) }",
        "if layout.size() >= 131072 { LARGE_GROW.fetch_add(1, Relaxed); } "
        "unsafe { System.realloc(ptr, layout, size) }",
    )
    assert counter != FRESH_COUNTER
    pilot(counter + r'''
use std::io;
static LARGE_GROW: AtomicUsize = AtomicUsize::new(0);
extern crate self as aether;
#[derive(Clone,Copy)]
enum Decision { Allow, DenyOnce, Deny }
impl Decision {
    fn answer(self) -> &'static str {
        match self { Self::Allow => "allow", Self::DenyOnce | Self::Deny => "deny" }
    }
}
struct AppPermissions {
    label:Option<String>,version:Option<String>,target_sdk:Option<String>,
    apk_size:u64,notices_blocked:bool, icon:Option<Vec<u8>>,
    requests:io::Result<Vec<(String,Option<Decision>)>>
}
fn app(icon:Option<Vec<u8>>, n:usize) -> io::Result<AppPermissions> {
    Ok(AppPermissions {
        label:Some("Ç\n".into()), version:None,target_sdk:Some("34".into()),
        apk_size:4,notices_blocked:true,icon,
        requests:Ok((0..n).map(|i| (format!("p{i}\""), match i%4 {
            0=>None,1=>Some(Decision::Allow),2=>Some(Decision::DenyOnce),_=>Some(Decision::Deny)
        })).collect())
    })
}
mod shared { pub mod algorithms {pub mod digest {
''' + function(digest, "append_hex") + "\n}}}\n" + exposed + "\n" + codec() + "\n"
          + function(command, "optional") + "\n" + function(command, "json") + r'''
fn measure(app:&io::Result<AppPermissions>) -> (usize,String) {
    FRESH.store(0, Relaxed);
    let encoded=json("a",app);
    (FRESH.load(Relaxed),encoded)
}
fn main() {
    let err=io::Error::other("bad\"");
    assert_eq!(json("a",&Err(err)), r#"{"package":"a","error":"bad\""}"#);
    let mut bad=app(None,0).unwrap();
    bad.requests=Err(io::Error::other("missing"));
    let head = r#"{"package":"a","label":"Ç\u000a","version":null,"target_sdk":"34","apk_size":4,"notices_blocked":true"#;
    assert_eq!(json("a",&Ok(bad)),format!(r#"{head},"error":"missing"}}"#));
    let (base,plain)=measure(&app(None,0));
    assert_eq!(plain,format!(r#"{head},"permissions":[]}}"#));
''' + test + "\n}\n")


class PermissionsJSON(unittest.TestCase):
    def test_icon_uses_one_output(self):
        encode(r'''
    let mut costs=vec![];
    for n in [0usize,1,256,65536] {
        let bytes:Vec<_>=(0..n).map(|b| b as u8).collect();
        let expected:String=bytes.iter().map(|b|format!("{b:02x}")).collect();
        let (fresh,line)=measure(&app(Some(bytes),0));
        assert_eq!(line,format!(r#"{head},"icon":"{expected}","permissions":[]}}"#));
        costs.push(fresh);
    }
    eprintln!("absent={base} present={costs:?}");
    assert_eq!(costs,[base;4]);
''')

    def test_no_intermediate_permission_rows(self):
        encode(r'''
    let (fresh,line)=measure(&app(Some(vec![0,15,255]),4));
    let rows = r#"[{"name":"p0\"","decision":null},{"name":"p1\"","decision":"allow"},{"name":"p2\"","decision":"deny"},{"name":"p3\"","decision":"deny"}]"#;
    assert_eq!(line,format!(r#"{head},"icon":"000fff","permissions":{rows}}}"#));
    let (many,_) = measure(&app(None,64));
    eprintln!("0 rows={base} 4 rows and icon={fresh} 64 rows={many}");
    // Each name and decision still uses the common escaped-string encoder.
    assert!(many <= base + 2 * 64);
''')

    def test_no_growth_after_large_icon(self):
        encode(r'''
    assert!(base > 0);
    let input=app(Some(vec![255;65536]),64);
    LARGE_GROW.store(0,Relaxed);
    let (_,line)=measure(&input);
    let growth=LARGE_GROW.load(Relaxed);
    eprintln!("large reallocations={growth} line bytes={}",line.len());
    assert!(line.len() > 131072);
    assert_eq!(line.matches("\"decision\":").count(),64);
    assert_eq!(growth,0);
''')
