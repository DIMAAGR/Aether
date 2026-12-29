//! Fixed-size JSONL encoding under the allocator guard. These paths must
//! never allocate or call the Core telemetry service.
use super::*;

fn write_raw(fd: i32, data: &[u8]) {
    if fd < 0 {
        return;
    }
    let mut written = 0;
    while written < data.len() {
        let rest = &data[written..];
        // SAFETY: `fd` is an open output descriptor and `rest` is valid readable memory.
        let n = unsafe { libc::write(fd, rest.as_ptr().cast(), rest.len()) };
        if n <= 0 {
            break;
        }
        written += n as usize;
    }
}

struct Buf<const N: usize> {
    data: [u8; N],
    len: usize,
}

impl<const N: usize> Buf<N> {
    const fn new() -> Self {
        Self {
            data: [0; N],
            len: 0,
        }
    }
    fn push_bytes(&mut self, s: &[u8]) {
        let take = s.len().min(N.saturating_sub(self.len));
        self.data[self.len..self.len + take].copy_from_slice(&s[..take]);
        self.len += take;
    }
    fn push_str(&mut self, s: &str) {
        self.push_bytes(s.as_bytes());
    }
    fn push_json_str(&mut self, s: &str) {
        self.push_bytes(b"\"");
        for b in s.bytes() {
            match b {
                b'"' => self.push_bytes(b"\\\""),
                b'\\' => self.push_bytes(b"\\\\"),
                b'\n' => self.push_bytes(b"\\n"),
                b'\r' => self.push_bytes(b"\\r"),
                b'\t' => self.push_bytes(b"\\t"),
                0x20..=0x7e => self.push_bytes(&[b]),
                _ => self.push_bytes(b"?"),
            }
        }
        self.push_bytes(b"\"");
    }
    // Fill digits from the end so each number needs just one bounded
    // digit copy. The same prefix fits even in a partially full buffer.
    fn push_u64(&mut self, mut v: u64) {
        if v == 0 {
            self.push_bytes(b"0");
            return;
        }
        let mut tmp = [0u8; 20];
        let mut i = tmp.len();
        while v > 0 {
            i -= 1;
            tmp[i] = b'0' + (v % 10) as u8;
            v /= 10;
        }
        self.push_bytes(&tmp[i..]);
    }
    fn push_hex(&mut self, mut v: usize) {
        self.push_bytes(b"\"0x");
        if v == 0 {
            self.push_bytes(b"0\"");
            return;
        }
        let mut tmp = [0u8; 16];
        let mut i = tmp.len();
        while v > 0 {
            i -= 1;
            let d = (v & 0xf) as u8;
            tmp[i] = if d < 10 { b'0' + d } else { b'a' + (d - 10) };
            v >>= 4;
        }
        self.push_bytes(&tmp[i..]);
        self.push_bytes(b"\"");
    }
    fn as_bytes(&self) -> &[u8] {
        &self.data[..self.len]
    }
}

pub(super) fn stack(fd: i32, id: u32, frames: &[usize]) {
    let mut buf = Buf::<1024>::new();
    buf.push_str("{\"ev\":\"stack\",\"id\":");
    buf.push_u64(id as u64);
    buf.push_str(",\"frames\":[");
    for (i, &frame) in frames.iter().enumerate() {
        if i > 0 {
            buf.push_bytes(b",");
        }
        buf.push_hex(frame);
    }
    buf.push_str("]}\n");
    write_raw(fd, buf.as_bytes());
}

pub(super) fn sample(fd: i32, now: u64) {
    let mut buf = Buf::<256>::new();
    buf.push_str("{\"ev\":\"sample\",\"t_ns\":");
    buf.push_u64(now);
    buf.push_str(",\"live\":");
    buf.push_u64(LIVE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"peak\":");
    buf.push_u64(PEAK_LIVE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"alloc\":");
    buf.push_u64(TOTAL_ALLOC_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"free\":");
    buf.push_u64(TOTAL_FREE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"count\":");
    buf.push_u64(LIVE_COUNT.load(Ordering::Relaxed));
    buf.push_str("}\n");
    write_raw(fd, buf.as_bytes());
}

// Both transitions carry the same allocation identity. The caller retains
// the original ID even if a concurrent resize has reused the address.
pub(super) enum Change {
    Alloc,
    Free,
}

