//! Local broker, with no guest, Service Manager or named services.
use super::*;
use crate::android::{
    binder::{
        Domain, STRONG, WEAK,
        host_service::{Call, HostService, Service, push_binder},
        wire::{Reader, Writer},
    },
    visual_fixture::VisualFixture,
};

struct Peer {
    service: HostService,
    remote: u32,
}

impl Peer {
    fn receive(&self, tid: i64, slot: u32) -> io::Result<Option<Delivery>> {
        self.service.domain().receive_parcel(tid, slot, false)
    }

    fn parcel(&self, tid: i64, slot: u32) -> io::Result<ReceivedParcel> {
        let Some(Delivery::Parcel(call)) = self.receive(tid, slot)? else {
            panic!("expected parcel on thread {tid} in slot {slot}");
        };
        Ok(call)
    }

    fn send(&self, tid: i64, reply: bool, code: u32) -> io::Result<()> {
        self.service.domain().submit_parcel(
            tid,
            reply,
            if reply { 0 } else { self.remote },
            code,
            0,
            &Parcel::new(code.to_le_bytes().to_vec(), vec![]),
        )
    }
}

fn connect(owner: &Arc<Endpoint>, other: &Arc<Endpoint>, domain: Domain) -> io::Result<Peer> {
    let host = HostService::connect(domain)?;
    let mut w = Writer::default();
    let mut offsets = vec![];
    // The same local node number in two independent object tables.
    push_binder(&mut w, &mut offsets, 7);
    let mut parcel = Parcel::new(w.bytes, offsets);
    parcel.transfer(other, 1, owner, |_| Ok(true))?;
    let remote = Reader::with_objects(&parcel.bytes, &parcel.offsets).handle()?;
    host.watch(remote, 17)?;
    Ok(Peer {
        service: host,
        remote,
    })
}

fn run_pair(
    directions: &[bool],
    test: impl FnOnce(Peer, Peer) -> io::Result<()>,
) -> io::Result<()> {
    let fixture = VisualFixture::Counter.app();
    let host = Endpoint::new(21, FixturePrincipal::HostedActivity(fixture), None);
    let app = Endpoint::new(22, FixturePrincipal::VisualProbe(fixture), None);
    let (socket, mut policy) = UnixStream::pair()?;
    let authority = Authority::new(socket, None)?;
    // A finite script. Check the exact requests after both channels close.
    policy.write_all(&vec![1; directions.len()])?;
    std::thread::scope(|scope| -> io::Result<()> {
        let open = |endpoint: &Arc<Endpoint>| -> io::Result<Domain> {
            let (mut server, client) = UnixStream::pair()?;
            let domain = Domain::remote(client, endpoint.principal)?;
            let mut pid = [0; 4];
            server.read_exact(&mut pid)?;
            assert_eq!(u32::from_le_bytes(pid), std::process::id());
            let endpoint = endpoint.clone();
            let authority = &authority;
            scope.spawn(move || serve_endpoint(authority, &endpoint, server, None, false).unwrap());
            Ok(domain)
        };
        let left = connect(&host, &app, open(&host)?)?;
        let right = connect(&app, &host, open(&app)?)?;
        for peer in [&left, &right] {
            let domain = peer.service.domain();
            while let Some(Delivery::Node {
                binder,
                cookie,
                acquire,
                ..
            }) = domain.receive_parcel(1, 0, true)?
            {
                for kind in [WEAK, STRONG] {
                    if acquire & kind != 0 {
                        domain.acknowledge(binder, cookie, kind)?;
                    }
                }
            }
        }
        test(left, right)
    })?;
    drop(authority);
    for &from_host in directions {
        let (src, dst) = if from_host {
            (&host, &app)
        } else {
            (&app, &host)
        };
        let expected = format!(
            "{} {} binder call",
            src.principal.context(),
            dst.principal.context()
        );
        // Policy::exchange sends a u16 byte count, independent of Parcel framing.
        let mut size = [0; 2];
        policy.read_exact(&mut size)?;
        assert_eq!(usize::from(u16::from_le_bytes(size)), expected.len());
        let mut query = vec![0; expected.len()];
        policy.read_exact(&mut query)?;
        assert_eq!(query, expected.as_bytes());
    }
    assert_eq!(policy.read(&mut [0])?, 0);
    Ok(())
}

#[test]
fn oneway_to_anonymous_node_waits_for_free_even_with_another_reader() -> io::Result<()> {
    run_pair(&[true, true, true], |host, app| {
        for code in [13, 4, 13] {
            host.service.notify(host.remote, code, vec![code as u8])?;
        }
        for (tid, code) in [(1, 13), (2, 4), (1, 13)] {
            let msg = app.parcel(tid, 0)?;
            assert_eq!(
                (msg.binder, msg.code, msg.pid, msg.flags),
                (7, code, 0, ONE_WAY)
            );
            assert_eq!(msg.parcel.bytes, [code as u8]);
            assert_eq!(
                msg.uid,
                FixturePrincipal::HostedActivity(VisualFixture::Counter.app()).uid()
            );
            assert!(app.receive(3 - tid, 1)?.is_none());
            app.service.domain().free_buffer(0)?;
        }
        assert!(app.receive(1, 0)?.is_none());
        Ok(())
    })
}

