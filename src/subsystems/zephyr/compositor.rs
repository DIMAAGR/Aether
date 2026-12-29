//! When the GPU mixes the layers of an app, and when it lets its memory go
//! (AET-213, AET-210). A process that draws on the GPU pays about 49 MB and the
//! opening once, so one dialog that never moves should not make it pay.
use super::lifecycle::SessionLifecycle;
use super::runtime::DEFAULT_RETENTION;
use crate::core::contracts::graphics::{LifecycleState, MemoryPressure, TransitionError};
use std::time::{Duration, Instant};

/// What the two ways cost on this Mac. The first values are a guess from one M3,
/// which only counts until the session has seen its own.
#[derive(Clone, Copy, Debug)]
struct Prices {
    /// The device and the pipelines, on another thread.
    opening: Duration,
    /// The queue and the first frame, when the pipelines are still there.
    returning: Duration,
    /// A frame mixed by the CPU and by the GPU, as a mean that forgets.
    memory: Option<Duration>,
    gpu: Option<Duration>,
    /// Doublings of `returning`, one for each time the GPU was the slower one.
    doubt: u32,
}

/// Frames by the GPU before it is compared, since the first ones cost more.
const SETTLED: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// The CPU mixes this frame.
    Memory,
    /// So it does, and the GPU opens meanwhile. The GPU opens once the CPU has
    /// spent as much on mixing, so a session never pays more than twice the
    /// better choice.
    Open,
    Gpu,
}

/// The `Compositor` of `GraphicsComponent`.
#[derive(Clone, Copy, Debug)]
pub struct Compositor {
    life: SessionLifecycle,
    pressure: MemoryPressure,
    /// What the CPU spent on mixing since the last rest.
    spent: Duration,
    last: Option<Instant>,
    prices: Prices,
    /// Frames by the GPU since it opened or returned.
    drawn: u32,
}

impl Default for Compositor {
    fn default() -> Self {
        Self {
            life: SessionLifecycle::new(),
            pressure: MemoryPressure::Normal,
            spent: Duration::ZERO,
            last: None,
            prices: Prices {
                opening: Duration::from_millis(45),
                returning: Duration::from_millis(10),
                memory: None,
                gpu: None,
                doubt: 0,
            },
            drawn: 0,
        }
    }
}

fn mean(seen: &mut Option<Duration>, took: Duration) {
    *seen = Some(seen.map_or(took, |seen| (seen * 7 + took) / 8));
}

impl Compositor {
    #[must_use]
    pub const fn state(&self) -> LifecycleState {
        self.life.state()
    }

    fn retention(&self) -> Duration {
        Duration::from_millis(DEFAULT_RETENTION.idle_ms_for(self.pressure).into())
    }

    /// Chooses who mixes the next frame. Under critical pressure it is the CPU,
    /// and what was open has to go.
    ///
    /// # Errors
    /// Only if the states were left out of order.
    pub fn choose(
        &mut self,
        now: Instant,
        pressure: MemoryPressure,
    ) -> Result<Path, TransitionError> {
        self.pressure = pressure;
        if (self.last).is_some_and(|last| now.duration_since(last) >= self.retention()) {
            self.spent = Duration::ZERO;
        }
        self.last = Some(now);
        let critical = pressure == MemoryPressure::Critical;
        match self.state() {
            LifecycleState::Active if critical => {
                self.life.suspend()?;
                self.spent = Duration::ZERO;
            }
            // Here the CPU is the faster one. It has to be shown again, for
            // twice the price each time.
            LifecycleState::Active if self.slower() => {
                self.life.suspend()?;
                self.spent = Duration::ZERO;
                self.prices.doubt = (self.prices.doubt + 1).min(8);
                self.prices.gpu = None;
            }
            LifecycleState::Active => return Ok(Path::Gpu),
            LifecycleState::Dormant if !critical && self.spent >= self.prices.opening => {
                self.life.begin_init()?;
                return Ok(Path::Open);
            }
            LifecycleState::Suspended
                if !critical && self.spent >= self.prices.returning * (1 << self.prices.doubt) =>
            {
                self.life.activate()?;
                self.drawn = 0;
                return Ok(Path::Gpu);
            }
            _ => {}
        }
        Ok(Path::Memory)
    }

