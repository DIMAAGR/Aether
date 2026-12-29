"""Installer handoff. Real Darwin queue, only the observer and session set controlled."""
import unittest

from .rights_cost import probe, ROOT


def outcome(case):
    base = ROOT / "src/subsystems/android/activity/authority/package_installer"
    module = base / "completion.rs"
    if module.exists():
        source = module.read_text()
    else:
        original = base.with_suffix(".rs").read_text()
        code = original[original.index("    pub(super) fn finish_installs("):
                        original.index("    fn deliver_status(")]
        source = "use super::*;\nimpl<A:App> ActivityAuthority<'_,A>{\n" + code.replace(
            "pub(super) fn finish_installs", "pub(in super::super) fn finish_installs") + "}\n"
    # Keep the real adapter and count its invocations at the call boundary.
    source = source.replace("crate::platforms::fd_events", "super::events")
    probe(r'''
    mod installer {
        use std::{cell::Cell,collections::BTreeMap,io,fs,path::{Path,PathBuf},
                  os::fd::{AsFd,BorrowedFd}};
        use crate::directory_changes::DirectoryChanges;
        pub mod events {
            pub(crate) use crate::fd_events::Interest;
            use super::*;
            pub fn poll_one(i:Interest<'_>,d:Option<std::time::Duration>)
                -> io::Result<crate::fd_events::Ready> {
                POLLS.set(POLLS.get()+1);
                assert_eq!(d,Some(std::time::Duration::ZERO));
                if FAIL.get(){return Err(io::ErrorKind::Interrupted.into())}
                crate::fd_events::poll_one(i,d)
            }
        }
        thread_local!{
            static POLLS:Cell<usize>=Cell::new(0);
            static FAIL:Cell<bool>=Cell::new(false);
        }
        const STATUS_SUCCESS:i32=0;
        const STATUS_FAILURE_ABORTED:i32=3;
        const REJECTED:&str="cancel";
        struct Others {
            changes:DirectoryChanges,
            race:Cell<bool>,
            visible:bool,
            signal:bool,
        }
        impl Others{
            fn has_apk(&self,d:&str)->bool{
                if self.race.replace(false){
                    fs::write("apps/new","published").unwrap();
                    fs::remove_file("one/base.apk").unwrap();
                }
                self.visible || d=="done"
            }
            fn packages_signal(&self)->Option<BorrowedFd<'_>>{
                self.signal.then(||self.changes.as_fd())
            }
        }
        struct Start {others:Option<Others>}
        struct Session{kept:bool,staging:PathBuf,digest:Option<String>}
        struct Installer{sessions:BTreeMap<i32,Session>}
        trait App{}
        impl App for (){}
        struct ActivityAuthority<'a,A>{app:&'a A,start:Start,installer:Installer,ended:Vec<(i32,i32)>}
        impl<A> ActivityAuthority<'_,A>{
            fn end_session(&mut self,id:i32,status:i32,message:Option<&str>){
                assert!(self.installer.sessions.remove(&id).unwrap().kept);
                assert_eq!(message,(status!=0).then_some(REJECTED));
                self.ended.push((id,status));
            }
        }
        mod completion {
''' + source + r'''
        }
        pub fn exercise()->io::Result<()>{
            fs::create_dir("apps")?;
            let watched=fs::File::open("apps")?;
            let changes=DirectoryChanges::new()?;
            changes.follow(&watched)?;
            let mut sessions=BTreeMap::new();
            for (n,name) in ["one","two","three","private"].iter().enumerate(){
                fs::create_dir(name)?;
                sessions.insert(n as i32+1,Session{kept:n!=3,staging:name.into(),digest:Some(name.to_string())});
            }
            let others=Others{changes,race:Cell::new(false),visible:false,signal:true};
            let mut a=ActivityAuthority{app:&(),start:Start{others:Some(others)},installer:Installer{sessions},ended:vec![]};
''' + case + r'''
            assert!(a.installer.sessions.contains_key(&4));
            Ok(())
        }
    }
    installer::exercise()?;
''')


class InstallerCompletion(unittest.TestCase):
    def test_uppercase(self):
        outcome(r'''
            fs::write("one/base.APK","x")?;
            fs::write("two/feature.ApK","x")?;
            fs::write("three/zip","x")?;
            a.start.others.as_mut().unwrap().signal=false;
            a.finish_installs();
            assert_eq!(a.ended,[(3,3)]);
            assert_eq!(POLLS.get(),0);
''')

    def test_io(self):
        outcome(r'''
            fs::remove_dir("one")?;
            fs::write("one","not a directory")?;
            fs::remove_dir("two")?;
            a.finish_installs();
            assert_eq!(a.ended,[(2,3),(3,3)]);
            fs::remove_file("one")?;
            a.finish_installs();
            assert_eq!(a.ended,[(2,3),(3,3),(1,3)]);
''')

    def test_race(self):
        outcome(r'''
            for d in ["one","two","three"]{fs::write(format!("{d}/base.apk"),"x")?}
            a.finish_installs();
            assert!(a.ended.is_empty());
            assert_eq!(POLLS.get(),0);
            a.start.others.as_ref().unwrap().race.set(true);
            a.finish_installs();
            assert!(a.ended.is_empty(),"premature result {:?}",a.ended);
            assert_eq!(POLLS.get(),1);
            let others=a.start.others.as_mut().unwrap();
            assert!(others.changes.next().is_some(),"probe consumed the signal");
            others.visible=true;
            a.finish_installs();
            a.finish_installs();
            assert_eq!(a.ended,[(1,0),(2,0),(3,0)]);
            assert_eq!(POLLS.get(),1);
''')

    def test_batched(self):
        outcome(r'''
            a.installer.sessions.get_mut(&2).unwrap().digest=Some("done".into());
            FAIL.set(true);
            a.finish_installs();
            assert_eq!(a.ended,[(2,0)]);
            assert_eq!(POLLS.get(),1);
            FAIL.set(false);
            a.finish_installs();
            assert_eq!(a.ended,[(2,0),(1,3),(3,3)]);
            assert_eq!(POLLS.get(),2);
''')
