"""R249-BC. Join order and failure precedence at the Binder scope boundary."""
import unittest

from .selecao import ROOT, pilot


class BinderCompletion(unittest.TestCase):
    def test_all_started_participants(self):
        source = (ROOT / "src/subsystems/android/binder/context_transport/mod.rs").read_text()
        start = source.index("\n", source.index(".collect();", source.index("let workers: Vec<_> = participants")))
        end = source.index("\n    });\n    result?;", start)
        self.assertNotIn("core::services", source)
        self.assertIn("result?;\n    authority.finish_observation()", source)
        completion = ROOT / "src/core/contracts/completion.rs"
        pilot(f'mod core {{pub mod contracts {{#[path="{completion}"] pub mod completion;}}}}\n'
              + PROBE.replace("JOINS", source[start:end]))


PROBE = r"""
use std::{io,cell::RefCell};
thread_local! {static LOG: RefCell<Vec<u8>>=RefCell::new(Vec::new());}
struct Job(u8, u8, u8);
impl Job {
    fn join(self)->std::thread::Result<io::Result<()>>{
        LOG.with_borrow_mut(|l|l.push(self.0));
        if self.2 & (1 << self.0)!=0 {return Err(Box::new("unexpected internal payload"))}
        if self.1 & (1 << self.0)!=0 {return Ok(Err(io::Error::other(self.0.to_string())))}
        Ok(Ok(()))
    }
}
fn exercise(display:bool, errors:u8, panics:u8)->io::Result<()>{
    let job=|i|Job(i,errors,panics);
    let workers=[job(0),job(1)];
    let compositor=display.then(||(job(3),job(2)));
    let property_workers=[job(4),job(5)];
    JOINS
}
fn main(){
    for (display,errors,panics,expected) in [
        (true,0,0,None),
        (true,63,0,Some("0")),
        (true,60,0,Some("2")),
        (false,48,0,Some("4")),
        (true,1,12,Some("compositor Binder interrompido")),
        (true,0,10,Some("worker Binder interrompido")),
        (true,0,8,Some("canal do compositor Binder interrompido")),
        (false,0,32,Some("property service worker interrupted")),
    ]{
        let result=exercise(display,errors,panics);
        assert_eq!(LOG.take(),if display {vec![0,1,2,3,4,5]}else{vec![0,1,4,5]});
        assert_eq!(result.err().map(|e|e.to_string()).as_deref(),expected);
    }
}
"""
