"""Exercise the sample boundary with synthetic counters, without a hosted process."""
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

from .child_sample import ROOT, sample_prelude
from .selecao import pilot

ACT = ROOT / "src/core/app/activity"
CONTRACT = ROOT / "src/core/contracts/diagnostic_event.rs"


def prelude():
    body = sample_prelude().replace("mod sample {", "mod child_sample {")
    body += f'\n#[path="{CONTRACT}"] mod diagnostic_event;\nuse diagnostic_event::*;\n'
    return body.replace("assert!(DATA.replace(Some(line)).is_none());", """
    assert!(DATA.replace(Some(line)).is_none());
    if MODE.load(Relaxed)==3 {return Err(io::ErrorKind::WriteZero.into())}
    """)


class DiagnosticEvent(unittest.TestCase):
    def test_samples(self):
        artd = (ACT / "binder_domain/artd.rs").read_text()
        event = artd[artd.index("    fn event("):artd.index("\n}", artd.index("    fn event("))]
        service = (ACT / "binder_domain/services.rs").read_text()
        stop = service[service.index("let observed = self"):service.index("Ok(done)", service.index("let observed = self"))]
        phases = ["started", "before_cleanup", "kill_requested.reaped", "already_exited.reaped"]
        values = ["ArtdPhase::" + "".join(p.title() for p in re.split("[_.]", label))
                  for label in phases]
        pairs = ",".join(f'({value},"{label}")' for value, label in zip(values, phases))
        pilot(prelude() + r'''
use std::path::PathBuf;
struct Server {trace:bool, generation:u32, logs:PathBuf}
impl Server {
''' + event + r'''
}
struct Service { control:usize, stop_sample:Option<(PathBuf,ChildEvent)> }
fn request(n:&mut usize,_:&mut Running, real:bool, op:u8)->io::Result<bool>{
    assert!(real);assert_eq!(op,b'T');
    *n+=1;Ok(true)
}
impl Service {
    fn stop(&mut self, child:&mut Running)->io::Result<bool> {
''' + stop + r'''
        Ok(done)
    }
}
fn reset() {
    CLOCK.store(20,Relaxed); QUERIES.store(0,Relaxed); FRESH.store(0,Relaxed);
}
fn main() {
    let mut child = Running(Child{probes:0});
    let mut extra = 0usize;
    for trace in [false,true] {
        for generation in [1,u32::MAX] {
            let server=Server{trace,generation,logs:PathBuf::new()};
            for (phase,label) in [''' + pairs + r'''] {
                reset();
                server.event(&mut child,phase).unwrap();
                let cost=FRESH.load(Relaxed);
                assert_eq!(CLOCK.load(Relaxed),20+2*usize::from(trace));
                assert_eq!(QUERIES.load(Relaxed),usize::from(trace));
                let line=DATA.take();
                if !trace { assert_eq!(cost,0);assert!(line.is_none());continue }
                assert!(line.unwrap().starts_with(&format!(r#"{{"event":"worker.artd-{generation}.{label}","monotonic_ns":20,"pid":33,"#)));
                extra+=cost.checked_sub(1).unwrap();
            }
        }
    }
    for name in ["installd","provider","gatekeeper","keystore","vold"] {
        for mode in [0,3] {
            MODE.store(mode,Relaxed);
            let event=ChildEvent::before_stop(name).unwrap();
            let mut service=Service{control:0,stop_sample:Some((PathBuf::new(),event))};
            reset();
            let result=service.stop(&mut child);
            let cost=FRESH.load(Relaxed);
            assert_eq!(service.control,1); assert!(service.stop_sample.is_none());
            if mode==0 {assert!(result.unwrap())}
            else {assert_eq!(result.unwrap_err().kind(),io::ErrorKind::WriteZero)}
            assert!(DATA.take().unwrap().starts_with(&format!(r#"{{"event":"worker.{name}.before_stop","monotonic_ns":20,"pid":33,"#)));
            assert_eq!(QUERIES.load(Relaxed),1);
            extra+=cost.checked_sub(1).unwrap();
        }
    }
    println!("18 records, extra allocations {extra}");
    assert_eq!(extra,0);
}
''')

    def test_closed(self):
        code = prelude() + r'''
fn main(){
    child_sample::record(Path::new("."),&mut Running(Child{probes:0}),"free text").unwrap();
}
'''
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "reject.rs").write_text(code)
            result = subprocess.run(["rustc", "--edition=2024", "--emit=metadata", "reject.rs"],
                                    cwd=directory, stderr=subprocess.PIPE, text=True)
            self.assertNotEqual(result.returncode, 0, "record still accepts arbitrary text")
            self.assertIn("error[E0308]", result.stderr)
            self.assertIn("expected `ChildEvent`, found `&str`", result.stderr)
        calls = []
        for source, labels in [("installer", ["worker.installer.before_unlock",
                                             "worker.installer.before_dispatch", "shell.wait.end"]),
                               ("managed", ["worker.managed.started", "reuse.server.preflight"])]:
            body = (ACT / "binder_domain" / f"{source}.rs").read_text()
            args = re.findall(r"child_sample::record\([^,]+,[^,]+,\s*(ChildEvent::\w+)", body)
            for arg, label in zip(args, labels, strict=True):
                calls.append(f'assert_eq!({arg}.to_string(),"{label}");')
        pilot(prelude() + '\nfn main(){assert!(ChildEvent::before_stop("netd").is_none());'
              + "".join(calls) + "}\n")
