"""AET-247. Ordered admission, borrowed ABI names, and peak split mappings."""
import unittest

from .container_source import container_source
from .admitted_read import exercise
from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot


def inventory_test(case):
    source = container_source("publication")
    inventory = (ROOT / "src/subsystems/android/package/inventory.rs").read_text()
    methods = source.split("impl Apks<'_> {", 1)[1].split("    fn publish(", 1)[0]
    abis = inventory.split("impl Inventory {", 1)[1].split("\n}", 1)[0]
    check = function(source, "matches_set") if "fn matches_set" in source else ""
    pilot(FRESH_COUNTER + r'''
struct Library{abi:String}
struct Inventory { native:Vec<Library>, sha256:String }
impl Inventory {
''' + abis + r'''
}
struct Manifest { sha256:String, parts: Vec<(String,String)> }
impl Manifest { fn splits(&self)->&[(String,String)]{&self.parts} }
struct Split { name:String, digest:String }
struct Part { split:Split, abis:Vec<String> }
struct Apks<'a>{inventory:&'a Inventory,splits:&'a [Part]}
impl Apks<'_>{
''' + methods + "\n}\n" + check + r'''
fn main(){
    let parts:Vec<_>=(0..64).map(|i| Part {
        split:Split{name:format!("part{i}"),digest:format!("digest{i}")},
        abis:vec!["arm64-v8a".into(),"x86_64".into(),"x86".into()],
    }).collect();
    let inventory=Inventory{native:vec![Library{abi:"x86_64".into()},Library{abi:"x86_64".into()}],
        sha256:"base".into()};
    let apks=Apks{inventory:&inventory,splits:&parts};
''' + case + "\n}")


class ApkSet(unittest.TestCase):
    def test_members(self):
        inventory_test(r'''
    let mut saved=Manifest{sha256:"base".into(),parts:apks.listed()};
    FRESH.store(0,Relaxed);
    assert!(apks.are(&saved));
    let count=FRESH.load(Relaxed);
    saved.parts.swap(0,1);
    assert!(!apks.are(&saved));
    saved.parts.swap(0,1);
    saved.parts[63].0.push('x');
    assert!(!apks.are(&saved));
    saved.parts[63].0.pop();
    saved.parts[63].1.push('x');
    assert!(!apks.are(&saved));
    saved.parts[63].1.pop();
    saved.sha256.push('x');
    assert!(!apks.are(&saved));
    saved.sha256.pop();
    assert!(apks.are(&saved));
    saved.parts.pop();
    assert!(!apks.are(&saved));
    println!("fresh {count}");
    assert_eq!(count,0);
''')

    def test_abis(self):
        inventory_test(r'''
    FRESH.store(0,Relaxed);
    let names=apks.abis();
    let count=FRESH.load(Relaxed);
    assert_eq!(names,["arm64-v8a","x86","x86_64"]);
    assert_eq!(Apks{inventory:&inventory,splits:&[]}.abis(),["x86_64"]);
    let empty=Inventory{native:vec![],sha256:String::new()};
    assert!(Apks{inventory:&empty,splits:&[]}.abis().is_empty());
    println!("fresh {count}");
    assert!(count<=5,"{count} fresh allocations for three unique names");
''')

    def test_post_write(self):
        exercise(r'''
    let dir=locate(&(),"com.a")?;
    let record=receipt_for_test(&dir)?;
    verify_for_test(&dir,&record)?;
    let used=work();
    fs::write("package/2/base.apk","bad")?;
    fs::write("package/2/a.apk","bad")?;
    let err=verify_for_test(&dir,&record).unwrap_err();
    assert!(err.to_string().contains("hash do APK"));
    assert_eq!(work().4,1);
    fs::write("package/2/base.apk","BASE")?;
    let err=verify_for_test(&dir,&record).unwrap_err();
    assert!(err.to_string().contains("hash do split a"));
    assert_eq!(work().4,2);
    assert_eq!(used,(2,0,1,0,3));
''')

    def test_open_order(self):
        exercise(r'''
    container::verify_admitted(app)?;
    let used=work();
    let maps=container::admitted_splits(app)?;
    assert_eq!(maps.len(),2);
    assert_eq!(LIVE.load(SeqCst),2);
    assert_eq!((&*maps[0],&*maps[1]),(b"A".as_slice(),b"B".as_slice()));
    drop(maps);
    assert_eq!(work(),(2,0,2,0,2));
    fs::write("package/2/base.apk","bad")?;
    fs::write("package/2/a.apk","bad")?;
    let err=container::verify_admitted(app).unwrap_err();
    assert!(err.to_string().contains("hash do split a"));
    assert_eq!(work().4,1);
    assert_eq!(used,(2,0,1,0,3));
''')
