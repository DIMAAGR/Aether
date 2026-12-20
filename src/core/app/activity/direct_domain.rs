//! Binder channels of an installed visual opening. Preparing a socket
//! transfers no permission to start a process or publish a service.
use super::*;
use crate::android::{
    binder::{self, FixturePrincipal as Principal, ManagerChannel},
    display::PrivateDisplay,
};
use std::sync::mpsc::Receiver;

type Participant = (UnixStream, Principal, Option<[OwnedFd; 2]>);

pub(in super::super) struct Direct {
    participants: Vec<Participant>,
    display: (usize, PrivateDisplay),
    manager: ManagerChannel,
    properties: UnixStream,
}

#[cfg_attr(not(test), expect(dead_code, reason = "G12 manager activation"))]
pub(in super::super) struct Clients {
    pub(in super::super) opening: app_worker::OpeningChannels,
    pub(in super::super) worker: UnixStream,
    pub(in super::super) allocator: UnixStream,
    pub(in super::super) ready: Receiver<()>,
    pub(in super::super) manager: Command,
}

impl Direct {
    #[cfg_attr(not(test), expect(dead_code, reason = "G12 direct broker"))]
    pub(in super::super) fn prepare(
        display: PrivateDisplay,
        logs: &Path,
    ) -> io::Result<(Self, Clients)> {
        let app = display
            .windows
            .as_ref()
            .ok_or(io::ErrorKind::PermissionDenied)?
            .app;
        if !display.active() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        let mut participants = Vec::new();
        let mut pair = |role, notification| -> io::Result<(usize, UnixStream)> {
            let (server, client) = UnixStream::pair()?;
            let index = participants.len();
            participants.push((server, role, notification));
            Ok((index, client))
        };
        let notify = fd_events::pipe(true)?;
        let reader = notify[0].try_clone()?;
        let (_, manager) = pair(Principal::ServiceManager, Some(notify))?;
        let (index, activity) = pair(Principal::HostedActivity(app), None)?;
        let (_, worker) = pair(Principal::VisualProbe(app), None)?;
        let (_, installd) = pair(Principal::Installd, None)?;
        let (_, vold) = pair(Principal::Vold, None)?;
        let (_, allocator) = pair(Principal::GraphicsAllocator, None)?;
        let (server, address) = UnixStream::pair()?;
        let (property, properties) = UnixStream::pair()?;
        let mut channel = ManagerChannel::new(server);
        let ready = channel.subscribe();
        let profile = Service::profile("servicemanager").ok_or(io::ErrorKind::InvalidInput)?;
        let mut command = Service::command(&profile, None, logs, manager)?;
        Service::manager_endpoints(&mut command, reader, address, properties);
        let confinement = app_worker::hosted_base(Path::new(env!("CARGO_MANIFEST_DIR")), logs)?;
        command
            .env(app_worker::CONFINEMENT, confinement.text())
            .stdin(Stdio::null());

        Ok((
            Self {
                participants,
                display: (index, display),
                manager: channel,
                properties: property,
            },
            Clients {
                opening: app_worker::OpeningChannels {
                    activity,
                    installd,
                    vold,
                },
                worker,
                allocator,
                manager: command,
                ready,
            },
        ))
    }

    /// # Safety
    /// This session alone owns the property files. Keep sizes fixed and
    /// export only read-only views until the scoped broker has returned.
    #[cfg_attr(not(test), expect(dead_code, reason = "G12 direct session"))]
    pub(in super::super) unsafe fn supervise(self, logs: &Path) -> io::Result<()> {
        let app = binder::hosted_visual_app(
            self.participants.iter().map(|p| p.1),
            [Principal::ServiceManager].into_iter(),
            Some(&self.display),
            false,
        )?
        .ok_or(io::ErrorKind::PermissionDenied)?;
        // SAFETY: the session owner retains the fixed-size clones through join.
        let readiness = unsafe { snapshot::visual_readiness(logs, app)? };
        let (evaluator, policy) = binder_policy::direct(logs)?;
        let result = binder::supervise(
            policy,
            self.participants,
            Some((self.manager, readiness)),
            vec![(self.properties, Principal::ServiceManager)],
            Some(self.display),
            None,
            None,
        );
        result.and(evaluator.finish(Duration::from_secs(3)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::{activity::authority::WindowReservation, display::DisplayConfiguration};
    #[test]
    fn channels_follow_the_reservation_and_cancel_without_a_manager() -> io::Result<()> {
        let app = VisualFixture::Counter.app();
        let display =
            || crate::display::private_display(DisplayConfiguration::new(1360, 768, 240)?);
        let logs = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        assert!(Direct::prepare(display()?, &logs).is_err());
        let mut panel = display()?;
        let windows = WindowReservation::reserve(app, &mut panel)?;
        let (mut domain, clients) = Direct::prepare(panel, &logs)?;
        assert_eq!(
            binder::hosted_visual_app(
                domain.participants.iter().map(|p| p.1),
                [Principal::ServiceManager].into_iter(),
                Some(&domain.display),
                false
            )?,
            Some(app)
        );
        let properties = domain
            .participants
            .iter()
            .map(|p| p.2.is_some())
            .collect::<Vec<_>>();
        assert_eq!(properties, [true, false, false, false, false, false]);
        let Clients {
            manager: command,
            ready,
            opening,
            worker,
            allocator,
        } = clients;
        let args = command
            .get_args()
            .map(|s| s.to_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            &args[..5],
            &[
                "__hosted",
                "linux-launch",
                "binder-service-manager",
                "--no-trace",
                "remote"
            ]
        );
        let descriptors = args[5..]
            .iter()
            .map(|n| n.parse::<i32>().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(descriptors.len(), 4);
        assert_eq!(args.len(), 9);
        let [manager, host, visual, install, storage, graphics] =
            domain.participants.as_mut_slice()
        else {
            panic!("unexpected topology")
        };
        assert!(matches!(manager.1, Principal::ServiceManager));
        assert!(matches!(host.1,Principal::HostedActivity(a) if a==app));
        assert!(matches!(visual.1,Principal::VisualProbe(a) if a==app));
        assert!(matches!(install.1, Principal::Installd));
        assert!(matches!(storage.1, Principal::Vold));
        assert!(matches!(graphics.1, Principal::GraphicsAllocator));
        for (mut client, server) in [
            (opening.activity, host),
            (worker, visual),
            (opening.installd, install),
            (opening.vold, storage),
            (allocator, graphics),
        ] {
            server.0.set_read_timeout(Some(Duration::from_secs(1)))?;
            client.write_all(b"x")?;
            server.0.read_exact(&mut [0])?;
        }
        drop(command);
        // Failure must precede the evaluator and every worker.
        visual_request::with_installed_code(|store, _, _| {
            // SAFETY: this private fixture has no property areas to map.
            let result = unsafe { domain.supervise(store) };
            assert!(matches!(result,Err(e) if e.kind()==io::ErrorKind::NotFound));
            assert!(!store.join("policy.stderr").exists());
            Ok(())
        })?;
        assert!(windows.configuration().is_err());
        assert!(ready.recv().is_err());
        Ok(())
    }
}
