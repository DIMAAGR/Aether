//! The size of the window of the Mac as configuration of the Activity, as r1
//! gives it to an app in a floating task: the new sizes reach the Activity, or
//! it relaunches when it does not declare them in configChanges and they cross
//! a size its resources tell apart. The process follows its last Activity.
use crate::core::constants::android::identity::SYSTEM_UID;
use super::*;
use crate::android::activity::configuration::Configuration;
use crate::android::display::process_configuration;
use crate::android::activity::configuration::LAYOUT_DIRECTION;

/// A drag of the corner gives many sizes. Only the one that stays counts.
const SETTLE: Duration = Duration::from_millis(200);

const CONFIG_DENSITY: i32 = 0x1000;
const CONFIG_ORIENTATION: i32 = 0x80;
const CONFIG_SCREEN_LAYOUT: i32 = 0x100;
const CONFIG_SCREEN_SIZE: i32 = 0x400;
const CONFIG_SMALLEST_SCREEN_SIZE: i32 = 0x800;

#[derive(Default)]
pub(super) struct Sizes {
    /// What the configuration of the Activity has, when not the display.
    pub(super) current: Option<[i32; 2]>,
    /// On screen already, and when to act on it.
    due: Option<([i32; 2], bool, Instant)>,
    pub(super) half_density: bool,
    /// The configuration that the process was last given, after the bind.
    process: Option<Configuration>,
    /// What each Activity told about its resources.
    buckets: Vec<(u64, Buckets)>,
}

/// `SizeConfigurationBuckets`: the sizes that the resources tell apart.
#[derive(Default)]
struct Buckets {
    horizontal: Vec<i32>,
    vertical: Vec<i32>,
    smallest: Vec<i32>,
    layout_size: Vec<i32>,
    long: bool,
}

impl Buckets {
    fn read(request: &mut Reader<'_>) -> io::Result<Self> {
        const MOST: i32 = 1024;
        let flags = request.i32()?;
        if flags & !0x1f != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut list = |bit: i32| -> io::Result<Vec<i32>> {
            if flags & bit == 0 {
                return Ok(Vec::new());
            }
            match request.i32()? {
                -1 => Ok(Vec::new()),
                count @ 0..=MOST => (0..count).map(|_| request.i32()).collect(),
                _ => Err(io::ErrorKind::InvalidData.into()),
            }
        };
        Ok(Self {
            horizontal: list(1)?,
            vertical: list(2)?,
            smallest: list(4)?,
            layout_size: list(8)?,
            long: flags & 0x10 != 0,
        })
    }

    /// `filterDiff`.
    fn filter(&self, mut diff: i32, old: &Configuration, new: &Configuration) -> i32 {
        use crate::core::constants::android::resources::SCREEN_SIZE_MASK as SIZE;
        use crate::core::constants::android::resources::SCREEN_LONG_MASK as LONG;
        const OTHER: i32 = 0xc0 | 0x300 | 0x1000_0000; // direction, round, compat
        let crosses = |limits: &[i32], a: i32, b: i32| {
            a != b && limits.iter().any(|limit| (a < *limit) != (b < *limit))
        };
        if !crosses(&self.horizontal, old.screen_width_dp, new.screen_width_dp)
            && !crosses(&self.vertical, old.screen_height_dp, new.screen_height_dp)
        {
            diff &= !CONFIG_SCREEN_SIZE;
        }
        if !crosses(
            &self.smallest,
            old.smallest_screen_width_dp,
            new.smallest_screen_width_dp,
        ) {
            diff &= !CONFIG_SMALLEST_SCREEN_SIZE;
        }
        let (a, b) = (old.screen_layout, new.screen_layout);
        // A smaller layout size always counts.
        let size = b & SIZE < a & SIZE || crosses(&self.layout_size, a & SIZE, b & SIZE);
        let long = self.long && a & LONG != b & LONG;
        if a & OTHER == b & OTHER && !size && !long {
            diff &= !CONFIG_SCREEN_LAYOUT;
        }
        diff
    }
}

impl Sizes {
    /// What of the size changed that the Activity has to know.
    pub(super) fn changes(&self, node: u64, old: &Configuration, new: &Configuration) -> i32 {
        let mut diff = 0;
        for (flag, changed) in [
            (CONFIG_DENSITY, old.density_dpi != new.density_dpi),
            (CONFIG_ORIENTATION, old.orientation != new.orientation),
            (
                CONFIG_SCREEN_LAYOUT,
                (old.screen_layout ^ new.screen_layout) & !LAYOUT_DIRECTION != 0,
            ),
            (
                CONFIG_SCREEN_SIZE,
                (old.screen_width_dp, old.screen_height_dp)
                    != (new.screen_width_dp, new.screen_height_dp),
            ),
            (
                CONFIG_SMALLEST_SCREEN_SIZE,
                old.smallest_screen_width_dp != new.smallest_screen_width_dp,
            ),
        ] {
            if changed {
                diff |= flag;
            }
        }
        // Buckets can only remove these three flags.
        if diff & (CONFIG_SCREEN_LAYOUT | CONFIG_SCREEN_SIZE | CONFIG_SMALLEST_SCREEN_SIZE) == 0 {
            return diff;
        }
        match self.buckets.iter().find(|(known, _)| *known == node) {
            Some((_, buckets)) => buckets.filter(diff, old, new),
            None => diff,
        }
    }

