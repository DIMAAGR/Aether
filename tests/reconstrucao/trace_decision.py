"""Measure trace selection separately from required child environment copies."""
import re
import unittest

from .selecao import ROOT, pilot

ACTIVITY = ROOT / "src/core/app/activity"


def source(name):
    return (ACTIVITY / (name + ".rs")).read_text()


def scope_case(case):
    grants = source("binder_domain/grants")
    services = source("binder_domain/services")
    code = grants[grants.index('            "health" =>'):grants.index('            "manager" |')]
    begin = services.index("pub(super) struct Profile")
    base = services[begin:services.index("    pub(super) fn command(")]
    prepare = services[services.index("    pub(super) fn prepare("):services.index("    pub(super) fn manager_grants(")]
    advance = services[services.index("    pub(super) fn advance("):services.index("pub(super) fn request(")]
    contract = ROOT / "src/core/contracts/diagnostic_event.rs"
    keys = ROOT / "src/core/constants/environment/mod.rs"
    body = f'#[path="{keys}"] mod env_keys;\n#[path="{contract}"] mod diagnostic_event;\nuse diagnostic_event::ChildEvent;\n' + r'''
use std::{fs::File, io::{self,Read,Write},os::unix::net::UnixStream,
    path::Path,process::{Child,Command},time::Duration,sync::atomic::{AtomicUsize,Ordering::Relaxed}};

static SEARCHES:AtomicUsize=AtomicUsize::new(0);
static OPENS:AtomicUsize=AtomicUsize::new(0);
static GRANTS:AtomicUsize=AtomicUsize::new(0);
static SAMPLES:AtomicUsize=AtomicUsize::new(0);
const FLAG:&str="AETHER_TEST_ACTIVATION_TRACE";

fn searched(command:&Command)->&Command {
    SEARCHES.fetch_add(1,Relaxed);
    command
}

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self){let _=self.0.wait();}
}
fn log(_:&Path,_:&str)->io::Result<File> { File::create("worker.log") }
fn request(_:&mut UnixStream, child:&mut Running, _:bool, op:u8)->io::Result<bool> {
    assert_eq!(op,b'T');
    assert!(child.0.wait()?.success());
    Ok(true)
}
mod child_sample {
    use super::*;
    pub fn record(path:&Path,_:&mut Running,phase:ChildEvent)->io::Result<()> {
        let phase=phase.to_string();
        assert_eq!(path,Path::new("session"));
        assert!(phase.starts_with("worker.") && phase.ends_with(".before_stop"));
        SAMPLES.fetch_add(1,Relaxed);
        Ok(())
    }
}
mod gate_trace {
    use super::*;
    pub fn destination(dir:&Path)->io::Result<File>{
        OPENS.fetch_add(1,Relaxed);
        if dir==Path::new("missing"){ return Err(io::ErrorKind::NotFound.into()); }
        File::create("journal")
    }
}
mod grants {
    use super::*;
    pub struct Session {pub trace:bool, pub reopen:bool}
    pub struct Settings;
    impl Settings {
        pub fn verify(self,_:&Session,_:&mut UnixStream)->io::Result<()> {unreachable!()}
    }
    fn grant(_:&mut Command,_:File){ GRANTS.fetch_add(1,Relaxed); }
    impl Session {
        pub fn settings(&self,_:&Path)->io::Result<Settings>{unreachable!()}
        pub fn configure(&self,role:&str,command:&mut Command,_:&mut UnixStream,logs:&Path)->io::Result<()>{
            match role {
''' + code + r'''
                _=>{}
            }
            Ok(())
        }
    }
}
mod workers {
    use super::*;
''' + base + r'''
    // Skip the platform launcher and copy the same explicit environment
    // into a harmless child. The caller owns its control and process.
    fn command(_: &Profile,parent:Option<&Command>,_:&Path,_:UnixStream)->io::Result<Command>{
        let mut child=Command::new("/usr/bin/true");
        child.env_clear();
        for (k,v) in parent.unwrap().get_envs() {
            if let Some(v)=v { child.env(k,v); } else { child.env_remove(k); }
        }
        Ok(child)
    }
''' + prepare + advance + r'''
    #[allow(unused_variables,unused_mut)]
    pub fn run()->io::Result<()>{
        let mut parent=Command::new("unused");
        let mut session=grants::Session{trace:false,reopen:false};
''' + case + r'''
        Ok(())
    }
}
fn main(){workers::run().unwrap()}
'''
    # The stub's mandatory propagation uses unwrap(), outside this counter.
    pilot(re.sub(r"\b(parent|command)\.get_envs\(\)", r"searched(\1).get_envs()", body))


