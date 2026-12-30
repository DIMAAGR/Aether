"""AET-241. Exact text, translation and cost tests, without launching a command."""
from itertools import product
import json
import unittest

from .cli_language import display
from .selecao import ROOT, pilot
from .wire_text import HARNESS


def run(body):
    modules = ROOT / "src/interfaces/cli/natural"
    code = HARNESS.split("const VALUES:")[0].replace("use wire::{Reader, Writer};", "")
    code += "extern crate self as aether;\n" + display() + """
static FOCUS:AtomicUsize=AtomicUsize::new(0);
static DURATION:AtomicUsize=AtomicUsize::new(0);
"""
    for name in ("grammar", "parser", "suggestions", "validation", "vocabulary"):
        if name == "parser":
            src = (modules / "parser/mod.rs").read_text()
            for part in ("launch", "permissions"):
                text = (modules / f"parser/{part}.rs").read_text()
                src = src.replace(f"mod {part};", f"mod {part} {{\n{text}\n}}")
        else:
            src = (modules / f"{name}.rs").read_text()
        if name == "vocabulary":
            for func, counter in (("canonical_focus", "FOCUS"), ("parse_duration_unit", "DURATION")):
                pos = src.index("{", src.index("fn " + func + "(")) + 1
                src = src[:pos] + f"crate::{counter}.fetch_add(1,crate::Relaxed);" + src[pos:]
        code += f"mod {name} {{\n" + src + "\n}\n"
    pilot(code + """
fn words(s:&str)->Vec<String>{s.split_whitespace().map(String::from).collect()}
fn main(){
""" + body + "\n}")


def reference(left, right):
    """Full table oracle for the existing restricted transposition metric."""
    table = [list(range(len(right) + 1))]
    for i, a in enumerate(left, 1):
        row = [i]
        for j, b in enumerate(right, 1):
            cost = min(row[-1] + 1, table[-1][j] + 1, table[-1][j - 1] + (a != b))
            if i > 1 and j > 1 and a == right[j - 2] and b == left[i - 2]:
                cost = min(cost, table[-2][j - 2] + 1)
            row.append(cost)
        table.append(row)
    return table[-1][-1]


class NaturalCost(unittest.TestCase):
    def test_distance(self):
        strings = ["".join(p) for n in range(4) for p in product("aAé😀", repeat=n)]
        expected = [reference(a, b) for a in strings for b in strings]
        run(f'let words={json.dumps(strings,ensure_ascii=False)};\nlet expected:[usize;{len(expected)}]={expected};\n' + r'''
for (i,a) in words.iter().enumerate(){
    for (j,b) in words.iter().enumerate(){
        assert_eq!(suggestions::edit_distance(a,b),expected[i*words.len()+j],"{a} {b}");
    }
}
assert_eq!(suggestions::edit_distance("CA","ABC"),3);
let s="ab".repeat(250);
let (dist,cost)=measured(|| suggestions::edit_distance(&s,"a"));
assert_eq!(dist,499);
eprintln!("distance={dist} cost={cost:?}");
assert!(cost.0<=1 && cost.1==0);
''')

    def test_suggestions(self):
        run(r'''
use suggestions::{closest,format_suggestion};
assert_eq!(closest("xy", &["xy","XY","xz","XyZ","xZ","xZ","zy","xxx"],4),
           ["XyZ","xZ","xZ","xz"]);
assert_eq!(closest("éé", &["àà"],1),["àà"]);
assert_eq!(format_suggestion("porfile",&["profile","cpu"],""),
           "Unknown option \"porfile\".\n\nDid you mean?\n  aether profile");
assert_eq!(format_suggestion("mo",&["no","go"],"check"),
           "Unknown option \"mo\".\n\nDid you mean?\n  check go\n  check no");
assert_eq!(format_suggestion("ww",&["run"],""),"Unknown option \"ww\".");
let bad="x".repeat(4096);
let upper=bad.to_ascii_uppercase();
let (found,cost)=measured(|| closest(&bad,&["cpu","logs","version","thread"],3));
let (_,upper_cost)=measured(|| closest(&upper,&["logs","memory"],3));
assert_eq!(upper_cost,(0,0));
let (none,empty)=measured(|| closest("missing",&["missing","miss"],0));
assert!(found.is_empty() && none.is_empty());
eprintln!("long={cost:?} zero_limit={empty:?}");
assert_eq!((cost,empty),((0,0),(0,0)));
''')

    def test_terms(self):
        run(r'''
use vocabulary::*;
for word in ["YES","FoRce","auto-confirm","SILENT","Silently","UNATTENDED"]{
    assert!(validation::reject_implicit_yes(word).is_err());
}
assert!(resolve_permission("storage access").is_err());
assert!(resolve_permission("not a permission").is_err());
assert_eq!(resolve_permission(" android.permission.X ").unwrap(),"android.permission.X");
assert_eq!(parse_duration_unit("2M",None),None);
assert_eq!(parse_duration_unit("4294967295",Some("M")),None);
let (values,cost)=measured(|| (
    canonical_focus("memory-mapping"),canonical_focus("IPC"),canonical_focus("mEm"),
    parse_duration_unit("2",Some("MiNuTes")),validation::reject_implicit_yes("preview")));
assert_eq!(values,(Some("memory-mapping"),Some("binder"),Some("memory"),Some(120),Ok(())));
eprintln!("term cost={cost:?}");
assert_eq!(cost,(0,0));
''')

    def test_translation(self):
        run(r'''
let cmd=words("run Case.APK with memory mapping and cpu and ipc profiling for 30");
let t=parser::translate(&cmd).unwrap().unwrap();
assert_eq!(t.argv,words("run Case.APK --hold 30 --profile --focus memory-mapping,cpu,binder"));
let counts=(FOCUS.swap(0,Relaxed),DURATION.swap(0,Relaxed));
for bad in ["run x with profiling and benchmark","run x with cpu","run x for 301s",
            "run x for 0","open x with cpu profiling","run x with logs only"]{
    assert!(parser::translate(&words(bad)).is_err(),"{bad}");
}
let args=words("run x on QUICKCORE with error logs for 2 MINUTES");
assert_eq!(parser::translate(&args).unwrap().unwrap().argv,
           words("run x --regime quickcore -l --only err --hold 120"));
assert!(parser::translate(&words("run x --bench")).unwrap().is_none());
eprintln!("focus and duration resolutions={counts:?}");
assert_eq!(counts,(2,1));
''')