    /// The configuration of the process with this Activity on top, and whether
    /// the process does not have it yet. `bound` is the one of the bind.
    fn process(
        &mut self,
        bound: &Configuration,
        global: &Configuration,
        activity: &Configuration,
    ) -> (Configuration, bool) {
        let mut wanted = process_configuration(global, activity);
        let last = self.process.as_ref().unwrap_or(bound);
        let seq = last.seq;
        wanted.seq = seq;
        let new = wanted != *last;
        if new {
            wanted.seq = seq.saturating_add(1).max(global.seq);
            self.process = Some(wanted.clone());
        }
        (wanted, new)
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// `ActivityClientController.reportSizeConfigurations`.
    pub(super) fn size_buckets(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let node = (self.task_member(call, request)?).ok_or_else(handoff::denied)?;
        self.sizes.buckets.retain(|(known, _)| *known != node);
        if request.i32().map_err(malformed)? != 0 {
            let buckets = Buckets::read(request).map_err(malformed)?;
            self.sizes.buckets.push((node, buckets));
        }
        finish(request)
    }

    /// The compositor shows the window with another size.
    pub(super) fn window_sized(&mut self, call: &Call<'_>) -> bool {
        if call.uid != SYSTEM_UID
            || call.pid != 0
            || call.security_context != b"u:r:surfaceflinger:s0\0"
            || !call.objects.is_empty()
            || !matches!(call.parcel.len(), 12 | 16)
        {
            return false;
        }
        let mut words = call.parcel.chunks_exact(4).map(|word| {
            let word: [u8; 4] = word.try_into().unwrap_or_default();
            i32::from_le_bytes(word)
        });
        let (Some(pid), Some(width), Some(height)) = (words.next(), words.next(), words.next())
        else {
            return false;
        };
        let half = match words.next() {
            None => false,
            Some(1) => true,
            _ => return false,
        };
        if u32::try_from(pid) == Ok(self.start.pid) {
            self.sizes.due = Some(([width, height], half, Instant::now() + SETTLE));
        }
        true
    }

    /// Bring the size that stayed to the Activity on screen. Returns when to
    /// look again without another event.
    pub(super) fn apply_size(&mut self) -> Option<Instant> {
        let (size, half, due) = self.sizes.due?;
        if self.state != State::Resumed || !self.window_drawn || !self.task.deferred.is_empty() {
            return None;
        }
        if Instant::now() < due {
            return Some(due);
        }
        self.sizes.due = None;
        if let Err(Refusal::Exception(_, reason)) = self.change_size(size, half) {
            eprintln!("activity-authority: size not told: {reason}");
        }
        None
    }

    /// These items with the configuration of the process as r1 has it. The app
    /// takes one only with a later sequence, and gets that for a new one only.
    pub(super) fn with_process(&mut self, items: impl IntoIterator<Item = Item>) -> Vec<Item> {
        let items = items.into_iter();
        let mut out = Vec::with_capacity(items.size_hint().0 + 1);
        let (sizes, start) = (&mut self.sizes, &self.start);
        let bound = &start.bind.config;
        for mut item in items {
            match &mut item {
                Item::Launch(launch) => {
                    launch.config = sizes
                        .process(bound, &launch.config, &launch.override_config)
                        .0;
                }
                Item::Relaunch { global, config, .. } => {
                    **global = sizes.process(bound, global, config).0;
                }
                Item::Configuration { config, .. } => {
                    **config = sizes
                        .process(bound, config, &start.launch.override_config)
                        .0;
                }
                Item::ActivityConfiguration { config, .. } => {
                    let (process, new) = sizes.process(bound, bound, config);
                    if new {
                        out.push(Item::Configuration {
                            config: Box::new(process),
                            device_id: start.launch.device_id,
                        });
                    }
                }
                _ => {}
            }
            out.push(item);
        }
        out
    }

    pub(super) fn change_size(&mut self, size: [i32; 2], half: bool) -> Result<(), Refusal> {
        let bounds = self.start.launch.override_config.window.bounds;
        if [bounds.right, bounds.bottom] == size && self.sizes.half_density == half {
            return Ok(());
        }
        let sequence = (self.start.launch.override_config.seq)
            .checked_add(1)
            .ok_or_else(|| unanswered("configuration sequence"))?;
        // The window answers every relayout with this configuration. It must
        // know it before the client can ask again.
        self.app
            .change_size(self.window.as_ref(), self.handoff.node(), size, sequence, half)
            .map_err(|e| Refusal::Exception(EX_ILLEGAL_STATE, format!("size: {e}")))?;
        self.sizes.current = Some(size);
        self.sizes.half_density = half;
        if let Some(display) = &mut self.display {
            display.resize(size);
        }
        eprintln!("activity-authority: window size {size:?}");
        self.deliver_configuration(sequence)
    }
}