    /// The CPU mixed a frame that the GPU could have mixed.
    pub fn mixed_in_memory(&mut self, took: Duration) {
        self.spent += took;
        mean(&mut self.prices.memory, took);
    }

    /// The GPU mixed a frame, from the call to the picture.
    pub fn mixed_on_gpu(&mut self, took: Duration) {
        self.drawn = self.drawn.saturating_add(1);
        match self.drawn {
            // What the queue and the memory of the driver cost here.
            1 => self.prices.returning = took,
            2..4 => {}
            _ => mean(&mut self.prices.gpu, took),
        }
    }

    fn slower(&self) -> bool {
        let Prices { memory, gpu, .. } = self.prices;
        self.drawn >= SETTLED && gpu.zip(memory).is_some_and(|(gpu, memory)| gpu > memory)
    }

    /// The device and the pipelines are ready, after `took`. The next frame may
    /// use them.
    ///
    /// # Errors
    /// If nothing was opening.
    pub fn opened(&mut self, took: Duration) -> Result<(), TransitionError> {
        // Resumption from Suspended is a decision of choose, not a second
        // completion of the original worker.
        if self.state() != LifecycleState::Initializing {
            return Err(TransitionError {
                from: self.state(),
                to: LifecycleState::Active,
            });
        }
        self.life.activate()?;
        self.prices.opening = took;
        self.drawn = 0;
        Ok(())
    }

    /// No worker remains after a failed spawn, preparation or join. Require
    /// fresh CPU work before trying again so a failure cannot spin per frame.
    pub(crate) fn opening_failed(&mut self) -> Result<(), TransitionError> {
        self.life.transition_to(LifecycleState::Dormant)?;
        self.spent = Duration::ZERO;
        Ok(())
    }

    /// When the memory goes back if no other frame comes.
    #[must_use]
    pub fn rest_at(&self) -> Option<Instant> {
        let open = self.state() == LifecycleState::Active;
        self.last
            .filter(|_| open)
            .map(|last| last + self.retention())
    }

