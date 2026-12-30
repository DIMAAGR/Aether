//! First successful dispatch of each visual launch transaction. Observations
//! carry no parcel fields and grant no authority to the worker.
use super::{FixturePrincipal, parcel::Endpoint, wire::Reader};
use crate::core::constants::units::NANOS_PER_SECOND;
use crate::{
    android::activity::{
        authority::{ATTACH_APPLICATION, FINISH_ATTACH_APPLICATION},
        bind::BIND_APPLICATION,
        transaction::SCHEDULE_TRANSACTION,
    },
    platforms::process::{Clock, clock_time},
};
use std::{fs::File, io::Write, sync::Once};

pub(super) struct Startup {
    output: Option<File>,
    sent: [Once; 4],
}

pub(super) struct Mark<'a> {
    startup: &'a Startup,
    index: usize,
    pid: u32,
    time: i64,
}

impl Startup {
    pub(super) fn new(output: Option<File>) -> Box<Self> {
        Box::new(Self {
            output,
            sent: Default::default(),
        })
    }
    pub(super) fn request(
        &self,
        from: &Endpoint,
        to: &Endpoint,
        code: u32,
        bytes: &[u8],
    ) -> Option<Mark<'_>> {
        use FixturePrincipal::{HostedActivity, SystemServer, VisualProbe};
        let (pid, index, descriptor) = match (from.principal, to.principal, code) {
            (
                VisualProbe(_),
                SystemServer | HostedActivity(_),
                ATTACH_APPLICATION | FINISH_ATTACH_APPLICATION,
            ) => (
                from.pid,
                if code == ATTACH_APPLICATION { 0 } else { 2 },
                crate::android::activity::authority::ACTIVITY_MANAGER,
            ),
            (
                SystemServer | HostedActivity(_),
                VisualProbe(_),
                BIND_APPLICATION | SCHEDULE_TRANSACTION,
            ) => (
                to.pid,
                if code == BIND_APPLICATION { 1 } else { 3 },
                crate::android::activity::bind::DESCRIPTOR,
            ),
            _ => return None,
        };
        if self.sent[index].is_completed() {
            return None;
        }
        Reader::new(bytes).interface(descriptor).ok()?;
        let (s, ns) = clock_time(Clock::UptimeRaw).ok()?;
        Some(Mark {
            startup: self,
            pid,
            index,
            time: s * NANOS_PER_SECOND as i64 + ns,
        })
    }
}

impl Mark<'_> {
    pub(super) fn commit(self) {
        self.startup.sent[self.index].call_once(|| {
            let key = ["attach", "bind", "bound", "schedule"][self.index];
            let line = format!("startup {} {key} {}\n", self.pid, self.time);
            // The adapter broker has its own stdout. The in-process broker
            // only writes to the private session file supplied by the Core.
            let _ = match self.startup.output.as_ref() {
                Some(mut file) => file.write_all(line.as_bytes()),
                None => std::io::stdout().write_all(line.as_bytes()),
            };
        });
    }
}

#[test]
fn startup_marks_only_the_first_committed_visual_dispatch() {
    use super::wire::Writer;
    use FixturePrincipal::{HostedActivity, SystemServer, VisualProbe};
    let app = crate::android::admission::AdmittedApp::all()
        .next()
        .unwrap();
    let client = Endpoint::new(47, VisualProbe(app), None);
    for authority in [SystemServer, HostedActivity(app)] {
        let owner = Endpoint::new(50, authority, None);
        let observer = Startup::new(Some(File::options().write(true).open("/dev/null").unwrap()));
        let mut w = Writer::default();
        w.interface("android.app.IApplicationThread");
        assert!(
            observer
                .request(&client, &owner, BIND_APPLICATION, &w.bytes)
                .is_none()
        );
        assert!(
            observer
                .request(&owner, &client, BIND_APPLICATION, &[])
                .is_none()
        );
        let mark = || observer.request(&owner, &client, BIND_APPLICATION, &w.bytes);
        assert_eq!(mark().unwrap().pid, 47);
        mark().unwrap().commit();
        assert!(mark().is_none());
    }
}
