"""Single-process, isolated Darwin probes for the private reservation and its lock."""
import unittest

from .allocations import FRESH_COUNTER
from .locks import fixture
from .selecao import ROOT, function, pilot

ACTIVATION = ROOT / "src/core/services/telemetry/activation.rs"


STORAGE = ROOT / "src/core/contracts/profile_storage.rs"
CONTRACTS = f'mod core {{ pub mod contracts {{ #[path="{STORAGE}"] pub mod profile_storage; }} }}'


class Reservation(unittest.TestCase):
    def test_fixed_record(self):
        source = ACTIVATION.read_text()
        pilot(FRESH_COUNTER + CONTRACTS + source[source.index("use std::fs::File;"):] + r'''
fn main() {
    let binding = Binding {
        owner: 0x04030201,
        volume: (0x0c0b0a0908070605, 0x14131211100f0e0d),
        instance: std::array::from_fn(|i| 21 + i as u8),
        generation: 0x28272625, session: Some([7; 16]),
    };
    let issued = Stamp {
        boot: std::array::from_fn(|i| 57 + i as u8),
        continuous_ns: 0x302f2e2d2c2b2a29, realtime_ns: 0x3837363534333231,
    };
    let mut costs = [0; 2];
    for (tag, mode) in [(1, Mode::Aggregate), (2, Mode::Detailed), (3, Mode::Trace)] {
        for (target, token) in [(Target::Next, 0), (Target::Session([7;16]), 7)] {
            let mut reference = [token; 90];
            reference[..2].copy_from_slice(&[2, tag]);
            for (byte, expected) in reference[18..].iter_mut().zip(1..=72) {
                *byte = expected;
            }
            let request = Request { target, mode, issued };
            FRESH.store(0, Relaxed);
            let bytes = request.encode(binding);
            costs[0] += FRESH.swap(0, Relaxed);
            assert_eq!(bytes.as_slice(), reference);
            let decoded = Request::decode(&reference, binding).unwrap();
            costs[1] += FRESH.load(Relaxed);
            assert!(decoded.target == target && decoded.mode == mode && decoded.valid(issued));
            assert_eq!(Request::decode(&reference[..89], binding).err().unwrap().kind(), INVALID);
            for i in (0..2).chain(18..58) {
                let mut bad = reference;
                bad[i] ^= 0x80;
                assert_eq!(Request::decode(&bad, binding).err().unwrap().kind(),
                    if i < 2 { INVALID } else { DENIED });
            }
        }
    }
    println!("records=6 fresh={costs:?}");
    assert_eq!(costs, [0, 0]);
}
''')

    def test_single_open(self):
        source = ACTIVATION.read_text()
        profile = (ROOT / "src/core/app/profile.rs").read_text()
        private = (ROOT / "src/platforms/macos/private_files/directory.rs").read_text().replace("pub(super) fn component(", "fn component(")
        decisions = (ROOT / "src/subsystems/android/permissions/decisions.rs").read_text()
        opens = [function(private, n) for n in ("validate_component", "component", "open", "open_with")]
        if "fn open_lock(" in private:
            opens.append(function(private, "open_lock"))
        setup = profile[profile.index("ops: Ops {"):profile.index("lock: file::lock_exclusive,")]
        setup = setup[:setup.index("read: private_files::read_object,")]
        guard = fixture().split("#[test]")[0].replace(
            "mod private_files {",
            "mod private_files {\nuse std::{ffi::CString, os::fd::FromRawFd};\n" + "\n".join(opens))
        pilot(guard + CONTRACTS + r'''
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static OPENS: AtomicUsize = AtomicUsize::new(0);
mod libc {
    #![allow(non_camel_case_types)]
    use super::*;
    pub type c_int = i32;
    // Darwin fcntl.h. Count each call before forwarding its original arguments.
    pub const O_RDONLY:i32=0; pub const O_WRONLY:i32=1; pub const O_RDWR:i32=2;
    pub const O_CREAT:i32=0x200; pub const O_EXCL:i32=0x800;
    pub const O_CLOEXEC:i32=0x1000000; pub const O_NOFOLLOW:i32=0x100;
    pub const O_NONBLOCK:i32=4;
    unsafe extern "C" {
        #[link_name="openat"] fn native(fd:i32, name:*const i8, flags:i32, ...)->i32;
    }
    pub unsafe fn openat(fd:i32, name:*const i8, flags:i32, mode:i32)->i32 {
        OPENS.fetch_add(1, Relaxed);
        // SAFETY: the production caller supplies a live directory, component and promoted mode.
        unsafe { native(fd, name, flags, mode) }
    }
}
mod permissions {
    use super::*;
    use std::{time::Duration, io::ErrorKind};
    use private_files::Held;
''' + decisions[decisions.index("const LOCK:"):decisions.index("#[derive")] +
        decisions[decisions.index("struct Lock {"):decisions.index("impl Decisions {")] + r'''
    pub fn acquire(dir:&File)->io::Result<()> { Lock::take(dir).map(drop) }
}
mod activation {
    use super::{OPENS, Relaxed, private_files, memory::file};
''' + source[source.index("use std::fs::File;"):] + r'''
    pub fn check(root:&File)->io::Result<[usize; 2]> {
        let calls = std::cell::Cell::new(0);
        let owner = root.metadata()?.uid();
        let auth = || {
            calls.set(calls.get()+1);
            Ok(Binding {owner, volume:(1,2), instance:[1;16], generation:1, session:None})
        };
        let store = Store { root, authorize:&auth, clock:&|| unreachable!(),
''' + setup + r'''
            lock:file::lock_exclusive, read:|_,_,_| unreachable!(),
            publish:|_,_,_,_| unreachable!(), remove:|_,_| unreachable!(),
        }};
        OPENS.store(0, Relaxed);
        let (mut first, _) = store.acquire()?;
        let cold = OPENS.swap(0, Relaxed);
        use std::io::Write;
        first.write_all(b"held")?;
        let ino = first.metadata()?.ino();
        assert_eq!(store.acquire().err().unwrap().kind(), io::ErrorKind::WouldBlock);
        assert_eq!(calls.get(), 1);
        drop(first);
        OPENS.store(0, Relaxed);
        let (second, _) = store.acquire()?;
        let hot = OPENS.load(Relaxed);
        assert_eq!(second.metadata()?.ino(), ino);
        assert_eq!(std::fs::read("profile.lock")?, b"held");
        drop(second);
        std::fs::hard_link("profile.lock", "alias")?;
        assert_eq!(store.acquire().err().unwrap().kind(), DENIED);
        std::fs::rename("profile.lock","original")?;
        std::fs::remove_file("alias")?;
        std::os::unix::fs::symlink("original", "profile.lock")?;
        assert!(store.acquire().is_err());
        assert_eq!(calls.get(), 2);
        Ok([cold,hot])
    }
}
fn main()->io::Result<()> {
    let root = File::open(".")?;
    let profile = activation::check(&root)?;
    OPENS.store(0, Relaxed);
    permissions::acquire(&root)?;
    let cold = OPENS.swap(0, Relaxed);
    permissions::acquire(&root)?;
    let permissions = [cold, OPENS.load(Relaxed)];
    println!("openat cold/hot profile={profile:?} permissions={permissions:?}");
    assert_eq!([profile, permissions], [[1,1];2]);
    Ok(())
}
''')

    def test_names(self):
        pilot(FRESH_COUNTER + names() + r'''
fn main() {
    let longest = format!("a.{}", "x".repeat(253));
    let longer = format!("{longest}x");
    let huge = ".".repeat(100_000);
    let mut fresh = 0;
    for (value, package, class) in [
        ("", false, false), ("alone", false, false), ("a.b",true,true),
        ("a..b",false,false), ("a.",false,false), (".a",false,false),
        ("a.b.c_9",true,true), ("_._",true,true), ("a.9",false,false),
        ("a.$B",false,false), ("a.B$1",false,true), ("a.B$C.D",false,true),
        ("a.b\0",false,false), ("a.é",false,false),
        (&longest,true,true), (&longer,false,false), (&huge,false,false)
    ] {
        FRESH.store(0, Relaxed);
        let actual = (package_name(value), class_name(value));
        fresh += FRESH.load(Relaxed);
        assert_eq!(actual, (package,class));
    }
    println!("names=34 fresh={fresh}");
    assert_eq!(fresh, 0);
}
''')

    def test_decisions(self):
        source = (ROOT / "src/subsystems/android/permissions/decisions.rs").read_text()
        # Compile the actual codec, excluding unrelated storage and file operations.
        pilot(FRESH_COUNTER + names() + r'''
use std::{collections::BTreeMap, time::Duration};
''' + source[source.index("const RECORD:"):source.index("/// One writer")] +
              "impl Decisions {\n" + source[source.index("}", source.index("        Ok(next)")) + 1:source.index("#[cfg(test)]\nmod tests")] + r'''
fn main() {
    let package = "org.a";
    let mut entries = BTreeMap::new();
    let mut reference = String::from("aether-permissions 1\npackage org.a\n");
    for i in 0..256 {
        let (answer,text) = match i % 3 {
            0 => (Decision::Allow, "allow"), 1 => (Decision::Deny, "deny"),
            _ => (Decision::DenyOnce, "deny-once"),
        };
        let name = format!("a.permission.P{i:03}");
        reference.push_str(&format!("{name} {text}\n"));
        entries.insert(name,answer);
    }
    let decisions = Decisions(entries);
    FRESH.store(0, Relaxed);
    let encoded = decisions.encode(package);
    let write = FRESH.swap(0, Relaxed);
    assert_eq!(encoded,reference);
    let mut baseline = BTreeMap::new();
    for (k,v) in &decisions.0 { baseline.insert(k.clone(),*v); }
    let tree = FRESH.swap(0, Relaxed);
    let parsed = Decisions::parse(reference.as_bytes(),package).unwrap();
    let read = FRESH.load(Relaxed);
    assert_eq!(parsed.0, baseline);
    let header = "aether-permissions 1\npackage org.a\n";
    assert_eq!(Decisions::parse(header.as_bytes(),package),Some(Decisions::default()));
    for suffix in ["\n","a.b allow","a.b allow\r\n","a.b Allow\n",
        "a.b  deny\n","a.b deny\na.b allow\n","a.z allow\na.b allow\n",
        "a.b allow\n\n","a.b\0 deny-once\n","a.b deny-once \n"] {
        assert!(Decisions::parse(format!("{header}{suffix}").as_bytes(),package).is_none());
    }
    assert!(Decisions::parse(format!("{reference}a.z allow\n").as_bytes(),package).is_none());
    assert!(Decisions::parse(reference.as_bytes(),"org.b").is_none());
    assert!(Decisions::parse(&[255],package).is_none());
    println!("answers=256 encode={write} parse={read} tree={tree}");
    assert_eq!((write,read),(1,tree));
}
''')


def names():
    admission = (ROOT / "src/subsystems/android/admission/digest.rs").read_text()
    return "\n".join(function(admission, f) for f in ("java_name", "package_name", "class_name"))
