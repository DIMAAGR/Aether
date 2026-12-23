//! Two brokers, no guest. Each has one app and the participant of the other.
use super::*;
use crate::android::{
    binder::{
        FixturePrincipal,
        context_transport::testing::{Session, eventually_ok},
        host_service::{Call, HostService, Service, push_binder},
        policy::PeerIdentity,
        wire::{Reader, Writer},
    },
    visual_fixture::VisualFixture,
};

const SERVICE: u64 = 7;
const CHILD: u64 = 8;
const CALLBACK: u64 = 9;

fn app() -> FixturePrincipal {
    FixturePrincipal::VisualProbe(VisualFixture::Counter.app())
}

/// The called app: 1 calls back before it answers with a child, 2 receives a
/// binder that has to be its own child, 3 records and 4 fails.
struct Provider<'a> {
    host: &'a HostService,
    seen: Vec<i32>,
    uids: Vec<u32>,
    home: bool,
}

impl Service for Provider<'_> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        self.uids.push(call.uid);
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let (mut reply, mut offsets) = (Writer::default(), Vec::new());
        match (call.node, call.code) {
            (SERVICE, 1) => {
                let callback = request.handle().unwrap();
                self.host.watch(callback, 1).unwrap();
                let question = Parcel::new(21i32.to_le_bytes().to_vec(), Vec::new());
                let answer = (self.host).ask(callback, 5, &question, &mut |_| None);
                reply.i32(Reader::new(&answer.unwrap().bytes).i32().unwrap());
                self.host.forget(callback, 1, false).unwrap();
                push_binder(&mut reply, &mut offsets, CHILD);
            }
            (SERVICE, 2) => {
                self.home = request.nullable_local_binder().unwrap() == Some(CHILD);
                reply.i32(1);
            }
            (CHILD, 3) => self.seen.push(request.i32().unwrap()),
            (CHILD, 4) => {
                reply.i32(self.seen.len() as i32);
            }
            other => panic!("unexpected call {other:?}"),
        }
        Parcel::new(reply.bytes, offsets)
    }
}

fn call(
    domain: &Domain,
    handle: u32,
    code: u32,
    parcel: Parcel,
    nested: &mut dyn FnMut(&ReceivedParcel) -> i32,
) -> io::Result<Parcel> {
    domain.submit_parcel(1, false, handle, code, ACCEPT_FDS, &parcel)?;
    loop {
        match domain.receive_native(1, 0, None)?.unwrap() {
            Delivery::Parcel(reply) if reply.reply => {
                if reply.flags & STATUS_CODE != 0 {
                    domain.free_buffer(0)?;
                    let status = i32::from_le_bytes(reply.parcel.bytes[..4].try_into().unwrap());
                    return Err(io::Error::from_raw_os_error(-status));
                }
                return Ok(reply.parcel);
            }
            Delivery::Parcel(question) => {
                let answer = nested(&question);
                drop(question);
                domain.free_buffer(0)?;
                let answer = Parcel::new(answer.to_le_bytes().to_vec(), Vec::new());
                domain.submit_parcel(1, true, 0, 0, 0, &answer)?;
            }
            Delivery::Node {
                binder,
                cookie,
                acquire,
                ..
            } => {
                for kind in [WEAK, STRONG] {
                    if acquire & kind != 0 {
                        domain.acknowledge(binder, cookie, kind)?;
                    }
                }
            }
            Delivery::DeadReply => return Err(ErrorKind::NotConnected.into()),
            _ => {}
        }
    }
}

fn number(value: i32) -> Parcel {
    Parcel::new(value.to_le_bytes().to_vec(), Vec::new())
}

fn streams() -> (Vec<UnixStream>, Vec<UnixStream>) {
    (0..STREAMS).map(|_| UnixStream::pair().unwrap()).unzip()
}

