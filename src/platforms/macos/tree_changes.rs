//! Notice when anything below a directory changes, whoever changes it.
//!
//! FSEvents follows the whole tree with one descriptor. The library is loaded
//! on first use, so the sessions that never ask do not pay for it.
use super::{
    core_foundation::{List, Text},
    fd_events::{pipe, read_pipe, write_marker},
    private_files::path_of,
};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    fs::File,
    io,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    ptr,
    sync::{Arc, Mutex, Weak},
};

const LIBRARY: &CStr =
    c"/System/Library/Frameworks/CoreServices.framework/Frameworks/FSEvents.framework/FSEvents";
const SINCE_NOW: u64 = u64::MAX;
const NO_DEFER: u32 = 2;
/// Changes that come together are told together.
const LATENCY: f64 = 0.2;

type Stream = *mut c_void;
type Queue = *mut c_void;
type Callback =
    extern "C" fn(*const c_void, *mut c_void, usize, *mut c_void, *const u32, *const u64);

#[repr(C)]
struct Context {
    version: isize,
    info: *mut c_void,
    retain: *const c_void,
    release: *const c_void,
    describe: *const c_void,
}

unsafe extern "C" {
    fn dispatch_queue_create(label: *const c_char, attributes: *const c_void) -> Queue;
    fn dispatch_sync_f(queue: Queue, context: *mut c_void, work: extern "C" fn(*mut c_void));
    fn dispatch_release(queue: Queue);
}

struct Library(*mut c_void);

// SAFETY: this opaque dyld handle is never dereferenced. The last owner can
// balance dlopen from any thread. Streams and their queues are not shared.
unsafe impl Send for Library {}
// SAFETY: the handle is immutable, and access to symbols keeps the owner alive.
unsafe impl Sync for Library {}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: one owned reference per successful dlopen.
        unsafe { libc::dlclose(self.0) };
    }
}

/// The FSEvents calls, with the ABI of its public header.
struct Calls {
    _library: Library,
    create: unsafe extern "C" fn(
        *const c_void,
        Callback,
        *const Context,
        *const c_void,
        u64,
        f64,
        u32,
    ) -> Stream,
    set_queue: unsafe extern "C" fn(Stream, Queue),
    start: unsafe extern "C" fn(Stream) -> u8,
    stop: unsafe extern "C" fn(Stream),
    invalidate: unsafe extern "C" fn(Stream),
    release: unsafe extern "C" fn(Stream),
}

impl Calls {
    // Reuse only the library, never a stream or its caller's directory.
    // A weak reference leaves nothing loaded on behalf of idle observers.
    fn load() -> io::Result<Arc<Self>> {
        static ACTIVE: Mutex<Weak<Calls>> = Mutex::new(Weak::new());
        let active = || ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(calls) = active().upgrade() {
            return Ok(calls);
        }
        // Neither opening nor closing a library may run under this mutex.
        let calls = Arc::new(Self::open()?);
        let mut slot = active();
        if let Some(winner) = slot.upgrade() {
            drop(slot);
            return Ok(winner);
        }
        *slot = Arc::downgrade(&calls);
        Ok(calls)
    }

    fn open() -> io::Result<Self> {
        // SAFETY: a terminated path of a system library.
        let library = unsafe { libc::dlopen(LIBRARY.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
        if library.is_null() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let owner = Library(library);
        let symbol = |name: &CStr| {
            // SAFETY: the library is open and the name is terminated.
            let found = unsafe { libc::dlsym(library, name.as_ptr()) };
            if found.is_null() {
                Err(io::Error::from(io::ErrorKind::Unsupported))
            } else {
                Ok(found)
            }
        };
        // SAFETY: each address belongs to the function its field declares.
        unsafe {
            Ok(Self {
                _library: owner,
                create: std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn(
                        *const c_void,
                        Callback,
                        *const Context,
                        *const c_void,
                        u64,
                        f64,
                        u32,
                    ) -> Stream,
                >(symbol(c"FSEventStreamCreate")?),
                set_queue: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Stream, Queue)>(
                    symbol(c"FSEventStreamSetDispatchQueue")?,
                ),
                start: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Stream) -> u8>(
                    symbol(c"FSEventStreamStart")?,
                ),
                stop: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Stream)>(symbol(
                    c"FSEventStreamStop",
                )?),
                invalidate: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Stream)>(
                    symbol(c"FSEventStreamInvalidate")?,
                ),
                release: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Stream)>(symbol(
                    c"FSEventStreamRelease",
                )?),
            })
        }
    }
}