#[test]
fn nested_callback_and_both_replies_follow_the_original_threads() -> io::Result<()> {
    run_pair(&[false, true], |host, app| {
        app.send(1, false, 31)?;
        assert_eq!(host.parcel(2, 0)?.code, 31);
        host.send(2, false, 32)?;
        assert!(app.receive(3, 1)?.is_none());
        assert_eq!(app.parcel(1, 1)?.code, 32);
        app.send(1, true, 33)?;
        app.service.domain().free_buffer(1)?;
        assert!(host.receive(3, 1)?.is_none());
        let inner = host.parcel(2, 1)?;
        assert!(inner.reply);
        assert_eq!(inner.parcel.bytes, 33u32.to_le_bytes());
        host.service.domain().free_buffer(1)?;
        host.send(2, true, 34)?;
        host.service.domain().free_buffer(0)?;
        assert!(app.receive(3, 0)?.is_none());
        let outer = app.parcel(1, 0)?;
        assert!(outer.reply);
        assert_eq!(outer.parcel.bytes, 34u32.to_le_bytes());
        app.service.domain().free_buffer(0)
    })
}

#[test]
fn either_peer_can_die_and_the_survivor_clears_one_watch() -> io::Result<()> {
    for host_dies in [false, true] {
        run_pair(&[!host_dies], |host, app| {
            let (lost, survivor) = if host_dies { (host, app) } else { (app, host) };
            survivor.send(1, false, 44)?;
            assert_eq!(lost.parcel(2, 0)?.code, 44);
            // Abrupt EOF while the callee holds an inbound transaction.
            drop(lost);
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            let mut dead_reply = false;
            loop {
                assert!(std::time::Instant::now() < deadline);
                match survivor.receive(1, 0)? {
                    Some(Delivery::DeadReply) if !dead_reply => dead_reply = true,
                    Some(Delivery::Death(17)) if dead_reply => break,
                    Some(Delivery::Node { acquire: 0, .. }) | None => (),
                    _ => panic!("unexpected delivery before death"),
                }
            }
            survivor.service.forget(survivor.remote, 17, true)?;
            assert!(matches!(
                survivor.receive(1, 0)?,
                Some(Delivery::DeathCleared(17))
            ));
            assert!(survivor.receive(1, 0)?.is_none());
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn one_host_runner_dispatches_the_queue_without_workers_or_reply() -> io::Result<()> {
    struct Sink {
        thread: std::thread::ThreadId,
        codes: Vec<u32>,
        deadline: std::time::Instant,
    }
    impl Service for Sink {
        fn active(&self) -> bool {
            self.codes.len() < 3 && std::time::Instant::now() < self.deadline
        }
        fn retry_pending(&self) -> bool {
            true
        }
        fn answer(&mut self, _: &Call<'_>) -> Parcel {
            panic!("unexpected synchronous request")
        }
        fn oneway(&mut self, call: &Call<'_>) {
            assert_eq!(self.thread, std::thread::current().id());
            assert_eq!(call.node, 7);
            assert_eq!(call.pid, 0);
            assert!(FixturePrincipal::matches_visual_context(
                call.security_context
            ));
            self.codes.push(call.code);
        }
    }
    run_pair(&[false; 3], |host, app| {
        for code in [6, 2, 9] {
            app.service.notify(app.remote, code, vec![])?;
        }
        let mut sink = Sink {
            thread: std::thread::current().id(),
            codes: vec![],
            deadline: std::time::Instant::now() + Duration::from_secs(2),
        };
        host.service.run(&mut sink)?;
        assert_eq!(sink.codes, [6, 2, 9]);
        assert!(app.receive(1, 0)?.is_none());
        Ok(())
    })
}

/// An idle pool thread must not hold the process channel while it waits,
/// whatever the process: the thread that owes a reply uses the same channel.
#[test]
fn idle_linux_readers_of_every_process_wait_outside_the_channel() -> io::Result<()> {
    use FixturePrincipal::*;
    for principal in [Artd, ServiceManager, Apexd, Shell, SystemServer] {
        let endpoint = Endpoint::new(23, principal, None);
        let (policy, _script) = UnixStream::pair()?;
        let authority = Authority::new(policy, None)?;
        let (mut server, client) = UnixStream::pair()?;
        let domain = Domain::remote(client, principal)?;
        server.read_exact(&mut [0; 4])?;
        std::thread::scope(|scope| -> io::Result<()> {
            let worker = scope.spawn(|| serve_endpoint(&authority, &endpoint, server, None, false));
            let Some(Delivery::Wait(mut signal)) = domain.receive_or_wait(1, 0)? else {
                panic!("{}: idle reader kept the channel", principal.name());
            };
            // Another thread is served while the first one still waits.
            assert!(domain.receive_parcel(2, 0, true)?.is_none());
            endpoint.post(Message::Death(5))?;
            assert_eq!(signal.read(&mut [0])?, 0);
            assert!(matches!(
                domain.receive_or_wait(1, 0)?,
                Some(Delivery::Death(5))
            ));
            drop(domain);
            worker.join().unwrap()
        })?;
    }
    Ok(())
}
