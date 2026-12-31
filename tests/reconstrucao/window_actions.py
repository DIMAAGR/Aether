"""AET-241. Exercise the real action socket without starting an AppKit process."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def actions():
    source = (ROOT / "src/platforms/macos/window_actions.rs").read_text()
    product = source[:source.index('#[cfg(all(test, feature = "keystore"))]')]
    product = product.replace('#[cfg(any(test, feature = "keystore"))]', '')
    product = product.replace('#[cfg(feature = "keystore")]', '')
    return r"""
mod fd_events {
    pub fn pipe_has_data(_:std::os::fd::BorrowedFd<'_>)->std::io::Result<bool> {Ok(false)}
}
mod actions {
""" + product + "\n}\nuse actions::*;\n"


class WindowActions(unittest.TestCase):
    def test_production_settings_entry(self):
        pilot(actions() + r"""
// An inherent method would shadow this trait and change the return type.
trait TestOnlyProbe { fn open_settings(&mut self, _: &str) {} }
impl TestOnlyProbe for WindowActions {}
fn main() {
    let _: fn(&mut WindowActions, &str) = WindowActions::open_settings;
}
""")

    def test_sheet_owner(self):
        pilot(actions() + r"""
use std::{io,os::{fd::AsRawFd,unix::{ffi::OsStrExt,net::{UnixDatagram,UnixStream}}},
          path::Path,sync::Arc};
fn show(actions:&mut WindowActions,kind:u8)->io::Result<bool> {
    match kind {
        5=>actions.choose_language(1,&["es".into()]),
        8=>actions.choose_document(Panel::Open(&["text/plain".into()])),
        9=>actions.choose_document(Panel::Save("text/plain","demo")),
        11=>actions.ask_permission(Kept::WhileOpen,"demo","read",false),
        12=>actions.open_settings_for("app",None),
        17=>actions.choose_account("demo",&["one".into()]),
        _=>unreachable!()
    }
}
fn received(window:&UnixDatagram,opcode:u8) {
    let mut bytes=[0;256];
    assert!(window.recv(&mut bytes).unwrap()>0);
    assert_eq!(bytes[0],opcode);
}
fn quiet(window:&UnixDatagram) {
    assert_eq!(window.recv(&mut [0;1]).unwrap_err().kind(),io::ErrorKind::WouldBlock);
}
fn main()->io::Result<()> {
    let (mut a,w)=WindowActions::pair()?;
    w.set_nonblocking(true)?;
    assert!(!a.choose_language(1,&[])?);
    assert!(!a.choose_language(2,&["es".into()])?);
    assert!(!a.choose_language(0,&["".into()])?);
    assert!(!a.choose_language(0,&["es\npt".into()])?);
    assert!(!a.choose_account("app",&[])?);
    assert!(!a.choose_account("app",&["a\nb".into()])?);
    assert!(!a.choose_document(Panel::Open(&[]))?);
    assert!(!a.open_settings_for(&"x".repeat(4096),None)?);
    assert!(!a.open_settings_for("a\0b",None)?);
    let (frames,_writer)=UnixStream::pair()?;
    let opened=Arc::new(std::sync::atomic::AtomicBool::new(false));
    a.opens_later(Later{pictures:frames,opened:opened.clone()});
    assert!(!a.open_settings_for("app",None)?);
    assert!(a.pending().is_none());
    quiet(&w);
    opened.store(true,std::sync::atomic::Ordering::SeqCst);
    w.send(&[0])?;
    assert!(!a.open_settings_for("app",Some("reason"))?);
    assert!(a.pending().is_none());
    received(&w,12);
    w.send(&[1])?;
    assert!(a.open_settings_for("app",None)?);
    received(&w,12);
    let invalid=Path::new(std::ffi::OsStr::from_bytes(&[255]));
    assert_eq!(a.view_file(invalid,"demo",false).unwrap_err().kind(),io::ErrorKind::InvalidInput);
    assert!(a.pending().is_some());
    quiet(&w);
    w.send(&[1,1])?;
    assert_eq!(a.close().unwrap_err().kind(),io::ErrorKind::InvalidData);
    received(&w,6);
    assert!(a.pending().is_none() && !a.open_settings_for("app",None)?);
    let (mut b,peer)=WindowActions::pair()?;
    peer.send(&[1,0])?;
    assert_eq!(show(&mut b,17).unwrap_err().kind(),io::ErrorKind::InvalidData);
    assert!(b.pending().is_none() && !b.toast("demo",false)?);
    let kinds=[5,8,9,11,12,17];
    let mut lost=0;
    for first in kinds {
        for second in kinds {
            let (mut a,w)=WindowActions::pair()?;
            w.set_nonblocking(true)?;
            w.send(&[1])?;
            assert!(show(&mut a,first)?);
            received(&w,first);
            let fd=a.pending().unwrap().as_raw_fd();
            assert!(a.selection()?.is_none());
            // If a regression transmits a second request it cannot block us.
            let answer:&[u8]=match first {
                5=>&[0,1],8|9=>b"\x01/tmp/demo",11=>&[1],12=>&[3],17=>&[0,0],
                _=>unreachable!()
            };
            w.send(answer)?;
            assert!(!show(&mut a,second)?);
            quiet(&w);
            if a.pending().is_none() {lost+=1;continue}
            assert_eq!(a.pending().unwrap().as_raw_fd(),fd);
            assert!(!a.open_settings_for("a\0b",None)?);
            assert!(!a.choose_document(Panel::Open(&[]))?);
            assert!(!a.open_settings_for(&"x".repeat(4096),None)?);
            assert!(!a.toast("ignored",false)?);
            assert_eq!(a.pending().unwrap().as_raw_fd(),fd);
            quiet(&w);
            match (first,a.selection()?.unwrap()) {
                (5,Choice::Language(1))|(11,Choice::Permission(Some(true)))|
                (12,Choice::Settings)|(17,Choice::Account(0))=>{},
                (8|9,Choice::Document(Some(path)))=>assert_eq!(path,Path::new("/tmp/demo")),
                _=>panic!("wrong answer for {first} after {second}")
            }
            assert!(a.pending().is_none() && a.selection()?.is_none());
            w.send(&[1])?;
            assert!(a.hide_toast()?);
            received(&w,4);
        }
    }
    assert_eq!(lost,0,"lost sheet owner after rejected request");
    Ok(())
}
""")

    def test_notice_work(self):
        source = actions()
        self.assertEqual(source.count("io::stdout().lock()"), 1)
        pilot(FRESH_COUNTER + source.replace("io::stdout().lock()", "crate::Sink") + r"""
use std::{io,sync::Mutex};
struct Sink;
static WRITTEN:Mutex<Vec<u8>>=Mutex::new(Vec::new());
static FLUSHES:AtomicUsize=AtomicUsize::new(0);
static FAIL:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
impl io::Write for Sink {
    fn write(&mut self,bytes:&[u8])->io::Result<usize> {
        if FAIL.load(Relaxed){return Err(io::ErrorKind::BrokenPipe.into())}
        WRITTEN.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self)->io::Result<()> {
        FLUSHES.fetch_add(1,Relaxed);
        Ok(())
    }
}
fn main()->io::Result<()> {
    let (mut a,_window)=WindowActions::pair()?;
    let title="A\n".to_owned();
    let body=String::new();
    let buttons=["é".to_owned(),"B".to_owned()];
    let mut visits=0;
    let before=FRESH.load(Relaxed);
    let posted=a.notify(7,true,false,[&title,&body],buttons.iter().inspect(|_| visits+=1))?;
    let middle=FRESH.load(Relaxed);
    let removed=a.withdraw(7)?;
    let after=FRESH.load(Relaxed);
    assert!(!posted && !removed);
    assert!(WRITTEN.lock().unwrap().is_empty());
    assert_eq!(FLUSHES.load(Relaxed),0);
    let _launcher=a.launched()?;
    assert!(a.notify(7,true,false,[&title,&body],buttons.iter())?);
    assert!(a.withdraw(7)?);
    assert_eq!(WRITTEN.lock().unwrap().as_slice(),
        b"AETHER_NOTICE 7 1 0 -410a - -c3a9 -42\nAETHER_NOTICE_END 7\n");
    assert_eq!(FLUSHES.load(Relaxed),2);
    FAIL.store(true,Relaxed);
    assert_eq!(a.withdraw(7).unwrap_err().kind(),io::ErrorKind::BrokenPipe);
    assert_eq!(FLUSHES.load(Relaxed),2);
    assert_eq!((middle-before,after-middle,visits),(0,0,0),"work without launcher");
    Ok(())
}
""")
