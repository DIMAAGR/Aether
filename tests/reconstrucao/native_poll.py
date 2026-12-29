"""R251-NATIVE. Compare wait results on live Darwin descriptors in one process."""
import unittest

from .rights_cost import MAC, probe


def wait_probe(body):
    source = (MAC / "fd_events.rs").read_text()
    # The historical route also had exactly one result for a single input.
    single = ("fd_events::poll_one(interest,timeout)"
              if "fn poll_one(" in source else
              "poll(&[interest],timeout).map(|mut events|events.pop().unwrap())")
    probe(r'''
    use std::time::Duration;
    use fd_events::{poll, Interest, Ready};
    fn bits(item:&Ready)->[bool;5] {
        [item.read,item.write,item.hangup,item.error,item.invalid]
    }
    fn single(interest:Interest<'_>,timeout:Option<Duration>)->io::Result<Ready> {
        @ONE@
    }
    let zero=Some(Duration::ZERO);
''' .replace("@ONE@", single) + body)


class NativePoll(unittest.TestCase):
    def test_one(self):
        wait_probe(r'''
    let mut costs=[0;2];
    for i in 0..128 {
        let make=|| Interest{ fd:rx.as_fd(),read:i%2==0,write:i%2!=0 };
        let reference=poll(&[make()],zero)?;
        FRESH.store(0,Relaxed); GROW.store(0,Relaxed);
        let ready=single(make(),zero)?;
        costs[0]+=FRESH.load(Relaxed); costs[1]+=GROW.load(Relaxed);
        assert_eq!(bits(&ready),bits(&reference[0]));
        assert!(!ready.read && ready.write==(i%2!=0));
    }
    let mut tx=tx;
    tx.write_all(b"a")?;
    let input=||Interest{fd:rx.as_fd(),read:true,write:false};
    assert!(single(input(),None)?.read);
    let mut byte=[0];
    (&rx).read_exact(&mut byte)?;
    assert_eq!(byte,[b'a']);
    drop(tx);
    let terminal=single(input(),Some(Duration::from_secs(1)))?;
    assert!(terminal.read || terminal.hangup);
    assert_eq!(bits(&terminal),bits(&poll(&[input()],zero)?[0]));
    let (reader,writer)=std::io::pipe()?;
    drop(writer);
    assert!(single(Interest{fd:reader.as_fd(),read:false,write:false},zero)?.hangup);
    assert_eq!(single(input(),Some(Duration::MAX)).err().unwrap().kind(),
               io::ErrorKind::Unsupported);
    println!("single fresh/growth={costs:?}");
    assert_eq!(costs,[0,0]);
''')

    def test_many(self):
        wait_probe(r'''
    let mut costs=Vec::new();
    let (reader,writer)=std::io::pipe()?;
    drop(writer);
    for count in [0,2,11,16,17,65] {
        let list:Vec<_>=(0..count).map(|i| match i%3 {
            0=>Interest{fd:rx.as_fd(),read:true,write:false},
            1=>Interest{fd:tx.as_fd(),read:false,write:true},
            _=>Interest{fd:reader.as_fd(),read:false,write:false},
        }).collect();
        FRESH.store(0,Relaxed); GROW.store(0,Relaxed);
        let events=poll(&list,zero)?;
        let cost=[FRESH.load(Relaxed),GROW.load(Relaxed)];
        assert_eq!(events.len(),count);
        for (i,r) in events.iter().enumerate() {
            assert_eq!(bits(r),[false,i%3==1,i%3==2,false,false],"count={count}, i={i}");
        }
        FRESH.store(0,Relaxed);
        let error=poll(&list,Some(Duration::MAX)).err().unwrap();
        assert_eq!(error.kind(),io::ErrorKind::Unsupported);
        assert_eq!(FRESH.load(Relaxed),0);
        costs.push(cost);
    }
    println!("dynamic fresh/growth={costs:?}");
    assert_eq!(costs,[[0,0],[1,0],[1,0],[1,0],[2,0],[2,0]]);
''')

    def test_single_consumers(self):
        # Inspect the operation under review, not references in legacy tests.
        clients = {
            "platforms/macos/unix_rights": "marked",
            "platforms/macos/packet_stream": "send_record",
            "platforms/macos/window/packet": "fill",
            "core/app/activity/install_receipt": "expect",
            "core/app/activity/binder_domain/managed": "wait_for_user",
            "subsystems/android/display/input_dispatcher/delivery": "monitor",
            "subsystems/android/web/mod": "receive",
            "subsystems/linux/sockets/mod": "wait",
            "subsystems/linux/sockets/inet/mod": "wait",
            "subsystems/linux/sockets/local": "accept",
        }
        for path, method in clients.items():
            with self.subTest(path=path):
                text = (MAC.parents[1] / (path + ".rs")).read_text()
                section = text.split("fn " + method + "(", 1)[1].split("\n    pub ", 1)[0]
                section = section.split("\n    fn ", 1)[0].split("\n}", 1)[0]
                self.assertEqual(section.count("poll_one("), 1)
                self.assertNotIn("poll(", section)

    def test_aliases(self):
        wait_probe(r"""
    (&tx).write_all(b"pending")?;
    let make=|i:usize| Interest{fd:rx.as_fd(),read:i&1!=0,write:i&2!=0};
    for count in [4,17,1024] {
        let requests:Vec<_>=(0..count).map(make).collect();
        let events=poll(&requests,zero)?;
        assert_eq!(events.len(),count);
        for (i,event) in events.iter().enumerate() {
            assert_eq!(bits(event),[i&1!=0,i&2!=0,false,false,false],"count={count} i={i}");
        }
    }
    let mut data=[0;7];
    (&rx).read_exact(&mut data)?;
    assert_eq!(&data,b"pending");
""")

    def test_distinct(self):
        wait_probe(r"""
    let peers=(0..65).map(|_| UnixStream::pair()).collect::<io::Result<Vec<_>>>()?;
    for (i,(tx,_)) in peers.iter().rev().enumerate() {
        if i%2==0 { (&*tx).write_all(b"x")?; }
    }
    for count in [2,11,16,17,65] {
        let list:Vec<_>=peers.iter().rev().take(count)
            .map(|(_,rx)| Interest{fd:rx.as_fd(),read:true,write:false}).collect();
        FRESH.store(0,Relaxed); GROW.store(0,Relaxed);
        let events=poll(&list,zero)?;
        let cost=(FRESH.load(Relaxed),GROW.load(Relaxed));
        assert_eq!(events.len(),count);
        for (i,r) in events.iter().enumerate() {
            assert_eq!(bits(r),[i%2==0,false,false,false,false]);
        }
        assert_eq!(cost,(if count<=16{1}else{2},0));
    }
""")
