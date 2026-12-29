"""R252-LIM. Standalone descriptor, physical cap and session source contracts."""
import hashlib
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT

ADMIN = ROOT / "interfaces/admin/src"
SESSION = ADMIN / "sessions"
LIMITED = ADMIN / "limited_file.rs"


def run(body):
    # Include the same code used by both facets. Only the POSIX constants
    # are supplied by the harness, which does not link the Admin crate.
    src = r"""
extern crate self as libc;
#[cfg(target_os="macos")]
pub const O_NOFOLLOW: i32 = 0x100;
#[cfg(target_os="macos")]
pub const O_NONBLOCK: i32 = 4;
#[cfg(target_os="linux")]
pub const O_NOFOLLOW: i32 = 0o400000;
#[cfg(target_os="linux")]
pub const O_NONBLOCK: i32 = 0o4000;
use std::{fs, path::Path, io::{self, Read}};
use limited_file::*;
""" + f'#[path="{LIMITED}"] mod limited_file;\nfn main() {{\n' + body + "\n}"
    with tempfile.TemporaryDirectory() as private:
        Path(private, "probe.rs").write_text(src)
        subprocess.run(["rustc", "--edition=2024", "-Awarnings", "probe.rs"], cwd=private,
                       timeout=60, check=True)
        subprocess.run(["mkfifo", "pipe"], cwd=private, timeout=5, check=True)
        subprocess.run(["./probe"], cwd=private, timeout=8, check=True)


class LimitedFile(unittest.TestCase):
    def test_regular(self):
        run(r"""
        fs::write("entry", "data").unwrap();
        std::os::unix::fs::symlink("entry","alias").unwrap();
        let (mut f, m) = regular(Path::new("entry")).unwrap();
        assert_eq!(m.len(),4);
        fs::rename("entry","old").unwrap();
        fs::write("entry","else").unwrap();
        let mut bytes=String::new();
        f.read_to_string(&mut bytes).unwrap();
        assert_eq!(bytes,"data");
        for name in [".","pipe","alias","absent"] {
            assert!(regular(Path::new(name)).is_err(),"{name}");
        }
        """)

    def test_cut(self):
        run(r"""
        assert_eq!(LIMIT,32<<20);
        for (size,lf,visits) in [(0,false,0),(LIMIT,false,2),(LIMIT,true,2),
                                 (LIMIT+1,true,2),(LIMIT+1,false,1)] {
            let mut data=vec![b'x';size as usize];
            if size>0 {
                data[..3].copy_from_slice(b"ok\n");
                if lf {data[LIMIT as usize-1]=b'\n';}
            }
            let mut source=io::Cursor::new(data);
            let mut count=0;
            broker_lines(&mut source,size,|line| {
                if count==0 {assert_eq!(line,b"ok\n");}
                else {assert_eq!(line.len(),LIMIT as usize-3);}
                count+=1;
            }).unwrap();
            assert_eq!(source.position(),size.min(LIMIT));
            assert_eq!(count,visits,"size={size}, lf={lf}");
        }
        """)

    def test_mutation(self):
        run(r"""
        let p=Path::new("log");
        for mutation in ["grow","shorten","replace"] {
            fs::write(p,b"a\npending").unwrap();
            let mut n=0;
            let read=broker(p,|_| {
                n+=1;
                if n==1 {
                    match mutation {
                        "grow"=>fs::OpenOptions::new().write(true).open(p).unwrap().set_len(LIMIT+1).unwrap(),
                        "shorten"=>fs::write(p,b"").unwrap(),
                        _=>{ fs::rename(p,"old").unwrap();fs::write(p,b"b\npending").unwrap(); }
                    }
                }
            });
            assert!(read.is_err(),"{mutation}");
            assert!(n<=2);
        }
        let mut visited=false;
        assert!(broker_lines(&b"short"[..],10,|_|visited=true).is_err());
        assert!(!visited);
        """)

    def test_routes(self):
        self.assertFalse((ADMIN / "sessions.rs").exists())
        facade = (SESSION / "mod.rs").read_text()
        self.assertEqual(hashlib.sha256(facade.split("#[cfg(test)]", 1)[1].encode()).hexdigest(),
                         "6bd8229c8250ee87ab2fa8ac81377943bedb81fc19add7784bd68c05a5da1f93")
        history = (SESSION / "history.rs").read_text()
        self.assertIn("pub fn parse(", (SESSION / "decode.rs").read_text())
        self.assertLess(history.index("owned(s, &runs)"), history.index("details.refresh(&mut s)"))
        self.assertEqual(facade.count("limited_file::regular("), 2)
        for name in ("services", "windows"):
            source = (ADMIN / (name + ".rs")).read_text().split("#[cfg(test)]", 1)[0]
            self.assertNotIn("File::open(", source)
            self.assertIn("limited_file::broker(", source)

    def test_complete(self):
        run(r"""
        for size in [0, 1, LIMIT, LIMIT+1] {
            let mut data=vec![b'y';size as usize];
            if size>=LIMIT {data[LIMIT as usize-1]=b'\n';}
            let mut bytes=0;
            let complete=broker_lines(&data[..],size,|line|bytes+=line.len()).unwrap();
            assert_eq!(bytes as u64,size.min(LIMIT));
            assert_eq!(complete,size<=LIMIT);
        }
        """)

    def test_publication(self):
        from .broker_reader import BrokerReader
        from .offer_report import CASES, collector_source
        collector = collector_source().split("#[cfg(test)]\nmod tests {", 1)[0]
        probe = r"""
#[test]
fn physical_cap() {
    use aether_admin::{services::Services, windows::Scene};
    use std::io::{Seek,SeekFrom,Write};
    let s=fixture();
    let path=log(&s);
    let mut out=fs::File::create(&path).unwrap();
    let end=format!("\nsurfaceflinger: created layer \"Display#9\" parent=None flags=0x80004 metadata=0\n{}",valid());
    out.seek(SeekFrom::Start((32<<20)-end.len() as u64)).unwrap();
    out.write_all(end.as_bytes()).unwrap();
    assert!(read(&s).1.verified());
    out.write_all(b"x").unwrap();
    let (aggregate,report)=read(&s);
    assert!(!report.verified());
    assert_eq!(aggregate.services.published(),1);
    assert_eq!(aggregate.services,Services::read(&s));
    assert_eq!(aggregate.scene,Scene::read(&s));
    assert_eq!(aggregate.scene.unwrap().layers.len(),1);
    fs::rename(&path,s.path.join("old")).unwrap();
    std::os::unix::fs::symlink("old",&path).unwrap();
    assert!(Scene::read(&s).is_none());
    assert_eq!(Services::read(&s).published(),0);
    assert!(FocusVersion::probe(&s).is_err());
}
"""
        BrokerReader.run_case(self, "physical_cap", "#![allow(dead_code)]\n" + collector + CASES + probe)