#[test]
fn an_app_calls_another_and_is_called_back() -> io::Result<()> {
    let consumer = PeerIdentity::new("org.example.consumer", 10_100)?;
    let provider = PeerIdentity::new("org.example.provider", 10_101)?;
    let (here, there) = (Session::new()?, Session::new()?);
    let (near, far) = streams();
    std::thread::scope(|scope| -> io::Result<()> {
        let _ends = (here.guard(), there.guard());
        let client = here.open(scope, app(), 31)?;
        let stands = here.open(scope, FixturePrincipal::OtherApp(provider), 32)?;
        let root = here.give(32, ROOT_NODE, 31)?;
        let service = there.open(scope, app(), 41)?;
        let visitor = there.open(scope, FixturePrincipal::OtherApp(consumer), 42)?;
        let target = there.give(41, SERVICE, 42)?;

        let near = Arc::new(Bridge::new(stands, None, near, true)?);
        let far = Arc::new(Bridge::new(visitor, Some(target), far, false)?);
        for bridge in [&near, &far] {
            let bridge = bridge.clone();
            scope.spawn(move || bridge.run());
        }
        let served = scope.spawn(move || {
            let host = HostService::connect(service).unwrap();
            let mut provider = Provider {
                host: &host,
                seen: Vec::new(),
                uids: Vec::new(),
                home: false,
            };
            host.run(&mut provider).unwrap();
            (provider.seen, provider.uids, provider.home)
        });

        // The callback runs on the thread that waits, and sees who calls.
        let (mut request, mut offsets) = (Writer::default(), Vec::new());
        push_binder(&mut request, &mut offsets, CALLBACK);
        let mut asked = Vec::new();
        let reply = call(
            &client,
            root,
            1,
            Parcel::new(request.bytes, offsets),
            &mut |question| {
                asked.push((question.binder, question.code, question.uid));
                2 * Reader::new(&question.parcel.bytes).i32().unwrap()
            },
        )?;
        assert_eq!(asked, [(CALLBACK, 5, 10_101)]);
        let mut reader = Reader::with_objects(&reply.bytes, &reply.offsets);
        assert_eq!(reader.i32()?, 42);
        let child = reader.handle()?;
        client.change_reference(child, RETAIN)?;
        client.free_buffer(0)?;

        // Its own object returns home as itself.
        let (mut request, mut offsets) = (Writer::default(), Vec::new());
        request.handle(&mut offsets, child);
        call(
            &client,
            root,
            2,
            Parcel::new(request.bytes, offsets),
            &mut |_| 0,
        )?;
        client.free_buffer(0)?;

        // One-way calls keep their order over several threads.
        for value in 0..200 {
            while let Err(error) = client.submit_parcel(1, false, child, 3, ONE_WAY, &number(value))
            {
                assert_eq!(error.kind(), ErrorKind::WouldBlock);
                std::thread::yield_now();
            }
        }
        let count = call(&client, child, 4, number(0), &mut |_| 0)?;
        client.free_buffer(0)?;
        // A two-way call does not wait for the queue of one-way calls.
        assert!(Reader::new(&count.bytes).i32()? <= 200);

        // Both sides forget the callback and then the child.
        eventually_ok(|| near.table().pinned.is_empty() && far.table().arrived.is_empty());
        client.change_reference(child, RELEASE)?;
        eventually_ok(|| near.table().arrived.is_empty() && far.table().pinned.is_empty());

        // The last reference to the other app ends the bridge on both sides.
        client.change_reference(root, RELEASE)?;
        eventually_ok(|| near.ended.load(Ordering::Acquire) && far.ended.load(Ordering::Acquire));
        there.close(41);
        let (seen, uids, home) = served.join().unwrap();
        assert_eq!(seen, (0..200).collect::<Vec<_>>());
        assert!(home && uids.iter().all(|uid| *uid == 10_100));
        here.close(31);
        Ok(())
    })
}

