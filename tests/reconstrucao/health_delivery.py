"""Count actual HealthInfo encodings per publication, separately from Binder sends."""
import unittest

from .power_source import check
from .selecao import ROOT


class Delivery(unittest.TestCase):
    def test_one_encoding(self):
        service = (ROOT / "src/subsystems/android/health/mod.rs").read_text()
        methods = service[service.index("    fn publish("):service.index("    fn release(")]
        descriptor = next(s for s in service.splitlines() if s.startswith("const CALLBACK_DESCRIPTOR:"))
        check(r"""
    use std::{cell::Cell,io::{self,Write}};
    thread_local! { static ENCODED: Cell<usize> = const { Cell::new(0) }; }
    fn write_info(source:&PowerSource, output:&mut Writer) {
        ENCODED.set(ENCODED.get()+1);
        info::write_info(source, output);
    }
    struct Client(RefCell<Vec<(u32,Vec<u8>)>>);
    impl Client {
        fn changed(&self, handle:u32, bytes:Vec<u8>)->io::Result<()> {
            self.0.borrow_mut().push((handle,bytes));
            if handle==8 { Err(io::ErrorKind::BrokenPipe.into()) } else { Ok(()) }
        }
    }
    struct Health { callbacks: Vec<u32>, known:Option<PowerSource>, peers:Client }
""" + descriptor + "\n    impl Health {\n" + methods + r"""
    }
    let mut service=Health{callbacks:vec![],known:None,peers:Client(RefCell::default())};
    let mut counts=Vec::new();
    for n in [0,1,2,3,32,0] {
        service.callbacks=(7..7+n).collect();
        let source = PowerSource::default();
        let mut expected=Writer::default();
        expected.interface(CALLBACK_DESCRIPTOR);
        info::write_info(&source,&mut expected);
        ENCODED.set(0);
        service.publish(source.clone());
        counts.push(ENCODED.get());
        assert_eq!(service.known,(n>0).then_some(source));
        let received=service.peers.0.take();
        assert_eq!(received.len(),n as usize);
        for ((handle,payload),id) in received.into_iter().zip(7..) {
            assert_eq!(handle,id);
            assert_eq!(payload,expected.bytes);
        }
    }
    assert_eq!(counts,[0,1,1,1,1,0]);
""")
