//! Small guest inputs and answers of one system call, admitted as a whole.
//! Streams with partial-read semantics must keep their own progress counters.
use super::{AddressSpace, Pending};
use crate::platforms::memory::copy;
use crate::subsystems::linux::SPACE;
use std::sync::Mutex;

// The largest bpf_attr and ashmem name each fit this stack budget. Avoid
// allocating per syscall or staging an entire guest page for a four-byte key.
const CONTROL_BYTES: usize = 256;

pub(in crate::subsystems::linux) fn read_control(
    at: usize,
    out: &mut [u8],
) -> Result<bool, Pending> {
    read_with(&SPACE, at, out, AddressSpace::accessible, copy::read)
}

fn read_with(
    space: &Mutex<AddressSpace>,
    at: usize,
    out: &mut [u8],
    validate: impl FnOnce(&AddressSpace, usize, usize, bool) -> Result<bool, Pending>,
    read: impl FnOnce(usize, &mut [u8]) -> bool,
) -> Result<bool, Pending> {
    let guard = space.lock().unwrap_or_else(|e| e.into_inner());
    // SPACE excludes replacement between admission and Mach. A failed Mach
    // read may have written a prefix, which must stay private to this frame.
    let mut scratch = [0; CONTROL_BYTES];
    if !validate(&guard, at, out.len(), false)? || out.len() > scratch.len() {
        return Ok(false);
    }
    let staged = &mut scratch[..out.len()];
    if !read(at, staged) {
        return Ok(false);
    }
    out.copy_from_slice(staged);
    Ok(true)
}

/// Callers translate a rejected range or Mach failure to EFAULT.
///
/// The whole range is admitted before the first byte: a refused or `Pending`
/// page anywhere in it leaves the guest untouched. That is the only case with
/// this guarantee. Once the Mach copy starts there is no rollback, so `false`
/// after admission may leave a written prefix. Streams that owe the guest a
/// partial count must not use this function.
pub(in crate::subsystems::linux) fn write_control(
    at: usize,
    bytes: &[u8],
) -> Result<bool, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(at, bytes.len(), true)? {
        return Ok(false);
    }
    // SAFETY: SPACE keeps the admitted writable guest range mapped.
    // Callers serialize into host buffers disjoint from guest memory.
    Ok(unsafe { copy::write(at, bytes) })
}

#[cfg(test)]
mod reconstrucao_t20 {
    use super::super::Backing;
    use super::*;
    use crate::platforms::memory::{Protection, anonymous, file};
    use crate::subsystems::linux::PAGE_SIZE;
    use std::os::fd::AsFd;

    struct View(usize);

    impl Drop for View {
        fn drop(&mut self) {
            let mut guard = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            guard.remove(&(self.0..self.0 + 2 * PAGE_SIZE));
            // SAFETY: the test owns both pages and has removed guest access.
            unsafe { anonymous::unmap(self.0, 2 * PAGE_SIZE) }.unwrap();
        }
    }

    #[test]
    fn control_page_boundary() {
        let p = PAGE_SIZE;
        let backing = file::anonymous((2 * p) as u64).unwrap();
        // SAFETY: Darwin picks a fresh address. View owns it until drop.
        let view = View(
            unsafe { file::map(backing.as_fd(), None, 2 * p, 0, true, Protection::ReadWrite) }
                .unwrap(),
        );
        let at = view.0 + p - 2;
        SPACE.lock().unwrap_or_else(|e| e.into_inner()).insert(
            view.0..view.0 + p,
            Backing::SharedMemory { may_write: true },
            None,
            None,
        );
        let mut bytes = [7; 4];
        assert_eq!(read_control(at, &mut []), Ok(true));
        assert_eq!(read_control(usize::MAX, &mut bytes), Ok(false));
        assert_eq!(read_control(at, &mut bytes), Ok(false));
        assert_eq!(bytes, [7; 4]);
        assert_eq!(write_control(at, &[1, 2, 3, 4]), Ok(false));
        assert_eq!(read_control(at, &mut bytes[..2]), Ok(true));
        assert_eq!(bytes, [0, 0, 7, 7]);
        SPACE.lock().unwrap_or_else(|e| e.into_inner()).insert(
            view.0 + p..view.0 + 2 * p,
            Backing::SharedMemory { may_write: true },
            None,
            None,
        );
        assert_eq!(write_control(at, &[1, 2, 3, 4]), Ok(true));
        assert_eq!(read_control(at, &mut bytes), Ok(true));
        assert_eq!(bytes, [1, 2, 3, 4]);
        backing.set_len(p as u64).unwrap();
        bytes.fill(7);
        assert_eq!(read_control(at, &mut bytes), Ok(false));
        assert_eq!(bytes, [7; 4]);
    }

    #[test]
    fn read_is_integral() {
        let space = Mutex::new(AddressSpace::new());
        let mut out = [0xa5; 4];
        let at = PAGE_SIZE - 2;
        let pending = Pending("segunda página");
        let result = read_with(
            &space,
            at,
            &mut out,
            |_, start, len, write| {
                assert_eq!((start, len, write), (at, 4, false));
                Err(pending)
            },
            |_, _| panic!("read before admission"),
        );
        assert_eq!(result, Err(pending));
        assert_eq!(out, [0xa5; 4]);

        for complete in [false, true] {
            let ok = read_with(
                &space,
                at,
                &mut out,
                |_, _, _, _| Ok(true),
                |_, buf| {
                    std::thread::scope(|scope| {
                        scope
                            .spawn(|| assert!(space.try_lock().is_err()))
                            .join()
                            .unwrap();
                    });
                    buf[..2].fill(1);
                    if complete {
                        buf[2..].fill(2);
                    }
                    complete
                },
            );
            assert_eq!(ok, Ok(complete));
            assert_eq!(out, if complete { [1, 1, 2, 2] } else { [0xa5; 4] });
            assert!(space.try_lock().is_ok());
        }
    }
}
