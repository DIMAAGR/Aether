"""Isolated CLI presentation and hand-off. No SDK, guest, or external collector."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot


CLI = ROOT / "src/interfaces/cli"
EXIT = (CLI / "exit.rs").read_text()
EXIT = "mod exit {\n" + EXIT[EXIT.index("pub(super) const"):EXIT.index("pub(super) fn")] + "}\n"
INVENTORY = (ROOT / "src/subsystems/android/package/inventory.rs").read_text()
MODELS = r'''
use std::path::Path;
use std::fmt::Write as _;
const LIBRARY_ALIGNMENT: u64 = 16384;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DexHeader { file_size: u32, version: u32, class_defs: u32 }
#[derive(Clone, Debug, PartialEq, Eq)]
struct Activity {
    name: String, is_alias: bool, enabled: bool, target_activity: Option<String>,
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    version_code: Option<i64>, version_name: Option<String>, package: String,
    min_sdk: Option<String>, target_sdk: Option<String>, launcher_activity: Option<String>,
    activities: usize, services: usize, providers: usize, receivers: usize,
    permissions: Vec<String>, shared_user_id: Option<String>, processes: Vec<String>,
    activity_declarations: Vec<Activity>,
}
''' + INVENTORY[INVENTORY.index("#[derive"):INVENTORY.index("/// What the manifest")] + \
    INVENTORY[INVENTORY.index("impl Inventory {"):].split("\n}", 1)[0] + r'''
}
fn sample() -> Inventory {
    Inventory {
        sha256: "abc".into(), entries: 7, size: 100,
        manifest: Manifest { package: "org.sample".into(), ..Default::default() },
        dex: vec![], native: vec![],
    }
}
fn lib(abi: &str, stored: bool, data_offset: u64) -> NativeLibrary {
    NativeLibrary {
        abi: abi.into(), path: format!("lib/{abi}/a.so"), stored, data_offset,
        known_abi: abi == "x86", size: 9, sha256: "def".into(),
    }
}
'''


class CliInspection(unittest.TestCase):
    def test_apk(self):
        render = function((CLI / "inspect.rs").read_text(), "render")
        pilot(FRESH_COUNTER + MODELS + render + r'''
fn main() {
    let path = Path::new("a.apk");
    let mut inv = sample();
    let head = "APK: a.apk (100 bytes)\nsha256: abc\nZIP: 7 entradas validadas (caminhos, duplicatas, sobreposição e limites)\npacote: org.sample\n";
    let end = "inspeção estática: nenhum código do APK foi executado\n";
    assert_eq!(render(path, &inv), format!("{head}versão: (ausente) ((ausente))
SDK: mínimo (ausente), alvo (ausente)
Activity inicial: (nenhuma com MAIN e LAUNCHER)
Activities declaradas: 0
componentes: 0 service, 0 provider, 0 receiver
DEX: nenhum
ABIs nativas: nenhuma
{end}"));
    inv.manifest = Manifest {
        package: "org.sample".into(), version_code: Some(0), version_name: Some("β".into()),
        min_sdk: Some("20".into()), target_sdk: Some("Z".into()),
        launcher_activity: Some("Main".into()), activities: 2, providers: 1,
        activity_declarations: vec![
            Activity { name:"Main".into(), is_alias:false, enabled:true, target_activity:None },
            Activity { name:"É\n".into(), is_alias:true, enabled:false, target_activity:Some("A\t".into()) },
        ],
        permissions: vec!["x\n".into()], shared_user_id: Some("id".into()), processes: vec!["p\r".into()],
        ..Default::default()
    };
    inv.dex.push(DexFile {name:"classes.dex".into(),header:DexHeader {file_size:5,version:39,class_defs:1}});
    inv.native = vec![lib("x86", true, 16384), lib("a", true, 1), lib("x86", false, 0)];
    FRESH.store(0,Relaxed);
    let out = render(path,&inv);
    let small = FRESH.load(Relaxed);
    assert_eq!(out,format!("{head}versão: 0 (β)
SDK: mínimo 20, alvo Z
Activity inicial: Main
Activities declaradas: 2
  activity: Main
  activity-alias: É\\n -> A\\t (desabilitada)
componentes: 0 service, 1 provider, 0 receiver
  uses-permission: x\\n
sharedUserId: id
android:process: p\\r
DEX: classes.dex (5 bytes, versão 39, 1 classe(s), Adler-32 conferido)
ABIs nativas: a, x86
  lib/x86/a.so: 9 bytes, sem compressão, dados em 0x4000 (alinhados a 16 KiB)
    sha256: def
  lib/a/a.so: 9 bytes, sem compressão, dados em 0x1 (não alinhados a 16 KiB), ABI desconhecida
    sha256: def
  lib/x86/a.so: 9 bytes, comprimida
    sha256: def
{end}"));
    inv.manifest.activity_declarations.resize(128,inv.manifest.activity_declarations[1].clone());
    inv.manifest.activities = 128;
    inv.native.resize(128,inv.native[0].clone());
    FRESH.store(0,Relaxed);
    let many = render(path,&inv);
    let large = FRESH.load(Relaxed);
    assert_eq!(many.matches("activity-alias:").count(),127);
    assert_eq!(many.matches("sha256: def").count(),128);
    eprintln!("apk allocations {small} -> {large}");
    assert_eq!(small,large);
}
''')

    def test_container(self):
        render = function((CLI / "inspect/container.rs").read_text(), "render")
        pilot(FRESH_COUNTER + MODELS + render + r'''
struct Report { inventory: Inventory, manifest: Schema }
struct Details { instance: String, signers: Vec<String> }
struct Schema {
    schema: (u32,u32), package: String, base: String, sha256: String,
    details: Option<Details>, unknown: Vec<String>
}
impl Schema { fn generation(&self) -> u32 { 3 } }
fn main() {
    let path = Path::new("a.aet");
    let mut report = Report { inventory: sample(), manifest: Schema {
        schema:(1,2), package:"org.sample".into(), base:"base.apk".into(), sha256:"abc".into(),
        details:None, unknown:vec![],
    }};
    let head = "resultado: verificado\ncontainer: a.aet\nschema: 1.2\npacote: org.sample\n";
    let apk = "APK: base.apk\nsha256: abc (conferido)\n";
    let end = "inspeção estática: assinatura não conferida, nenhum código executado\n";
    assert_eq!(render(path,&report),format!("{head}versão: 0 (ausente)\ngeração: 3\nABIs: nenhuma\n{apk}{end}"));
    report.inventory.manifest.version_name = Some("β\n".into());
    report.inventory.native = vec![lib("x86",false,3),lib("a",true,7)];
    report.manifest.details = Some(Details {instance:"id".into(),signers:vec!["a".into(),"b".into()]});
    report.manifest.unknown = vec!["x".into(),"z\t".into()];
    FRESH.store(0,Relaxed);
    let out = render(path,&report);
    let small = FRESH.load(Relaxed);
    assert_eq!(out,format!("{head}versão: 0 (β\\n)\ngeração: 3\nABIs: a, x86\n{apk}instância: id\nsignatário declarado: a\nsignatário declarado: b\ncampos de versão mais nova, não interpretados: x, z\\t\n{end}"));
    report.manifest.details.as_mut().unwrap().signers.resize(128,"s".into());
    FRESH.store(0,Relaxed);
    let many = render(path,&report);
    let large = FRESH.load(Relaxed);
    assert_eq!(many.matches("signatário declarado:").count(),128);
    eprintln!("container allocations {small} -> {large}");
    assert_eq!(small,large);
}
''')

    def test_gapps(self):
        source = CLI / "gapps"
        run = function((source / "mod.rs").read_text(), "run").replace("pub(super) ", "")
        run += f'\n#[path="{source / "render.rs"}"] mod render;\n'
        pilot(FRESH_COUNTER + EXIT + run + r'''
use std::io::Write;
const USAGE:&str="usage";
fn usage_error(s:&str)->i32 {assert_eq!(s,USAGE);exit::USAGE}
static OPEN: AtomicUsize = AtomicUsize::new(0);
static COST: AtomicUsize = AtomicUsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);
enum ErrorKind { Io, Limit }
struct Error { kind:ErrorKind }
impl std::fmt::Display for Error {
    fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result {f.write_str("synthetic")}
}
struct Inventory;
impl Inventory {
    fn to_json(self)->String {MODE.store(1,Relaxed); "{}".into()}
    fn to_text(self)->String {MODE.store(2,Relaxed); "report".into()}
}
fn inspect(path:&str)->Result<Inventory,Error>{
    OPEN.fetch_add(1,Relaxed);
    COST.fetch_add(FRESH.load(Relaxed),Relaxed);
    match path {
        "io"=>Err(Error{kind:ErrorKind::Io}),
        "limit"=>Err(Error{kind:ErrorKind::Limit}),
        "café.zip"|""=>Ok(Inventory),
        _=>panic!("wrong input"),
    }
}
fn check(args:&[&str],status:i32,mode:usize){
    let input:Vec<String>=args.iter().map(|a|a.to_string()).collect();
    OPEN.store(0,Relaxed); MODE.store(0,Relaxed);
    FRESH.store(0,Relaxed);
    let result=run(&input);
    if status==2 {COST.fetch_add(FRESH.load(Relaxed),Relaxed);}
    assert_eq!(result,status);
    assert_eq!(MODE.load(Relaxed),mode);
    assert_eq!(OPEN.load(Relaxed),usize::from(status!=2));
}
fn main(){
    check(&["inspect","café.zip"],0,2);
    check(&["inspect","--json","café.zip"],0,1);
    check(&["inspect","café.zip","--json"],0,1);
    check(&["inspect",""],0,2);
    check(&["inspect","io"],4,0);
    check(&["inspect","limit"],3,0);
    for args in [&[][..], &["inspect"], &["inspect","--json"], &["inspect","--json","--json"],
                 &["inspect","-","--json"], &["inspect","--json","-"], &["other","café.zip"],
                 &["inspect","café.zip","--JSON"], &["inspect","--json","café.zip","--json"]] {
        check(args,2,0);
    }
    check(&vec!["a";2048],2,0);
    assert_eq!(COST.load(Relaxed),0);
}
''')

    def test_forward(self):
        supervise = function((CLI / "call.rs").read_text(), "supervise").replace("pub(super) ", "")
        mark = "let library = library.display().to_string();"
        self.assertEqual(supervise.count(mark), 1)
        supervise = supervise.replace(mark, mark + "\nORIGINAL.store(library.as_ptr() as usize,Relaxed);")
        args = (CLI / "args.rs").read_text()
        models = args[args.index("pub(super) enum Target"):args.index("/// " + chr(96) + "call [")].replace("pub(super) ", "")
        outcome = (ROOT / "src/core/contracts/supervision.rs").read_text()
        pilot(EXIT + models + outcome[outcome.index("use std::time"):] + supervise + r'''
use std::path::{Path,PathBuf};
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static ORIGINAL:AtomicUsize=AtomicUsize::new(0);
static COPIES:AtomicUsize=AtomicUsize::new(0);
static CASE:AtomicUsize=AtomicUsize::new(0);
static CALLS:AtomicUsize=AtomicUsize::new(0);
const RUNNER_MODE:&str="runner";
mod supervisor {
    use super::*;
    pub fn signal_name(signal:i32)->&'static str {assert_eq!(signal,9);"KILL"}
    pub fn run(exe:&Path,args:&[String],timeout:Duration)->std::io::Result<Outcome>{
        CALLS.fetch_add(1,Relaxed);
        assert!(exe.is_absolute());
        assert_eq!(timeout,Duration::from_secs(3));
        assert_eq!(args[0],RUNNER_MODE);
        assert_eq!(Path::new(&args[2]),std::env::current_dir().unwrap().join("café.so"));
        if ORIGINAL.load(Relaxed)!=args[2].as_ptr() as usize {COPIES.fetch_add(1,Relaxed);}
        let case=CASE.load(Relaxed);
        if case%2==0 {
            assert_eq!(args[1],"call");
            assert_eq!(&args[3..],&["sym","-9223372036854775808","0","9223372036854775807"]);
        } else {
            assert_eq!(args[1],"probe");
            assert_eq!(args.len(),3);
        }
        let termination=match case {
            0=>Termination::Exited(0),1=>Termination::Exited(3),2=>Termination::Exited(4),
            3=>Termination::Exited(2),4=>Termination::Signaled{signal:9,core_dumped:true},
            5=>Termination::TimedOut(timeout),
            _=>return Err(std::io::Error::other("synthetic")),
        };
        Ok(Outcome{pid:77,termination,stdout:String::new(),stderr:String::new()})
    }
}
fn main(){
    for (i,expected) in [0,3,4,5,5,6,4].into_iter().enumerate(){
        CASE.store(i,Relaxed);
        let target=if i%2==0 {Target::Call{symbol:"sym".into(),args:vec![i64::MIN,0,i64::MAX]}} else {Target::Probe};
        let request=Request{target,library:"café.so".into(),timeout:Duration::from_secs(3)};
        assert_eq!(supervise(&request),expected);
        assert_eq!(CALLS.load(Relaxed),i+1);
    }
    assert_eq!(COPIES.load(Relaxed),0);
}
''')
