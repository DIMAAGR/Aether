"""AET-249. Keep each occurrence until the last message is dropped."""
import unittest

from .wire_objects import ROOT, objects


def run(case):
    root = ROOT / "src/subsystems/android/activity"

    def method(path, name):
        source = (root / path).read_text()
        start = source.index("fn " + name)
        return source[start:source.index("\n    }", start) + 6]

    objects(r"""
use std::cell::RefCell;
#[derive(Debug)]
enum Refusal { Exception(i32,String) }
const EX_ILLEGAL_STATE:i32=1;
trait App {
    fn watch(&self,id:u32)->std::io::Result<()>;
    fn forget(&self,id:u32,dead:bool)->std::io::Result<()>;
}
#[derive(Default)]
struct Client { bad:u32, events:RefCell<Vec<i64>> }
impl App for Client {
    fn watch(&self,id:u32)->std::io::Result<()> {
        self.events.borrow_mut().push(id as i64);
        if id==self.bad {Err(std::io::ErrorKind::NotConnected.into())} else {Ok(())}
    }
    fn forget(&self,id:u32,dead:bool)->std::io::Result<()> {
        assert!(!dead);
        self.events.borrow_mut().push(-(id as i64));
        Ok(())
    }
}
struct Local;
impl Local {
    fn owns(&self,node:Option<u64>)->bool {node==Some(11)}
    fn passes(&self,_:u64)->bool {false}
}
#[derive(Default)]
struct Services{held:Vec<(u32,usize)>}
impl Services {
""" + method("authority/services/registry.rs", "hold<") + "\n" + method("authority/services/registry.rs", "release<") + r"""
}
struct Owner<'a> {app:&'a Client, services:Services, released:Released, senders:Local, accounts:Local}
impl<'a> Owner<'a> {
    fn new(app:&'a Client)->Self {
        Self{app,services:Services::default(),released:Released::default(),senders:Local,accounts:Local}
    }
""" + method("authority/handoff/request.rs","keep_bundle(") + "\n" + method("authority/session.rs","let_go(") + r"""
}
fn payload(ids:&[u32])->PrivateExtras {
    let objects=ids.iter().map(|&v|(HANDLE,u64::from(v),0)).collect::<Vec<_>>();
    let offsets=(0..ids.len() as u64).map(|i|16+i*24).collect::<Vec<_>>();
    read(&frame(&objects),&offsets).0
}
""" + case)


class BinderKept(unittest.TestCase):
    # Each measurement excludes fixture construction and pre-existing leases.
    def test_hold(self):
        run(r"""
fn main(){
    let app=Client::default();
    let mut owner=Owner::new(&app);
    owner.services.hold(&app,7).unwrap();
    let mut baseline=payload(&[7;64]);
    let mut data=baseline.clone();
    let (_,budget)=measured(||baseline.keep(Kept::new(baseline.handles(),&owner.released),|_|false));
    let (result,cost)=measured(||owner.keep_bundle(&mut data));
    result.unwrap();
    assert_eq!(owner.services.held,[(7,65)]);
    let copy=data.clone();
    drop(data);
    owner.let_go();
    assert_eq!(owner.services.held,[(7,65)]);
    drop(copy);
    owner.let_go();
    assert_eq!(owner.services.held,[(7,1)]);
    owner.services.release(&app,7);
    assert_eq!(*app.events.borrow(),[7,-7]);
    assert_eq!(cost,budget);
}
""")

    def test_drop(self):
        run(r"""
fn main(){
    let queue=Released::default();
    let first=vec![7,7,3];
    let address=first.as_ptr();
    let kept=Kept::new(first,&queue);
    let second=kept.clone();
    drop(kept);
    assert!(queue.take().is_empty());
    let (_,cost)=measured(||drop(second));
    let handles=queue.take();
    assert_eq!(handles,[7,7,3]);
    assert_eq!(cost,(0,0));
    assert_eq!(address,handles.as_ptr());
    for ids in [vec![4],vec![],vec![9,9,1]] {drop(Kept::new(ids,&queue));}
    assert_eq!(queue.take(),[4,9,9,1]);
    assert!(queue.take().is_empty());
}
""")

    # The failure at the last handle must release the duplicate only once.
    def test_refusal(self):
        run(r"""
fn main(){
    for (bad,events) in [(1,vec![7,1]),(2,vec![7,1,2,-1]),(3,vec![7,1,2,3,-2,-1])] {
        let app=Client{bad,..Default::default()};
        let mut owner=Owner::new(&app);
        owner.services.hold(&app,7).unwrap();
        let mut data=payload(&[1,7,2,1,3]);
        assert!(owner.keep_bundle(&mut data).is_err());
        drop(data);
        assert!(owner.released.take().is_empty());
        assert_eq!(owner.services.held,[(7,1)]);
        assert_eq!(*app.events.borrow(),events);
        owner.services.release(&app,7);
        assert!(owner.services.held.is_empty());
    }
}
""")
