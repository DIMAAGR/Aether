//! Captura explícita de uma abertura instalada. Nenhum pedido persistente é
//! necessário quando operador e consumidor já estão na mesma chamada.
use super::*;
use crate::core::app::profile;
use crate::core::contracts::telemetry::Context;
use crate::core::services::telemetry::activation::Binding;
use crate::core::services::telemetry::activation::Target;
use std::cell::Cell;

pub use crate::core::services::telemetry::activation::Mode as ProfileMode;

pub(super) struct Ticket {
    mode: ProfileMode,
    report: Cell<Option<Vec<u8>>>,
}

impl Ticket {
    fn capture<T>(
        &self,
        binding: Binding,
        generation: [u8; 16],
        correlation: u64,
        work: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<T> {
        Target::Session(generation).require_session(binding)?;
        let capture = profile::start(context(binding, correlation), self.mode)?;
        let (result, report) = measure(capture, work);
        let value = result?;
        self.report.set(Some(report?));
        Ok(value)
    }
}

pub(super) fn context(binding: Binding, correlation: u64) -> Context {
    Context {
        session: correlation,
        generation: binding.generation.into(),
        process: 1,
        pid: std::process::id(),
    }
}

/// Drain exactly once even on an application error. An explicit CLI request
/// needs both results. An automatic capture must never retry the application.
pub(super) fn measure<T>(
    capture: crate::core::services::telemetry::session::Capture,
    work: impl FnOnce() -> io::Result<T>,
) -> (io::Result<T>, io::Result<Vec<u8>>) {
    let result = profile::observe(&capture, 1, 1, || timed("launch.admitted", work));
    (result, capture.finish().map(|report| report.json))
}

/// O pedido direto pertence a esta chamada. O launcher normal continua
/// responsável pela seleção, autorização e posse exclusiva do volume.
/// O resultado é o estado da abertura e o relatório JSON do processo local.
pub fn launch_profiled(
    target: &str,
    regime: Regime,
    mode: ProfileMode,
) -> io::Result<(bool, Vec<u8>)> {
    if mode == ProfileMode::Trace {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let ticket = Ticket {
        mode,
        report: Cell::new(None),
    };
    let status = launch_request(
        target,
        Environment::Installed,
        Mode::Consumer,
        Window::Interactive(0),
        LaunchLogs::Off,
        regime,
        Some(&ticket),
    )?;
    let json = ticket.report.take().ok_or(io::ErrorKind::NotFound)?;
    Ok((status, json))
}

impl Ticket {
    /// A pasta de runtime é protegida pela reserva, a instalação por Held
    /// e o volume pelo lease. Compare os descritores na transição entre as
    /// três origens, sem reler o APK que o catálogo acabou de verificar.
    pub(super) fn admitted<T>(
        &self,
        room: &Room,
        entry: catalog::Entry,
        container: &File,
        launch: impl FnOnce([u8; 16]) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut binding = installation(room, entry, container)?;
        let (generation, correlation) = session()?;
        binding.session = Some(generation);
        self.capture(binding, generation, correlation, || launch(generation))
    }
}

/// Keep identity checks shared by the direct ticket and the reservation.
/// The caller owns the container, runtime and volume guards throughout.
pub(super) fn installation(
    room: &Room,
    entry: catalog::Entry,
    container: &File,
) -> io::Result<Binding> {
    let denied = io::ErrorKind::PermissionDenied;
    let runtime = private_files::open_directory(container, b"runtime")?;
    let pinned = room.reservation.0.metadata()?;
    let volume = room.lease.root.metadata()?;
    if !private_files::same_directory(&runtime.metadata()?, &pinned)
        || pinned.uid() != volume.uid()
        || container.metadata()?.uid() != volume.uid()
    {
        return Err(denied.into());
    }
    let receipt = container::checked_receipt(container, entry.app)?;
    let details = receipt.details.ok_or(denied)?;
    let instance = u128::from_str_radix(&details.instance, 16)
        .map_err(|_| denied)?
        .to_be_bytes();
    let binding = Binding {
        owner: volume.uid(),
        volume: (volume.dev(), volume.ino()),
        instance,
        generation: details.generation,
        session: None,
    };
    binding.require_installation()?;
    Ok(binding)
}

pub(super) fn session() -> io::Result<([u8; 16], u64)> {
    // One draw, disjoint bytes. The private control generation is never
    // exported, even in the detailed report.
    let mut random = [0; 24];
    process::entropy(&mut random)?;
    let generation = random[..16].try_into().unwrap();
    let correlation = u64::from_ne_bytes(random[16..].try_into().unwrap());
    Ok((generation, correlation))
}

#[cfg(test)]
mod reconstrucao_opening {
    use super::*;

    #[test]
    fn direct_capture_demands_the_admitted_session() -> io::Result<()> {
        let ticket = Ticket {
            mode: ProfileMode::Detailed,
            report: Cell::new(None),
        };
        let token = [9; 16];
        let binding = Binding {
            owner: 501,
            volume: (1, 2),
            instance: [7; 16],
            generation: 3,
            session: Some(token),
        };
        let mut calls = 0;
        for wrong in [
            Binding {
                session: None,
                ..binding
            },
            Binding {
                session: Some([1; 16]),
                ..binding
            },
            Binding {
                instance: [0; 16],
                ..binding
            },
            Binding {
                generation: 0,
                ..binding
            },
        ] {
            assert!(
                ticket
                    .capture(wrong, token, 31, || {
                        calls += 1;
                        Ok(())
                    })
                    .is_err()
            );
            assert!(ticket.report.take().is_none());
        }
        let value = ticket.capture(binding, token, 31, || {
            calls += 1;
            stages::mark("quickcore.planned");
            Ok(17)
        })?;
        assert_eq!((value, calls), (17, 1));
        let json = String::from_utf8(ticket.report.take().unwrap()).unwrap();
        assert_eq!(json.matches("quickcore.planned").count(), 1);
        assert_eq!(json.matches("launch.admitted").count(), 1);
        assert!(!json.contains("09090909090909090909090909090909"));
        Ok(())
    }
}
