//! Private routing fixture. The optimized binary exposes code for inspection only.
#![allow(dead_code)]

mod decision;
use decision::FixturePrincipal;
use std::hint::black_box;

#[cfg(feature = "telemetry")]
mod stages;
#[cfg(feature = "telemetry")]
mod process {
    pub enum Clock {
        Monotonic,
        Realtime,
        ThreadCpuTime,
    }
    pub fn clock_ns(_: Clock) -> std::io::Result<i64> {
        panic!("disabled route reached a clock")
    }
}

#[cfg(sentinel)]
static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[inline(always)]
fn decision(sid: &[u8]) -> bool {
    #[cfg(sentinel)]
    CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    FixturePrincipal::matches_visual_context(sid)
}

// SAFETY: this standalone binary has a single definition of this private
// fixture symbol. No C ABI or external caller consumes these Rust slices.
#[unsafe(no_mangle)]
#[inline(never)]
pub fn aether_fixture_batch(inputs: &[&[u8]], answers: &mut [u8]) {
    assert_eq!(inputs.len(), answers.len());
    for (input, answer) in inputs.iter().zip(answers.iter_mut()) {
        let sid = black_box(*input);
        #[cfg(feature = "telemetry")]
        let value = stages::timed("fixture.sid", || decision(sid));
        #[cfg(not(feature = "telemetry"))]
        let value = decision(sid);
        *answer = u8::from(black_box(value));
    }
}

#[cfg(sentinel)]
fn main() {
    use std::sync::atomic::Ordering::Relaxed;
    let sid = b"u:r:untrusted_app:s0:c9,c256,c512,c768\0";
    let mut changed = *sid;
    changed[sid.len() - 2] ^= 1;
    let double = [&sid[..], &[0]].concat();
    let inputs: [&[u8]; 6] = [
        sid,
        b"",
        &sid[..sid.len() - 1],
        &double,
        b"u:r:\0",
        &changed,
    ];
    let mut answers = [2; 6];
    aether_fixture_batch(&inputs, &mut answers);
    let calls = CALLS.load(Relaxed);
    #[cfg(feature = "telemetry")]
    let loads = stages::sentinel_loads();
    #[cfg(not(feature = "telemetry"))]
    let loads = 0;
    for answer in answers {
        print!("{answer}");
    }
    println!(" calls={calls} loads={loads}");
}

#[cfg(not(sentinel))]
fn main() {
    #[cfg(feature = "telemetry")]
    {
        // The optimizer otherwise proves ON is constant for this isolated
        // binary. Keep the mutators reachable without activating either one.
        fn install(sink: std::rc::Rc<dyn stages::routing::Sink>) {
            stages::routing::scoped(sink, || ());
        }
        black_box(stages::enable as fn());
        black_box(install as fn(_));
    }
    black_box(aether_fixture_batch as fn(&[&[u8]], &mut [u8]));
}