pub(super) fn transition(
    fd: i32,
    change: Change,
    id: u64,
    sz: u64,
    now: u64,
    tid: usize,
    sid: u32,
) {
    let mut buf = Buf::<256>::new();
    buf.push_str(match change {
        Change::Alloc => "{\"ev\":\"alloc\",\"id\":",
        Change::Free => "{\"ev\":\"free\",\"id\":",
    });
    buf.push_u64(id);
    buf.push_str(",\"sz\":");
    buf.push_u64(sz);
    buf.push_str(",\"t_ns\":");
    buf.push_u64(now);
    buf.push_str(",\"tid\":");
    buf.push_u64(tid as u64);
    buf.push_str(",\"sid\":");
    buf.push_u64(sid as u64);
    buf.push_str("}\n");
    write_raw(fd, buf.as_bytes());
}

pub(super) fn metadata(fd: i32, pid: u64, t0: u64, load_addr: usize, exe: &str) {
    let mut buf = Buf::<1024>::new();
    buf.push_str("{\"ev\":\"meta\",\"pid\":");
    buf.push_u64(pid);
    buf.push_str(",\"t0_ns\":");
    buf.push_u64(t0);
    buf.push_str(",\"bt_min\":");
    buf.push_u64(BT_MIN.load(Ordering::Relaxed) as u64);
    buf.push_str(",\"load_addr\":");
    buf.push_hex(load_addr);
    buf.push_str(",\"exe\":");
    buf.push_json_str(exe);
    buf.push_str("}\n");
    write_raw(fd, buf.as_bytes());
}

pub(super) fn summary(fd: i32, now: u64, tables: &Tables, slots: &[AllocEntry]) {
    for e in slots {
        if e.ptr > 1 {
            let mut buf = Buf::<256>::new();
            buf.push_str("{\"ev\":\"survivor\",\"id\":");
            buf.push_u64(e.id);
            buf.push_str(",\"sz\":");
            buf.push_u64(e.size);
            buf.push_str(",\"t_ns\":");
            buf.push_u64(e.t_ns);
            buf.push_str(",\"sid\":");
            buf.push_u64(e.stack_id as u64);
            buf.push_str("}\n");
            write_raw(fd, buf.as_bytes());
        }
    }
    let mut buf = Buf::<2048>::new();
    buf.push_str("{\"ev\":\"exit\",\"t_ns\":");
    buf.push_u64(now);
    buf.push_str(",\"total_alloc_bytes\":");
    buf.push_u64(TOTAL_ALLOC_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"total_alloc_count\":");
    buf.push_u64(TOTAL_ALLOC_COUNT.load(Ordering::Relaxed));
    buf.push_str(",\"total_free_bytes\":");
    buf.push_u64(TOTAL_FREE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"total_free_count\":");
    buf.push_u64(TOTAL_FREE_COUNT.load(Ordering::Relaxed));
    buf.push_str(",\"live_bytes\":");
    buf.push_u64(LIVE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"live_count\":");
    buf.push_u64(LIVE_COUNT.load(Ordering::Relaxed));
    buf.push_str(",\"peak_live_bytes\":");
    buf.push_u64(PEAK_LIVE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"peak_t_ns\":");
    buf.push_u64(PEAK_T_NS.load(Ordering::Relaxed));
    buf.push_str(",\"dropped_allocs\":");
    buf.push_u64(tables.dropped_allocs);
    buf.push_str(",\"dropped_stacks\":");
    buf.push_u64(tables.dropped_stacks);
    buf.push_str(",\"buckets\":[");
    for (i, b) in tables.buckets.iter().enumerate() {
        if i > 0 {
            buf.push_bytes(b",");
        }
        buf.push_str("{\"ab\":");
        buf.push_u64(b.alloc_bytes);
        buf.push_str(",\"ac\":");
        buf.push_u64(b.alloc_count);
        buf.push_str(",\"lb\":");
        buf.push_u64(b.live_bytes);
        buf.push_str(",\"lc\":");
        buf.push_u64(b.live_count);
        buf.push_str(",\"pb\":");
        buf.push_u64(b.peak_bytes);
        buf.push_bytes(b"}");
    }
    buf.push_str("]}\n");
    write_raw(fd, buf.as_bytes());
}