class TraceDecision(unittest.TestCase):
    def test_plan(self):
        # Count only repeated selection passes. Creating a distinct command
        # still requires propagating the permitted environment and removals.
        domain = "\n".join(source("binder_domain/" + name).split("#[cfg(test)]")[0]
                           for name in ("mod", "participants", "broker"))
        artd = source("binder_domain/artd").split("#[cfg(test)]")[0]
        repeated = [len(re.findall(r"\.get_envs\(\)\s*\.any\(", s)) for s in (domain, artd)]
        scope_case(r'''
        for role in ["installd","apexd","gatekeeperd","keystore","vold"] {
            let (control,_remote)=UnixStream::pair()?;
            let (client,_)=UnixStream::pair()?;
            let _worker=Service::prepare(Service::profile(role).unwrap(),
                 &parent,Path::new("session"),control,client)?;
        }
        println!("domain/artd=%s pending={}",SEARCHES.load(Relaxed));
        assert_eq!(SEARCHES.load(Relaxed),0);
''' % repeated)
        self.assertEqual(repeated, [0, 0])
        self.assertIn("decisions.trace", domain)
        self.assertIn("trace: self.trace", domain)
        self.assertIn(".with_trace(self.trace)", domain)

    def test_grant(self):
        scope_case(r'''
        let (mut control,_)=UnixStream::pair()?;
        let mut actual=Vec::new();
        let mut expected=Vec::new();
        for trace in [false,true] {
            session.trace=trace;
            for value in [None,Some("0"),Some("01"),Some("1")] {
                if let Some(v)=value {parent.env(FLAG,v);} else {parent.env_remove(FLAG);}
                for dir in ["session","missing"] {
                    session.configure("health",&mut parent,&mut control,Path::new(dir))?;
                    let grant=trace && value==Some("1");
                    actual.push((OPENS.swap(0,Relaxed),GRANTS.swap(0,Relaxed),SEARCHES.swap(0,Relaxed)));
                    expected.push((grant as usize,(grant && dir=="session") as usize,trace as usize));
                }
            }
        }
        assert_eq!(actual,expected);
''')

    def test_activation(self):
        scope_case(r'''
        for trace in [false,true] {
            session.trace=trace;
            if trace { parent.env(FLAG,"1"); } else { parent.env_remove(FLAG); }
            for role in ["installd","apexd","gatekeeperd","keystore","vold","netd"] {
                let spec=Service::profile(role).unwrap();
                let marker=spec.marker;
                let name=spec.name;
                let (control,mut peer)=UnixStream::pair()?;
                let (client,_)=UnixStream::pair()?;
                let mut service=Service::prepare(spec,&parent,Path::new("session"),control,client)?;
                assert!(service.stop_sample.is_none(),"dormant {name}");
                peer.write_all(b"?")?;
                assert_eq!(service.advance(&session).unwrap_err().kind(),io::ErrorKind::PermissionDenied);
                assert!(service.stop_sample.is_none());
                peer.write_all(&[marker])?;
                assert!(!service.advance(&session)?);
                let mut pid=[0;4]; peer.read_exact(&mut pid)?;
                assert_ne!(pid,[0;4]);
                let expected=trace && name!="netd";
                assert_eq!(service.stop_sample.as_ref().map(|e|e.1.to_string()),
                           expected.then(||format!("worker.{name}.before_stop")));
                peer.write_all(b"T")?;
                assert!(service.advance(&session)?);
                assert_eq!(SAMPLES.swap(0,Relaxed),expected as usize);
                assert!(service.stop_sample.is_none());
            }
        }
''')
