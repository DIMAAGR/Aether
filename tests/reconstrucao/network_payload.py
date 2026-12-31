"""AET-249. Count field construction and inspect real Binder parcels without sockets."""
import unittest

from .facade_owners import network_source

from .account_choice import counter, part
from .jobs_broadcasts import ANDROID, base
from .constant_modules import pilot


def exercise(body):
    src = network_source()
    code = (part(src, "pub(super) const GET_ACTIVE_NETWORK:", "pub(super) fn known(")
            + part(src, "/// ACCESS_NETWORK_STATE", "fn host_link(")
            + part(src, "#[derive(Clone, Debug, PartialEq, Eq)]\nstruct Current", "fn network_info(")
            + part(src, "impl Networks {", "    fn drop_messenger(") + "}\n"
            + part(src, "/// Per delivery pass", "#[cfg(test)]"))
    for field in ("capabilities", "link_properties"):
        code = counter(code, f"fn {field}(&self) -> Vec<u8> {{", field.upper())
    pilot(base() + FIXTURE + "mod network {use super::*;\n" + code + body + "\n}\nfn main(){network::run()}")


FIXTURE = r"""
use crate::android::binder::refusal::note;
use std::{cell::RefCell, collections::BTreeMap,net::IpAddr,os::fd::{AsFd,BorrowedFd}};
static CAPABILITIES:AtomicUsize=AtomicUsize::new(0);
static LINK_PROPERTIES:AtomicUsize=AtomicUsize::new(0);
#[derive(Clone,Debug,PartialEq,Eq)]
struct LocalAddress{ip:IpAddr,prefix:u8}
type RouteChanges=std::fs::File;
trait Routes:Sized{
    fn watch()->io::Result<Self>;
    fn news(&self)->bool{false}
}
impl Routes for RouteChanges{fn watch()->io::Result<Self>{Self::open("pilot.rs")}}
struct Capabilities;
impl Capabilities{fn satisfied(&self)->bool{true}}
trait App{fn send(&self,h:u32,code:u32,p:Parcel)->io::Result<()>;}
#[derive(Default)]
struct Phone(RefCell<Vec<(u32,Parcel)>>);
impl App for Phone{
    fn send(&self,h:u32,code:u32,p:Parcel)->io::Result<()>{
        assert_eq!(code,1);assert!(p.offsets.is_empty());
        self.0.borrow_mut().push((h,p));Ok(())
    }
}
"""


COMMON = r"""
fn host_link()->Option<Link>{
    Some(Link{addresses:vec![
        LocalAddress{ip:"192.0.2.1".parse().unwrap(),prefix:24},
        LocalAddress{ip:"2001:db8::1".parse().unwrap(),prefix:64},
    ],servers:vec!["192.0.2.53".parse().unwrap()]})
}
"""


class NetworkPayload(unittest.TestCase):
    def test_payload(self):
        exercise(COMMON + r"""
pub fn run(){
    let mut n=Networks::default();
    let p=Phone::default();
    for i in 1..=8i32{
        n.requests.insert(i,Request{messenger:Some(40+i as u32),satisfiable:true,
            parcel:(0x12348000+i).to_le_bytes().to_vec(),told:None});
    }
    let check=|n:&mut Networks,what:i32,id:i32|{
        CAPABILITIES.store(0,Relaxed);LINK_PROPERTIES.store(0,Relaxed);
        n.tell(&p);
        let counts=(CAPABILITIES.load(Relaxed),LINK_PROPERTIES.load(Relaxed));
        let messages=p.0.take();
        assert_eq!(messages.len(),if what==0{0}else{8});
        for (i,(h,parcel)) in (1..=8i32).zip(messages){
            assert_eq!(h,40+i as u32);
            let mut r=Reader::new(&parcel.bytes);
            r.interface("android.os.IMessenger").unwrap();
            assert_eq!((r.i32().unwrap(),r.i32().unwrap()),(1,what));
            assert_eq!(r.take(20).unwrap(),[0;20]);
            let data=bundle::envelope(&mut r).unwrap().unwrap();
            let uid=(0x12348000+i).to_le_bytes();
            let key=id.to_le_bytes();
            use bundle::Reply::Parcelable;
            let mut fields=vec![
                ("NetworkRequest",Parcelable("android.net.NetworkRequest",&uid)),
                ("Network",Parcelable("android.net.Network",&key)),
            ];
            let (caps,link);
            if what==2{
                caps=n.current.as_ref().unwrap().capabilities();
                fields.push(("NetworkCapabilities",Parcelable("android.net.NetworkCapabilities",&caps)));
            }
            if what==2||what==7{
                link=n.current.as_ref().unwrap().link_properties();
                fields.push(("LinkProperties",Parcelable("android.net.LinkProperties",&link)));
            }
            let mut expected=Writer::default();
            bundle::write(&mut expected,fields);
            assert_eq!(data,bundle::envelope(&mut Reader::new(&expected.bytes)).unwrap().unwrap());
            assert!(r.nullable_handle().unwrap().is_none());
            assert_eq!((r.i32().unwrap(),r.i32().unwrap()),(-1,-1));assert!(r.is_empty());
        }
        counts
    };
    let start=check(&mut n,2,100);
    let quiet=check(&mut n,0,100);
    n.current.as_mut().unwrap().link.servers.clear();
    let change=check(&mut n,7,100);
    n.current=None;
    let lost=check(&mut n,4,100);
    n.refresh();
    let back=check(&mut n,2,101);
    println!("{start:?} {quiet:?} {change:?} {lost:?} {back:?}");
    assert_eq!([start,quiet,change,lost,back],[(1,1),(0,0),(0,1),(0,0),(1,1)]);
}
""")

    def test_addresses(self):
        exercise(COMMON + r"""
pub fn run(){
    let mut c=Current{id:1,link:host_link().unwrap()};
    let (bytes,(small,_))=measured(||c.link_properties());
    for ip in [[192,0,2,1],[192,0,2,53]]{assert!(bytes.windows(4).any(|w|w==ip));}
    let ip="2001:db8::1".parse::<std::net::Ipv6Addr>().unwrap().octets();
    assert!(bytes.windows(16).any(|w|w==ip));
    for _ in 0..5{c.link.addresses.extend_from_within(..);}
    let (wide,(large,_))=measured(||c.link_properties());
    println!("{} {} {small} {large}",bytes.len(),wide.len());
    assert!(wide.len()>bytes.len());
    assert_eq!(small,large);
}
""")
