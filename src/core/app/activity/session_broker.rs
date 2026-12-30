//! Product entry point for the fixed hosted topology. The fixture harness has
//! a broader role vocabulary and cannot authorize observation of this session.
use super::gate_trace::append;
use super::{
    layout::{Layout, Mode, PROPERTIES},
    *,
};
use crate::core::constants::environment as env_keys;
use crate::{android::suspend_blocker::Observation, linux::ActivityLaunch};

#[path = "broker_trace.rs"]
mod trace;

pub(super) fn grant_trace(command: &mut Command, enabled: bool, logs: &Path) {
    if enabled
        && command.get_envs().any(|(key, value)| {
            key == env_keys::TEST_ACTIVATION_TRACE && value == Some("1".as_ref())
        })
    {
        match gate_trace::destination(logs) {
            Ok(output) => {
                let fd = process::inherit_private_fd(command, output.into());
                command.arg(fd.to_string());
                return;
            }
            Err(error) => {
                let _ = writeln!(io::stderr(), "broker: qgk trace unavailable: {error}");
            }
        }
    }
    command.arg("-");
}

/// Entropy is needed only when an append descriptor was granted. It separates
/// relaunches even if Darwin reuses a PID within the same session journal.
fn delivery(output: File) -> Option<(File, trace::Delivery)> {
    let mut bytes = [0; 8];
    process::entropy(&mut bytes).ok()?;
    let launch = u64::from_ne_bytes(bytes);
    (launch != 0).then(|| (output, trace::Delivery::new(launch, process::pid())))
}

/// # Safety
/// Run once in the dedicated child. The parent transfers exclusive ownership
/// of the listed descriptors, including fixed-size private property areas
/// which it keeps stable until this process exits.
#[doc(hidden)]
pub unsafe fn session_broker(args: &[String]) -> io::Result<()> {
    let layout = Layout::parse(args)?;
    // SAFETY: the complete plan, including an optional output, has been
    // checked before taking ownership. No workers have started yet.
    let mut fds = unsafe { process::adopt_broker_fds(&layout.fds, layout.trace)? };
    // Parent monitoring allocates a queue and spawns a thread. Both must
    // follow exclusive adoption but precede any wait or service setup.
    process::follow_parent()?;
    let journal = if layout.trace {
        let file = File::from(fds.pop().ok_or(io::ErrorKind::InvalidInput)?);
        if !file.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        delivery(file)
    } else {
        None
    };
    let mut fds = fds.into_iter();
    let mut next = || fds.next().ok_or(io::ErrorKind::InvalidInput);
    let policy = UnixStream::from(next()?);
    let mut display = crate::display::private_display(crate::display::visual_configuration()?)?;
    if layout.mode.visual() {
        let preview = UnixStream::from(next()?);
        let input = if layout.mode == Mode::Window {
            Some(UnixStream::from(next()?))
        } else {
            None
        };
        display = display.with_preview(preview, input)?;
    }
    let artd = UnixStream::from(next()?);
    let launch = match layout.mode {
        Mode::Install => None,
        Mode::Prepare => Some(ActivityLaunch::Provision(next()?.into(), next()?.into())),
        Mode::Preview | Mode::Window => {
            Some(ActivityLaunch::Visual(next()?.into(), next()?.into()))
        }
    };
    let mut properties = Vec::with_capacity(PROPERTIES.len());
    for (_, role) in PROPERTIES {
        properties.push((UnixStream::from(next()?), role));
    }
    let readiness = (
        UnixStream::from(next()?),
        File::from(next()?),
        File::from(next()?),
    );
    let mut notify = Some([next()?, next()?]);
    let mut participants = Vec::with_capacity(layout.roles.len());
    for (_, role) in layout.roles {
        participants.push((UnixStream::from(next()?), role, notify.take()));
    }
    if fds.next().is_some() {
        return Err(io::ErrorKind::InvalidInput.into());
    }

    let observe = journal.as_ref().map(|(file, delivery)| {
        move |endpoint, sequence, event| {
            delivery.report(&mut &*file, endpoint, sequence, event, uptime_ns);
        }
    });
    // SAFETY: the supervisor owns both private regions through all joins.
    // Only SystemServer (slot 1) gets display authority, as in the plan.
    unsafe {
        crate::linux::supervise_observed_session(
            policy,
            participants,
            readiness,
            (layout.areas.into(), None, launch, true),
            properties,
            Some((1, display)),
            Some(artd),
            observe
                .as_ref()
                .map(|f| f as &(dyn Fn(usize, u64, Observation) + Sync)),
        )
    }
}