#[test]
fn a_dead_side_and_a_forged_reference_give_nothing() -> io::Result<()> {
    let provider = PeerIdentity::new("org.example.provider", 10_101)?;
    let here = Session::new()?;
    let (near, far) = streams();
    std::thread::scope(|scope| -> io::Result<()> {
        let _ends = here.guard();
        let client = here.open(scope, app(), 31)?;
        let stands = here.open(scope, FixturePrincipal::OtherApp(provider), 32)?;
        let root = here.give(32, ROOT_NODE, 31)?;
        client.death_notification(true, Some(root), 3)?;
        let near = Arc::new(Bridge::new(stands, None, near, true)?);
        let bridge = near.clone();
        scope.spawn(move || bridge.run());

        // Neither the root of a side without one nor a guessed reference.
        for target in [ROOT, 1, 2, 900] {
            Frame::plain(CALL, target, 1).write(&far[PAIRS])?;
            let answer = Frame::read(&far[PAIRS])?;
            assert_eq!((answer.kind, answer.flags), (REPLY, STATUS_CODE));
            let status = i32::from_le_bytes(answer.bytes[..].try_into().unwrap());
            assert!(matches!(status, DEAD_OBJECT | FAILED_TRANSACTION));
        }
        // A reply that names one is an error for the caller.
        let far = Arc::new(far);
        for index in 0..PAIRS {
            let far = far.clone();
            scope.spawn(move || {
                let stream = &far[index];
                if Frame::read(stream).is_err() {
                    return;
                }
                let (mut reply, mut offsets) = (Writer::default(), Vec::new());
                reply.handle(&mut offsets, 77);
                let mut frame = Frame::plain(REPLY, 0, 0);
                (frame.bytes, frame.offsets) = (reply.bytes, offsets);
                frame.write(stream).unwrap();
                assert_eq!(Frame::read(stream).unwrap().kind, TAKEN);
                // Then the other session ends.
                for stream in far.iter() {
                    let _ = stream.shutdown(Shutdown::Both);
                }
            });
        }
        let error = call(&client, root, 1, number(0), &mut |_| 0).err().unwrap();
        assert_eq!(error.raw_os_error(), Some(-FAILED_TRANSACTION));
        // Whoever held the other app learns of its death.
        eventually_ok(|| near.ended.load(Ordering::Acquire));
        loop {
            match client.receive_native(1, 0, None)? {
                Some(Delivery::Death(3)) => break,
                Some(Delivery::Death(_)) | None => panic!("another death"),
                _ => {}
            }
        }
        assert!(call(&client, root, 1, number(0), &mut |_| 0).is_err());
        here.close(31);
        Ok(())
    })
}

#[test]
fn a_guest_never_retires_a_node() -> io::Result<()> {
    let here = Session::new()?;
    std::thread::scope(|scope| {
        let client = here.open(scope, app(), 31)?;
        let error = client.retire(ROOT_NODE, true).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PermissionDenied);
        here.close(31);
        Ok(())
    })
}

#[test]
fn a_peer_identity_is_stable_and_never_the_app_of_the_session() -> io::Result<()> {
    let peer = PeerIdentity::new("org.example.other", 10_300)?;
    assert!(std::ptr::eq(
        peer,
        PeerIdentity::new("org.example.other", 10_300)?
    ));
    let role = FixturePrincipal::OtherApp(peer);
    assert_eq!(role.uid(), 10_300);
    assert_eq!(role.context(), "u:r:untrusted_app:s0:c44,c257,c512,c768");
    for uid in [0, 1000, 10_009, 10_010, 20_000] {
        assert!(PeerIdentity::new("org.example.other", uid).is_err());
    }
    Ok(())
}

#[test]
fn a_provider_hears_who_calls_it_as_its_own_session_names_it() {
    let call = |interface: &str, first: i32| {
        let mut w = Writer::default();
        w.interface(interface);
        let at = w.bytes.len();
        w.i32(first).i32(321).i32(10_009).string("rest");
        (w.bytes, at)
    };
    let words = |bytes: &[u8], at: usize| {
        [0, 4, 8].map(|n| i32::from_le_bytes(bytes[at + n..at + n + 4].try_into().unwrap()))
    };
    let (mut bytes, at) = call(PROVIDER, 40);
    present(&mut bytes, 10_100);
    assert_eq!(words(&bytes, at), [40, -1, 10_100]);
    // A `Uri` first, another interface and a call cut short.
    for (interface, first) in [(PROVIDER, 3), ("dev.app.IOther", 40)] {
        let (mut bytes, at) = call(interface, first);
        present(&mut bytes, 10_100);
        assert_eq!(words(&bytes, at), [first, 321, 10_009]);
    }
    let (bytes, at) = call(PROVIDER, 40);
    for end in 0..at + 12 {
        present(&mut bytes[..end].to_vec(), 10_100);
    }
}
