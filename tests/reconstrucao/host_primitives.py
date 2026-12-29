"""AET-252. Repeated work and repeated calls in the Darwin adapters. No guest."""
import json
import re
import unittest

from .rights_cost import MAC, probe
from .selecao import ROOT, function, pilot
from .zip_reader import pilot as zip_pilot, sample


def path(name):
    return json.dumps(str(MAC / name), ensure_ascii=False)


def production(name):
    return re.split(r"^#\[(?:cfg\(test\)|test)\]", (MAC / name).read_text(), flags=re.M)[0]


class HostPrimitives(unittest.TestCase):
    def test_receive_buffer(self):
        probe("#[path=" + path("packet_stream.rs") + r"""] mod packet_stream;
    use packet_stream::{Packet, PacketStream, MAX_PACKET};
    let [a, b] = PacketStream::pair()?;
    let mut out = [0x55u8; 64];
    let count = |work: &mut dyn FnMut()| { FRESH.store(0, Relaxed); work(); FRESH.load(Relaxed) };
    let kind = |r: io::Result<Option<Packet>>| r.unwrap_err().kind();
    let first = count(&mut || assert_eq!(kind(b.receive(&mut [0; 8], false)), io::ErrorKind::WouldBlock));
    let empty = count(&mut || for _ in 0..8 {
        assert_eq!(kind(b.receive(&mut [0; 8], false)), io::ErrorKind::WouldBlock);
    });
    // A long packet must not leak into the short one that follows it.
    a.send(&[0xaa; 40])?;
    a.send(b"abc")?;
    let filled = count(&mut || {
        let mut long = [0; 8];
        assert_eq!(b.receive(&mut long, true).unwrap(), Some(Packet { count: 8, size: 40 }));
        assert_eq!(b.receive(&mut long, false).unwrap(), Some(Packet { count: 8, size: 40 }));
        assert_eq!(long, [0xaa; 8]);
        assert_eq!(b.receive(&mut out, true).unwrap(), Some(Packet { count: 3, size: 3 }));
        assert_eq!(b.receive(&mut out, false).unwrap(), Some(Packet { count: 3, size: 3 }));
    });
    assert_eq!(&out[..3], b"abc");
    assert!(out[3..].iter().all(|&byte| byte == 0x55));
    let data: Vec<u8> = (0..MAX_PACKET).map(|i| i as u8).collect();
    let mut whole = vec![0; MAX_PACKET];
    a.send(&data)?;
    assert_eq!(b.receive(&mut whole, false)?, Some(Packet { count: MAX_PACKET, size: MAX_PACKET }));
    assert_eq!(whole, data);
    drop(a);
    assert_eq!(b.receive(&mut out, false)?, None);
    eprintln!("fresh first={first} empty={empty} filled={filled}");
    // The first turn also makes the lazy mutex of std and the buffer.
    assert_eq!((first, empty, filled), (2, 0, 0));
""")

    def test_interface_list(self):
        source = (MAC / "inet.rs").read_text()
        own = source[source.index("/// The addresses of this Mac at one moment"):source.index("pub(crate) struct Query")]
        out = source[source.index("/// An address of this Mac on its way out"):source.index("/// Tells that the routes")]
        pilot(INTERFACES + own + out + r"""
fn main() {
    let v4: IpAddr = "192.0.2.7".parse().unwrap();
    let v6: IpAddr = "2001:db8::7".parse().unwrap();
    let mut ten = [0; 16];
    ten[..8].fill(0xff);
    let masks = (libc::sockaddr_in { sin_addr: libc::in_addr { s_addr: u32::MAX << 8 } },
                 libc::sockaddr_in6 { sin6_addr: libc::in6_addr { s6_addr: ten } });
    let (a, b) = (Some(SocketAddr::new(v4, 0)), Some(SocketAddr::new(v6, 0)));
    let none = std::ptr::null();
    // The first entry of an address may carry no mask.
    let mut nodes = [
        libc::ifaddrs { ifa_addr: &a, ifa_netmask: none, ifa_next: std::ptr::null_mut() },
        libc::ifaddrs { ifa_addr: &b, ifa_netmask: (&raw const masks.1).cast(), ifa_next: std::ptr::null_mut() },
        libc::ifaddrs { ifa_addr: &a, ifa_netmask: (&raw const masks.0).cast(), ifa_next: std::ptr::null_mut() },
    ];
    let mut head = std::ptr::null_mut();
    for node in nodes.iter_mut().rev() { node.ifa_next = head; head = std::ptr::from_mut(node); }
    HEAD.store(head, SeqCst);
    let run = |names: [Option<&str>; 2], fail: bool| {
        NAMES.set(names.map(|ip| ip.map(|ip| ip.parse().unwrap())));
        FAIL.store(fail, SeqCst);
        let answer: Vec<_> = outgoing().into_iter().map(|own| (own.ip, own.prefix)).collect();
        let lists = TAKEN.swap(0, SeqCst);
        assert_eq!(FREED.swap(0, SeqCst), if fail { 0 } else { lists });
        (answer, lists)
    };
    let (seven, eight) = (Some("192.0.2.7"), Some("2001:db8::7"));
    let costs = [
        run([seven, eight], false), run([seven, None], false), run([None, eight], false),
        run([None, None], false), run([Some("0.0.0.0"), Some("::1")], false),
        run([Some("192.0.2.9"), eight], false), run([seven, eight], true),
    ];
    let other: IpAddr = "192.0.2.9".parse().unwrap();
    assert_eq!(costs.each_ref().map(|cost| cost.0.clone()), [
        vec![(v4, 24), (v6, 64)], vec![(v4, 24)], vec![(v6, 64)], vec![], vec![],
        vec![(other, 32), (v6, 64)], vec![(v4, 32), (v6, 128)],
    ]);
    FAIL.store(false, SeqCst);
    assert!(is_own(v6).unwrap() && !is_own(other).unwrap());
    assert_eq!((TAKEN.swap(0, SeqCst), FREED.swap(0, SeqCst)), (2, 2));
    eprintln!("lists {:?}", costs.each_ref().map(|cost| cost.1));
    assert_eq!(costs.each_ref().map(|cost| cost.1), [1, 1, 1, 0, 0, 1, 1]);
}
""")

    def test_registrations(self):
        probe(r"""
    use directory_changes::DirectoryChanges;
    use std::{fs, os::fd::FromRawFd, time::Duration};
    let folder = std::env::temp_dir().join(format!("aether-registration-{}", std::process::id()));
    fs::create_dir(&folder)?;
    let directory = File::open(&folder)?;
    let changes = DirectoryChanges::new()?;
    changes.follow(&directory)?;
    assert_eq!(changes.next(), None);
    fs::write(folder.join("name"), b"")?;
    assert_eq!(changes.next(), Some(directory.as_raw_fd()));
    fs::remove_dir_all(&folder)?;
    // What the kernel refuses keeps its errno, and an absent timer is no error.
    let queue = fd_events::ReadQueue::new()?;
    queue.arm_timer(0, false, false)?;
    queue.arm_timer(1, false, false)?;
    assert_eq!(queue.wait(1, Some(Duration::from_secs(5)))?.len(), 1);
    assert_eq!(queue.change(rx.as_fd(), None).unwrap_err().raw_os_error(), Some(libc::ENOENT));
    queue.change(rx.as_fd(), Some(7))?;
    (&tx).write_all(b"x")?;
    let ready = queue.wait(2, Some(Duration::from_secs(5)))?;
    assert_eq!(ready.iter().map(|event| event.token).collect::<Vec<_>>(), [7]);
""")
        # A change with no room for events has one owner. The others only wait.
        silent = re.compile(r"libc::kevent\([^;{}]*?null_mut\(\),\s*0,", re.S)
        files = ["fd_events.rs", "session_control.rs", "directory_changes.rs", "process/watch.rs"]
        sites = {name: len(silent.findall(production(name))) for name in files}
        self.assertEqual(sites, {name: int(name == "fd_events.rs") for name in files})

    def test_socket_options(self):
        probe(r"""
    fn read(fd: std::os::fd::BorrowedFd<'_>, option: i32) -> i32 {
        let (mut value, mut size) = (0i32, 4);
        // SAFETY: a live socket and two outputs of the sizes that are told.
        let status = unsafe { libc::getsockopt(fd.as_raw_fd(), libc::SOL_SOCKET, option,
            (&raw mut value).cast(), &mut size) };
        assert_eq!((status, size), (0, 4));
        value
    }
    assert_eq!(read(tx.as_fd(), libc::SO_NOSIGPIPE), 0);
    send_marked_file(tx.as_fd(), &file)?;
    assert_ne!(read(tx.as_fd(), libc::SO_NOSIGPIPE), 0);
    let connected = unix_stream::Connected::new(rx)?;
    assert_ne!(read(connected.as_fd(), libc::SO_NOSIGPIPE), 0);
    connected.set_buffer(true, 12_000)?;
    connected.set_buffer(false, 16_000)?;
    connected.set_send_low_water(4100)?;
    assert_eq!([libc::SO_SNDBUF, libc::SO_RCVBUF, libc::SO_SNDLOWAT].map(|o| read(connected.as_fd(), o)),
               [12_000, 16_000, 4100]);
    // Darwin refuses options once the other end is gone, so both stay.
    let ends = inet::pair()?;
    for end in &ends {
        assert_ne!(read(end.as_fd(), libc::SO_NOSIGPIPE), 0);
        inet::set_option(end.as_fd(), inet::Setting::ReceiveBuffer, 9_000)?;
        assert_eq!(read(end.as_fd(), libc::SO_RCVBUF), 9_000);
        assert!(inet::take_error(end.as_fd())?.is_none());
    }
    // The errno of the kernel is the one that the caller gets.
    let refused = inet::set_option(file.as_fd(), inet::Setting::NoSignal, 1).unwrap_err();
    assert_eq!(refused.raw_os_error(), Some(libc::ENOTSOCK));
    assert_eq!(send_marked_file(file.as_fd(), &file).unwrap_err().raw_os_error(), Some(libc::ENOTSOCK));
""")
        files = ["fd_events.rs", "unix_stream.rs", "unix_rights.rs", "inet.rs"]
        sites = {name: production(name).count("libc::setsockopt(") for name in files}
        self.assertEqual(sites, {name: int(name == "fd_events.rs") for name in files})

    def test_meeting_turn(self):
        probe(r"""
    use std::{fs, time::Duration};
    mod host {
        pub static HOME: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        pub static QUEUES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        // Count the queue at the call boundary, and keep every real operation.
        pub mod fd_events {
            pub(crate) use crate::fd_events::{Interest, QueueEvent, Ready, poll, poll_one};
            pub struct ReadQueue(crate::fd_events::ReadQueue);
            impl ReadQueue {
                pub(crate) fn new() -> std::io::Result<Self> {
                    super::QUEUES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    crate::fd_events::ReadQueue::new().map(Self)
                }
                pub(crate) fn change(&self, fd: std::os::fd::BorrowedFd<'_>, token: Option<usize>)
                    -> std::io::Result<()> { self.0.change(fd, token) }
                pub(crate) fn wait(&self, n: usize, t: Option<std::time::Duration>)
                    -> std::io::Result<Vec<QueueEvent>> { self.0.wait(n, t) }
            }
        }
        pub mod memory { pub mod file {
            pub fn temporary_directory() -> std::io::Result<&'static std::path::Path> {
                Ok(super::super::HOME.get().unwrap())
            }
        } }
        #[path=""" + path("session_meeting.rs") + r"""] pub mod session_meeting;
    }
    use host::{HOME, QUEUES, session_meeting::{Meeting, connect}};
""" + MEETING)

    def test_single_readers(self):
        # The access mode and the random bytes already have an owner.
        self.assertNotIn("F_GETFL", production("unix_rights.rs"))
        self.assertNotIn("F_GETFL", production("memory/file.rs"))
        for name in ["memory/file.rs", "iosurface_hub/publication.rs"]:
            with self.subTest(name=name):
                self.assertNotIn("libc::getentropy", production(name))
        probe(r"""
    let folder = std::env::temp_dir().join(format!("aether-access-{}", std::process::id()));
    let both = File::options().read(true).write(true).create_new(true).open(&folder)?;
    let read = File::open(&folder)?;
    let write = File::options().write(true).open(&folder)?;
    std::fs::remove_file(&folder)?;
    let answers = [&read, &write, &both, &File::open("/")?, &file].map(|f| read_only_regular(f).unwrap());
    assert_eq!(answers, [true, false, false, false, false]);
    mod shm {
        use std::{fs::File, io, os::fd::{AsFd, AsRawFd}};
        use crate::fd_events;
        """ + "\n".join(function(production("memory/file.rs"), name).replace("crate::platforms::", "crate::")
                       for name in ("readonly_shm", "writable_shm", "check_shm")) + r"""
    }
    // An unnamed shared memory object of this process alone.
    use std::os::fd::FromRawFd;
    let name = std::ffi::CString::new(format!("/ae{}", std::process::id())).unwrap();
    // SAFETY: live names, and each new descriptor gets a single owner.
    let [write, read] = unsafe {
        let write = libc::shm_open(name.as_ptr(), libc::O_RDWR | libc::O_CREAT | libc::O_EXCL, 0o600);
        let read = libc::shm_open(name.as_ptr(), libc::O_RDONLY);
        libc::shm_unlink(name.as_ptr());
        assert!(write >= 0 && read >= 0);
        [write, read].map(|fd| File::from_raw_fd(fd))
    };
    write.set_len(16384)?;
    assert!(shm::readonly_shm(&read, 16384)? && shm::writable_shm(&write, 16384)?);
    assert!(!shm::readonly_shm(&write, 16384)? && !shm::writable_shm(&read, 16384)?);
    assert!(!shm::readonly_shm(&read, 1)? && !shm::readonly_shm(&file, 0)?);
""")

    def test_zip_refusals(self):
        # Both readers of an archive in memory refuse with the same words, and a
        # stream gives nothing of a stored entry whose size does not match.
        zip_pilot(r"""
let bytes=fs::read("both").unwrap();
let archive=ZipArchive::parse(&bytes).unwrap();
let mut seen=Vec::new();
for name in ["s","d"] {
    let good=archive.find(name).unwrap().clone();
    let deflated=name=="d";
    let long=zip::Entry{size:good.size+1,..good.clone()};
    let short=zip::Entry{size:good.size-1,..good.clone()};
    let sum=zip::Entry{crc32:good.crc32^1,..good.clone()};
    let cut=zip::Entry{compressed_size:good.compressed_size-1,..good.clone()};
    for (entry,limit) in [(&good,70000),(&good,69999),(&long,80000),(&short,80000),(&sum,80000),(&cut,80000)] {
        let mut out=Vec::new();
        let stream=archive.read_stream(entry,limit,|part|out.extend_from_slice(part));
        let whole=archive.read(entry,limit).map(|data|assert_eq!(data.len(),70000));
        if stream.is_ok() {assert_eq!(out,vec![b'a';70000]);}
        if !deflated && entry.size!=entry.compressed_size {assert!(out.is_empty());}
        assert_eq!(stream,whole,"{name}");
        seen.push(stream.map_err(|error|(error.kind,error.message)));
    }
}
use ZipErrorKind::{Limit,Checksum};
let no=|kind,text:&str|Err((kind,text.to_owned()));
let sum=format!("CRC-32 {:#010x}, declarado {:#010x}",archive.entries()[0].crc32,archive.entries()[0].crc32^1);
assert_eq!(seen,[
    Ok(()),no(Limit,"`s` declara 70000 bytes; limite de extração 69999"),
    no(Checksum,"`s`: 70000 bytes extraídos, 70001 declarados"),
    no(Checksum,"`s`: 70000 bytes extraídos, 69999 declarados"),
    no(Checksum,&format!("`s`: {sum}")),
    no(Checksum,"`s`: 69999 bytes extraídos, 70000 declarados"),
    Ok(()),no(Limit,"`d` declara 70000 bytes; limite de extração 69999"),
    no(Checksum,"`d`: 70000 bytes extraídos, 70001 declarados"),
    no(Checksum,"`d`: deflate maior que o declarado"),
    no(Checksum,&format!("`d`: {sum}")),
    no(Checksum,"`d`: deflate inválido (Err(Buf))"),
]);
""", dict(both=sample([("s", b"a" * 70000, 0), ("d", b"a" * 70000, 8)])))
        source = (ROOT / "src/shared/codecs/zip/extraction.rs").read_text()
        words = ["limite de extração", "bytes extraídos", "deflate maior", "sem progresso",
                 "deflate inválido", "CRC-32 {actual"]
        self.assertEqual({word: source.count(word) for word in words}, dict.fromkeys(words, 1))

    def test_window_records(self):
        source = production("window/packet.rs").replace("pub(super) ", "pub(crate) ")
        outside = "use crate::platforms::macos::{fd_events, memory::file::readonly_shm, unix_rights};"
        self.assertEqual(source.count(outside), 1)
        source = re.sub(r"^//!.*\n", "", source, flags=re.M).replace(outside, """use super::fd_events;
use crate::unix_rights;
fn readonly_shm(file: &File, size: u64) -> io::Result<bool> { Ok(file.metadata()?.len() == size) }""")
        probe(r"""
    mod win {
        pub static POLLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        pub mod fd_events {
            pub(crate) use crate::fd_events::{Interest, Ready};
            pub(crate) fn poll_one(i: Interest<'_>, d: Option<std::time::Duration>) -> std::io::Result<Ready> {
                super::POLLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                crate::fd_events::poll_one(i, d)
            }
        }
        pub mod packet {
""" + source + "\n}\n}\n" + RECORDS)

    def test_launcher_text(self):
        source = production("app_launcher.rs")
        helper = function(source, "escaped") if "fn escaped(" in source else ""
        pilot("use std::{io::{self, ErrorKind}, path::Path};\n" + helper + function(source, "info") + r"""
fn main() {
    let plist = info("org.a", "A & <b> &amp;", Path::new("/x/<&>/aether"), "id.a").unwrap();
    assert_eq!(plist.matches("<string>A &amp; &lt;b&gt; &amp;amp;</string>").count(), 2);
    assert_eq!(plist.matches("<key>AetherCLI</key><string>/x/&lt;&amp;&gt;/aether</string>").count(), 1);
    assert_eq!(plist.matches("<string>org.a</string>").count(), 1);
    assert_eq!(info("p", "l", Path::new("/a\nb"), "i").unwrap_err().kind(), ErrorKind::InvalidInput);
}
""")
        self.assertEqual(source.count('.replace(\'&\', "&amp;")'), 1)


