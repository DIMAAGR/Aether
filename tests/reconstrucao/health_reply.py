"""Count service reply buffers and isolate exhaustion of the trace generation."""
import unittest

from . import health_cost
from .allocations import FRESH_COUNTER
from .selecao import pilot


def probe(program):
    pilot(health_cost.instrument(False)
          + health_cost.HARNESS.split("fn exercise(")[0] + program)


class HealthReply(unittest.TestCase):
    def test_reply(self):
        probe(FRESH_COUNTER + r"""
fn replies(service:&mut impl Service) -> Vec<(Vec<u8>,usize)> {
    let mut token=Writer::default();
    token.interface(DESCRIPTOR);
    let mut all=vec![];
    for code in [PING,INTERFACE,INTERFACE_VERSION,INTERFACE_HASH,5,7,9,12,14,15,4,REGISTER_CALLBACK,0] {
        let request=Call { node:1,pid:1,security_context:&[],code,uid:1000,
            parcel:if code==0 { &[] } else { &token.bytes },objects:&[] };
        FRESH.store(0,Relaxed);
        let reply=service.answer(&request);
        let allocations=FRESH.load(Relaxed);
        let words=reply.bytes.chunks_exact(4)
            .map(|w|i32::from_le_bytes(w.try_into().unwrap())).collect::<Vec<_>>();
        assert_eq!(words.len()*4,reply.bytes.len());
        match code {
            PING=>assert!(words.is_empty()),
            INTERFACE=>assert_eq!(Reader::new(&reply.bytes).string().unwrap(),DESCRIPTOR),
            INTERFACE_VERSION=>assert_eq!(words,[0,3]),
            INTERFACE_HASH=>{
                let mut r=Reader::new(&reply.bytes);
                assert_eq!(r.i32().unwrap(),0);
                assert_eq!(r.string().unwrap(),HASH);
            },
            9|14=>assert_eq!(words,[0,1]),
            12=>{
                assert_eq!(words.len(),31);
                assert_eq!(words[..3],[0,1,116]);
                assert_eq!(&words[9..13],&[1,1,0,0]);
            },
            15=>assert_eq!(words,[0,1,36,0,0,0,0,0,0,-1,0]),
            REGISTER_CALLBACK=>assert_eq!(words,[-2,0,0,0]),
            0=>assert_eq!(words,[-1,0,0,0]),
            _=>assert_eq!(words,[-7,0,0,0]),
        }
        all.push((reply.bytes,allocations));
    }
    let work=WORK.with(RefCell::take);
    assert_eq!(work,Work {reads:4,..Default::default()});
    all
}

fn main() {
    let direct=replies(&mut Health::new(&Clients));
    let mut rows=Vec::new();
    let observed=replies(&mut Observed::new(Health::new(&Clients),|row|rows.push(row)));
    assert_eq!(rows,[Observation { generation:0,consumers:0,resources:0 }]);
    assert_eq!(observed,direct);
    let counts=direct.iter().map(|i|i.1).collect::<Vec<_>>();
    eprintln!("fresh={counts:?}");
    for (reply,cost) in direct { assert_eq!(cost,usize::from(!reply.is_empty())); }
}
""")

    def test_exhaustion(self):
        # Only expose the existing counter in this private build.
        source = health_cost.instrument(False).replace("    last: Observation,",
                                                       "    pub(super) last: Observation,")
        pilot(source + health_cost.HARNESS.split("fn exercise(")[0] + r"""
fn main() {
    let mut events=Vec::new();
    let mut service=Observed::new(Health::new(&Clients),|row|events.push(row));
    service.last.generation=u64::MAX-1;
    for id in [1,2] {
        assert_eq!(call(&mut service,REGISTER_CALLBACK,Some(id)),0);
        assert!(!service.health.trim());
        if id==2 {
            assert_eq!(call(&mut service,REGISTER_CALLBACK,Some(3)),0);
            service.died(3);
            assert!(!service.health.trim());
        }
        service.died(id.into());
        assert_eq!(service.health.callbacks.capacity(),0);
        assert!(service.health.changes.is_none()&&service.health.known.is_none());
    }
    assert_eq!(service.snapshot().generation,u64::MAX);
    assert_eq!(events.iter().map(|s|(s.generation,s.consumers,s.resources)).collect::<Vec<_>>(),
               [(0,0,0),(u64::MAX,1,1),(u64::MAX,0,0)]);
    let work=WORK.with(RefCell::take);
    assert_eq!((work.acquired,work.dropped),(2,2));
    assert_eq!(work.released,[(1,true),(3,true),(2,true)]);
}
""")