    /// Whether it is time to let the memory go.
    ///
    /// # Errors
    /// Only if the states were left out of order.
    pub fn rest(&mut self, now: Instant) -> Result<bool, TransitionError> {
        if self.rest_at().is_none_or(|at| now < at) {
            return Ok(false);
        }
        self.life.mark_idle()?;
        self.life.suspend()?;
        self.spent = Duration::ZERO;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NORMAL: MemoryPressure = MemoryPressure::Normal;
    const FRAME: Duration = Duration::from_millis(16);
    const OPENING: Duration = Duration::from_millis(45);
    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Frames of `took` each until the GPU is wanted, at most `limit`.
    fn frames(
        c: &mut Compositor,
        now: &mut Instant,
        took: Duration,
        limit: usize,
    ) -> (usize, Path) {
        for frame in 0..limit {
            *now += FRAME;
            match c.choose(*now, NORMAL).unwrap() {
                Path::Memory => c.mixed_in_memory(took),
                other => return (frame, other),
            }
        }
        (limit, Path::Memory)
    }

    #[test]
    fn it_opens_once_the_cpu_has_spent_as_much() {
        let (mut c, mut now) = (Compositor::default(), Instant::now());
        let took = Duration::from_millis(5);
        assert_eq!(frames(&mut c, &mut now, took, 50), (9, Path::Open));
        // The frames meanwhile do not wait, and it does not open twice.
        assert_eq!(frames(&mut c, &mut now, took, 50), (50, Path::Memory));
        assert_eq!(c.rest_at(), None);
        c.opened(OPENING).unwrap();
        assert_eq!(c.choose(now, NORMAL).unwrap(), Path::Gpu);
        assert!(c.opened(OPENING).is_err());
    }

    #[test]
    fn a_few_frames_now_and_then_never_open_it() {
        let (mut c, mut now) = (Compositor::default(), Instant::now());
        for _ in 0..20 {
            assert_eq!(
                frames(&mut c, &mut now, Duration::from_millis(8), 5).1,
                Path::Memory
            );
            now += Duration::from_secs(3);
        }
        assert_eq!(c.state(), LifecycleState::Dormant);
    }

    fn active(now: Instant) -> Compositor {
        let mut c = Compositor::default();
        c.mixed_in_memory(OPENING);
        assert_eq!(c.choose(now, NORMAL).unwrap(), Path::Open);
        c.opened(OPENING).unwrap();
        assert_eq!(c.choose(now, NORMAL).unwrap(), Path::Gpu);
        c
    }

    #[test]
    fn it_rests_after_the_retention_and_returns_for_less() {
        let mut now = Instant::now();
        let mut c = active(now);
        let at = c.rest_at().unwrap();
        assert_eq!(at - now, Duration::from_millis(2500));
        assert!(!c.rest(at - Duration::from_millis(1)).unwrap());
        assert_eq!(c.state(), LifecycleState::Active);
        assert!(c.rest(at).unwrap());
        assert_eq!((c.state(), c.rest_at()), (LifecycleState::Suspended, None));
        assert!(!c.rest(at).unwrap(), "it rests once");
        now = at;
        let returned = frames(&mut c, &mut now, Duration::from_millis(5), 50);
        assert_eq!(returned, (2, Path::Gpu));
    }

    /// A Mac where returning costs 30 ms is not asked to do it for 10.
    #[test]
    fn it_returns_for_what_this_mac_was_seen_to_take() {
        let mut now = Instant::now();
        let mut c = active(now);
        c.mixed_on_gpu(ms(30));
        now = c.rest_at().unwrap();
        assert!(c.rest(now).unwrap());
        assert_eq!(frames(&mut c, &mut now, ms(5), 50), (6, Path::Gpu));
        c.mixed_on_gpu(ms(4));
        now = c.rest_at().unwrap();
        assert!(c.rest(now).unwrap());
        assert_eq!(frames(&mut c, &mut now, ms(5), 50), (1, Path::Gpu));
    }

    #[test]
    fn a_gpu_slower_than_the_cpu_gives_the_frames_back() {
        let mut now = Instant::now();
        let mut c = active(now);
        c.prices.memory = Some(ms(2));
        // The first frames cost more and prove nothing.
        for took in [40, 20, 20].into_iter().chain([1; 40]) {
            c.mixed_on_gpu(ms(took));
            assert_eq!(c.choose(now, NORMAL).unwrap(), Path::Gpu);
        }
        let mut c = active(now);
        c.prices.memory = Some(ms(2));
        let mut kept = 0;
        for round in 1..=3 {
            let mut drawn = 0;
            while c.choose(now, NORMAL).unwrap() == Path::Gpu {
                c.mixed_on_gpu(ms(8));
                drawn += 1;
            }
            assert_eq!(drawn, SETTLED);
            assert_eq!(c.state(), LifecycleState::Suspended);
            let (in_memory, path) = frames(&mut c, &mut now, ms(2), 200);
            assert_eq!((in_memory, path), (4 << round, Path::Gpu));
            assert!(in_memory > kept, "each try waits longer");
            kept = in_memory;
        }
    }

    #[test]
    fn pressure_shortens_the_retention_and_the_critical_one_ends_it() {
        let now = Instant::now();
        let mut c = active(now);
        assert_eq!(c.choose(now, MemoryPressure::Warning).unwrap(), Path::Gpu);
        assert_eq!(c.rest_at(), Some(now + Duration::from_millis(1500)));
        assert_eq!(
            c.choose(now, MemoryPressure::Critical).unwrap(),
            Path::Memory
        );
        assert_eq!(c.state(), LifecycleState::Suspended);
        c.mixed_in_memory(OPENING * 4);
        assert_eq!(
            c.choose(now, MemoryPressure::Critical).unwrap(),
            Path::Memory
        );
        // It comes back with the memory.
        assert_eq!(c.choose(now, NORMAL).unwrap(), Path::Gpu);

        let mut closed = Compositor::default();
        closed.mixed_in_memory(OPENING * 4);
        assert_eq!(
            closed.choose(now, MemoryPressure::Critical).unwrap(),
            Path::Memory
        );
        assert_eq!(closed.state(), LifecycleState::Dormant);
    }
}
