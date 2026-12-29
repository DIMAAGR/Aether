"""Exercise the actual icon layer and vector code, without ZIP or an APK build."""
from pathlib import Path
import subprocess
import tempfile
import unittest


ICON = Path(__file__).resolve().parents[2] / "src/subsystems/android/package/icon"

PRELUDE = r'''
#![allow(dead_code)]
use std::{fmt::Write, io::{self, ErrorKind::InvalidData}, sync::atomic::{AtomicUsize, Ordering::Relaxed}};
#[derive(Clone)]
enum Value { Color(u32), Reference(u32), Str(String), Int(i32), FloatBits(u32) }
struct Attribute { name: String, value: Value }
enum Event { Start {name: String, attributes: Vec<Attribute>}, End {name: String} }
static RESOLVES: AtomicUsize = AtomicUsize::new(0);
static COLORS: AtomicUsize = AtomicUsize::new(0);

fn resolve(_: &[u8], id: u32) -> io::Result<Value> {
    RESOLVES.fetch_add(1, Relaxed);
    match id {
        1 => Ok(Value::Color(0xff112233)),
        2 => Ok(Value::Str("res/icon.xml".into())),
        3 => Ok(Value::Str("res/icon.png".into())),
        4 => Ok(Value::Str("res/short.png".into())),
        _ => Err(InvalidData.into()),
    }
}
fn field(name: &str, value: Value) -> Attribute {Attribute{name:name.into(),value}}
fn layer_for(value: Value) -> io::Result<Layer> {
    let events = [Event::Start{name:"foreground".into(),attributes:vec![field("drawable",value)]}];
    let table = [0u8];
    let resource = |id| resolve(&table,id);
    let drawable = |path: &str| {
        assert_eq!(path,"res/icon.xml");
        Ok::<_,io::Error>(vec![])
    };
    let read = |path: &str, limit: usize| {
        assert_eq!(limit,1 << 20);
        let png: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";
        Ok::<_,io::Error>(std::borrow::Cow::Borrowed(
            if path=="res/icon.png" {png} else {&png[..23]}))
    };
'''

CASES = r'''
    layer("foreground")
}
#[test]
fn adaptive_layer() {
    use Value::*;
    assert!(matches!(layer_for(Color(7)),Ok(Layer::Color(7))));
    assert!(layer_for(Str("res/icon.xml".into())).is_err());
    assert_eq!(RESOLVES.load(Relaxed),0);
    assert!(matches!(layer_for(Reference(1)),Ok(Layer::Color(0xff112233))));
    assert!(matches!(layer_for(Reference(2)),Ok(Layer::Vector(_))));
    assert!(matches!(layer_for(Reference(3)),Ok(Layer::Bitmap(b)) if b.len()==24));
    assert!(layer_for(Reference(4)).is_err());
    assert!(layer_for(Reference(5)).is_err());
    assert_eq!(RESOLVES.load(Relaxed),5);
}
#[test]
fn path_paints() {
    use Value::*;
    let source=Source{table:&[],drawable:&|_|Err(InvalidData.into())};
    let path=||Event::Start{name:"path".into(),attributes:vec![
        field("pathData",Str("M0 0".into())),field("fillColor",Reference(1)),
        field("strokeColor",Color(0)),field("fillAlpha",FloatBits(0.5f32.to_bits()))]};
    let mut events=vec![Event::Start{name:"vector".into(),attributes:vec![]},path()];
    let mut svg=String::new();
    paths(&source,&events,&mut svg).unwrap();
    assert_eq!(svg,r##"<path fill="#112233" fill-opacity="0.5" stroke="none" fill-rule="nonzero" d="M0 0"/>"##);
    let visits=COLORS.load(Relaxed);
    for _ in 1..32 {events.push(path());}
    RESOLVES.store(0,Relaxed);
    paths(&source,&events,&mut String::new()).unwrap();
    assert_eq!(RESOLVES.load(Relaxed),32);
    events.push(path());
    RESOLVES.store(0,Relaxed);
    assert!(paths(&source,&events,&mut String::new()).is_err());
    assert_eq!(RESOLVES.load(Relaxed),32);
    events.truncate(2);
    if let Event::Start{attributes,..} = &mut events[1] {
        attributes[0].value=Str("<bad>".into());
    }
    assert!(paths(&source,&events,&mut String::new()).is_err());
    assert_eq!(visits,2);
}
'''


class IconCost(unittest.TestCase):
    def run_case(self, name):
        common = (ICON / "mod.rs").read_text()
        source = (ICON / "metadata.rs").read_text()
        vector = (ICON / "vector.rs").read_text()
        types = common[common.index("struct Source"):common.index("fn resolve(")]
        layer = source[source.index("let layer ="):source.index("background = Some(layer")]
        drawing = source[source.index("fn check_png"):]
        drawing += common[common.index("fn attr<"):common.index("#[cfg(test)]\nmod tests")]
        drawing += vector[vector.index("fn color("):].replace("pub(super) fn ", "fn ")
        # Count attribute lookups at the common entry, including the budget check.
        start = drawing.index("{", drawing.index("fn attr<")) + 1
        counter = 'if matches!(name,"fillColor"|"strokeColor"){COLORS.fetch_add(1,Relaxed);}'
        program = PRELUDE + layer + CASES + types + drawing[:start] + counter + drawing[start:]
        with tempfile.TemporaryDirectory() as directory:
            exe = Path(directory) / "icon"
            subprocess.run(["rustc", "--edition=2024", "--test", "-", "-o", exe],
                           input=program, text=True, check=True)
            subprocess.run([exe, name, "--exact", "--nocapture"], check=True)

    def test_adaptive_layer(self):
        self.run_case("adaptive_layer")

    def test_path_paints(self):
        self.run_case("path_paints")