MEETING = r"""
    let home = std::env::temp_dir().canonicalize()?.join(format!("ae-meet-{}", std::process::id()));
    fs::create_dir(&home)?;
    HOME.set(home.clone()).unwrap();
    let directory = File::open(&home)?;
    assert!(connect(&directory)?.is_none());
    let meeting = Meeting::open(&directory)?;
    let (stop, stopped) = UnixStream::pair()?;
    let mut mine = Vec::new();
    for turn in 0u8..3 {
        let mut client = connect(&directory)?.unwrap();
        let mut session = meeting.next(&stopped)?.unwrap();
        assert!(session.read_timeout()?.is_some() && session.write_timeout()?.is_some());
        client.write_all(&[turn])?;
        let mut byte = [9];
        session.read_exact(&mut byte)?;
        assert_eq!(byte, [turn]);
        mine.push((client, session));
    }
    let turns = QUEUES.swap(0, Relaxed);
    // One session comes while it waits, and then the end does.
    std::thread::scope(|scope| -> io::Result<()> {
        let waiting = scope.spawn(|| (meeting.next(&stopped), meeting.next(&stopped)));
        std::thread::sleep(Duration::from_millis(50));
        let late = connect(&directory)?.unwrap();
        std::thread::sleep(Duration::from_millis(50));
        drop(stop);
        let (first, last) = waiting.join().unwrap();
        assert!(first?.is_some() && last?.is_none());
        drop(late);
        Ok(())
    })?;
    // The end prevails over a session that is already there.
    let _pending = connect(&directory)?.unwrap();
    assert!(meeting.next(&stopped)?.is_none());
    drop(meeting);
    assert!(connect(&directory)?.is_none());
    fs::remove_dir(&home)?;
    assert_eq!(turns, 0, "a queue for every session");
"""