extern "C" fn changed(
    _stream: *const c_void,
    writer: *mut c_void,
    _count: usize,
    _paths: *mut c_void,
    _flags: *const u32,
    _ids: *const u64,
) {
    // SAFETY: `TreeChanges` keeps this descriptor until its queue is drained.
    let writer = unsafe { &*writer.cast::<OwnedFd>() };
    // A full pipe already says that something changed. EINTR doesn't.
    while write_marker(writer.as_fd()).is_err_and(|e| e.kind() == io::ErrorKind::Interrupted) {}
}

extern "C" fn nothing(_: *mut c_void) {}

/// A descriptor that is readable after something changed below a directory.
pub(crate) struct TreeChanges {
    calls: Arc<Calls>,
    stream: Stream,
    queue: Queue,
    reader: OwnedFd,
    // Its address is the context of the callback.
    _writer: Box<OwnedFd>,
}

impl AsFd for TreeChanges {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.reader.as_fd()
    }
}

impl TreeChanges {
    pub(crate) fn new(root: &File) -> io::Result<Self> {
        let calls = Calls::load()?;
        let path = Text::new(&CString::new(path_of(root)?)?)?;
        let paths = List::of(&path)?;
        let [reader, writer] = pipe(true).map_err(io::Error::from)?;
        let writer = Box::new(writer);
        let context = Context {
            version: 0,
            info: ptr::from_ref(&*writer).cast_mut().cast(),
            retain: ptr::null(),
            release: ptr::null(),
            describe: ptr::null(),
        };
        // SAFETY: a terminated label. Null attributes make a serial queue.
        let queue = unsafe { dispatch_queue_create(c"aether.tree-changes".as_ptr(), ptr::null()) };
        if queue.is_null() {
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        // SAFETY: the stream copies the context and retains the paths.
        let stream = unsafe {
            (calls.create)(
                ptr::null(),
                changed,
                &context,
                paths.as_ptr(),
                SINCE_NOW,
                LATENCY,
                NO_DEFER,
            )
        };
        if stream.is_null() {
            // SAFETY: the queue was created here and nothing else holds it.
            unsafe { dispatch_release(queue) };
            return Err(io::ErrorKind::Unsupported.into());
        }
        // SAFETY: a new stream, scheduled once before it starts.
        let started = unsafe {
            (calls.set_queue)(stream, queue);
            (calls.start)(stream)
        };
        // From here on the drop ends the stream. Stopping one that never
        // started is harmless.
        let changes = Self {
            calls,
            stream,
            queue,
            reader,
            _writer: writer,
        };
        if started == 0 {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(changes)
    }

    /// Whether anything changed since the last time.
    pub(crate) fn take(&self) -> bool {
        let mut any = false;
        // The observer rescans once per batch, irrespective of its size.
        let mut block = [0; 256];
        loop {
            match read_pipe(self.reader.as_fd(), &mut block) {
                Ok(0) => break,
                Ok(_) => any = true,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        any
    }
}

impl Drop for TreeChanges {
    fn drop(&mut self) {
        // SAFETY: the stream and the queue are live and owned here. No callback
        // starts after the invalidation, and the empty work waits for the last.
        unsafe {
            (self.calls.stop)(self.stream);
            (self.calls.invalidate)(self.stream);
            dispatch_sync_f(self.queue, ptr::null_mut(), nothing);
            (self.calls.release)(self.stream);
            dispatch_release(self.queue);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::fd_events::{Interest, poll};
    use std::{fs, time::Duration};

    #[test]
    fn a_change_deep_in_the_tree_wakes_the_reader() {
        let root = std::env::temp_dir().join(format!("tree-changes-{}", std::process::id()));
        let deep = root.join("a/b");
        fs::create_dir_all(&deep).unwrap();
        let changes = TreeChanges::new(&File::open(&root).unwrap()).unwrap();
        let ready = |wait| {
            let interest = Interest {
                fd: changes.as_fd(),
                read: true,
                write: false,
            };
            poll(&[interest], Some(wait)).unwrap()[0].read
        };
        for text in ["one", "changed in place"] {
            // The creation of the tree may still arrive before this.
            while ready(Duration::from_millis(600)) {
                changes.take();
            }
            fs::write(deep.join("file"), text).unwrap();
            assert!(ready(Duration::from_secs(10)), "{text}");
            assert!(changes.take() && !changes.take());
        }
        drop(changes);
        fs::remove_dir_all(&root).unwrap();
    }
}