INTERFACES = r"""
use std::{cell::Cell, io, net::{IpAddr, SocketAddr}, os::fd::{AsFd, BorrowedFd, OwnedFd},
          sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering::SeqCst}};
static HEAD: AtomicPtr<libc::ifaddrs> = AtomicPtr::new(std::ptr::null_mut());
static TAKEN: AtomicUsize = AtomicUsize::new(0);
static FREED: AtomicUsize = AtomicUsize::new(0);
static FAIL: AtomicBool = AtomicBool::new(false);
thread_local! {
    static NAMES: Cell<[Option<IpAddr>; 2]> = const { Cell::new([None; 2]) };
    static ASKED: Cell<usize> = const { Cell::new(0) };
}
#[allow(non_camel_case_types)]
mod libc {
    use super::*;
    #[derive(Clone, Copy)] pub struct in_addr { pub s_addr: u32 }
    #[derive(Clone, Copy)] pub struct in6_addr { pub s6_addr: [u8; 16] }
    #[derive(Clone, Copy)] pub struct sockaddr_in { pub sin_addr: in_addr }
    #[derive(Clone, Copy)] pub struct sockaddr_in6 { pub sin6_addr: in6_addr }
    pub struct ifaddrs {
        pub ifa_addr: *const Option<SocketAddr>,
        pub ifa_netmask: *const u8,
        pub ifa_next: *mut ifaddrs,
    }
    pub unsafe fn getifaddrs(list: &mut *mut ifaddrs) -> i32 {
        TAKEN.fetch_add(1, SeqCst);
        if FAIL.load(SeqCst) { return -1; }
        *list = HEAD.load(SeqCst);
        0
    }
    pub unsafe fn freeifaddrs(list: *mut ifaddrs) {
        assert_eq!(list, HEAD.load(SeqCst));
        FREED.fetch_add(1, SeqCst);
    }
}
fn check(status: i32) -> io::Result<()> {
    if status < 0 { Err(io::ErrorKind::PermissionDenied.into()) } else { Ok(()) }
}
// The entries belong to main for the whole pilot.
unsafe fn read_address(raw: *const Option<SocketAddr>) -> Option<SocketAddr> { unsafe { *raw } }
fn connect(stream: bool, to: &SocketAddr) -> io::Result<OwnedFd> {
    assert!(!stream);
    ASKED.set(to.is_ipv6() as usize);
    if NAMES.get()[ASKED.get()].is_none() { return Err(io::ErrorKind::NetworkUnreachable.into()); }
    std::fs::File::open("/dev/null").map(Into::into)
}
fn name(_: BorrowedFd<'_>, peer: bool) -> io::Result<SocketAddr> {
    assert!(!peer);
    Ok(SocketAddr::new(NAMES.get()[ASKED.get()].unwrap(), 0))
}
"""


RECORDS = r"""
    use win::{POLLS, packet::{Content, Layer, Packet, Picture, Source, read}};
    const WIRE: i64 = 1 << 61 | 600 << 48 | 800 << 32 | 5;
    let head = |number: i64| [&9u32.to_le_bytes()[..], &number.to_le_bytes()].concat();
    let layer = |i: u32, color: bool| {
        let mut out = Vec::new();
        out.extend_from_slice(&(if color { 0 } else { 70 + u64::from(i) }).to_le_bytes());
        let ids = if color { [0, 0, 1, 0x8011_2233] } else { [i % 4, 30 + i, 2, 0] };
        for word in ids { out.extend_from_slice(&word.to_le_bytes()); }
        for side in [-1.5f32, 2.25, 300.0 + i as f32, 400.5] { out.extend_from_slice(&side.to_le_bytes()); }
        for side in [1i32, 2, 300, 400] { out.extend_from_slice(&side.to_le_bytes()); }
        for side in [3i32, 4, 500, 600] { out.extend_from_slice(&side.to_le_bytes()); }
        out.extend_from_slice(&0.5f32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(out.len(), 80);
        out
    };
    // One packet, whole or in pieces, and how many times its reader waited.
    let send = |marker: u8, bytes: &[u8], files: usize, piece: usize, closes: bool| {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let image = || {
            let path = std::env::temp_dir().join(format!("ae-record-{}", std::process::id()));
            let file = File::create(&path).unwrap();
            file.set_len(16384).unwrap();
            std::fs::remove_file(path).unwrap();
            file
        };
        let files: Vec<File> = (0..files).map(|_| image()).collect();
        let fds: Vec<_> = files.iter().map(|file| file.as_fd()).collect();
        if fds.is_empty() { (&ours).write_all(&[marker]).unwrap(); }
        else { assert_eq!(send(ours.as_fd(), &[marker], &fds).unwrap(), 1); }
        POLLS.store(0, Relaxed);
        std::thread::scope(|scope| {
            let mut ours = Some(ours);
            if piece == 0 { (&*ours.as_ref().unwrap()).write_all(bytes).unwrap(); }
            else {
                let ours = ours.as_ref().unwrap().try_clone().unwrap();
                scope.spawn(move || for part in bytes.chunks(piece) {
                    (&ours).write_all(part).unwrap();
                    std::thread::sleep(std::time::Duration::from_micros(200));
                });
            }
            if closes { ours = None; }
            let result = read(&theirs, 9);
            drop(ours);
            (result, POLLS.load(Relaxed))
        })
    };
    let mut layers = [head(WIRE), 8u32.to_le_bytes().to_vec()].concat();
    for i in 0..8 { layers.extend(layer(i, i == 3)); }
    let check = |packet: Packet| {
        let Packet::Frame { number: 5, size: [600, 800], source: Source::Layers(all) } = packet else { panic!() };
        assert_eq!(all.len(), 8);
        for (i, got) in all.into_iter().enumerate() {
            let i = i as u32;
            let content = if i == 3 { Content::Color(0x8011_2233) } else { Content::Picture {
                picture: Picture { token: 70 + u64::from(i), slot: i % 4, generation: 30 + i },
                crop: [3, 4, 500, 600], opaque: true,
            } };
            assert_eq!(got, Layer { content, frame: [-1.5, 2.25, 300.0 + i as f32, 400.5],
                                    clip: [1, 2, 300, 400], alpha: 0.5 });
        }
    };
    let (packet, scene) = send(6, &layers, 0, 0, false);
    check(packet?.unwrap());
    check(send(6, &layers, 0, 7, false).0?.unwrap());
    let mut surface = head(WIRE);
    surface.extend_from_slice(&77u64.to_le_bytes());
    for word in [3u32, 4, 2432, 1] { surface.extend_from_slice(&word.to_le_bytes()); }
    let (packet, one) = send(5, &surface, 0, 0, false);
    assert!(matches!(packet?.unwrap(), Packet::Frame { number: 5, source: Source::Surface {
        picture: Picture { token: 77, slot: 3, generation: 4 }, bytes_per_row: 2432, opaque: true }, .. }));
    let modal = 1i64 << 62 | 1 << 61;
    let mut panel = head(modal | 1);
    for side in [2i32, 3] { panel.extend_from_slice(&side.to_le_bytes()); }
    for value in [1f32, -2.0, 0.5, 1.0] { panel.extend_from_slice(&value.to_le_bytes()); }
    panel.extend_from_slice(&33u32.to_le_bytes());
    panel.extend_from_slice(&0.25f32.to_le_bytes());
    panel.extend_from_slice(&0u32.to_le_bytes());
    let (packet, dialog) = send(3, &panel, 2, 0, false);
    let Packet::Panel(got) = packet?.unwrap() else { panic!() };
    let pose = (got.pose.x, got.pose.y, got.pose.scale, got.pose.alpha);
    assert_eq!((got.number, got.size, pose), (modal | 1, [2, 3], (1.0, -2.0, 0.5, 1.0)));
    let under = got.modal.unwrap();
    assert_eq!((under.base_frame, under.dim, got.image.is_some(), under.base.is_some()), (33, 0.25, true, true));
    // What is refused, and before how much of the packet.
    let kind = |(result, _): (io::Result<Option<Packet>>, usize)| result.map(|_| ()).unwrap_err().kind();
    assert_eq!(kind(send(6, &8u32.to_le_bytes(), 0, 0, false)), io::ErrorKind::InvalidData);
    assert_eq!(kind(send(6, &[head(WIRE), 9u32.to_le_bytes().to_vec()].concat(), 0, 0, false)), io::ErrorKind::InvalidData);
    let mut bad = layers.clone();
    bad[16 + 76] = 1;
    assert_eq!(kind(send(6, &bad[..16 + 80], 0, 0, false)), io::ErrorKind::InvalidData);
    for cut in [3, 11, 15, 17, 95, 100, layers.len() - 1] {
        assert_eq!(kind(send(6, &layers[..cut], 0, 0, true)), io::ErrorKind::UnexpectedEof, "{cut}");
    }
    assert_eq!(kind(send(6, &layers[..100], 0, 0, false)), io::ErrorKind::TimedOut);
    eprintln!("waits scene={scene} surface={one} dialog={dialog}");
    assert_eq!((scene, one, dialog), (11, 3, 4));
"""
