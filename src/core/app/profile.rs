//! Liga o escopo autorizado de uma abertura aos pontos de medição já
//! existentes. O código do convidado não fornece nomes, caminhos ou relógios.
use crate::core::contracts::telemetry::{Context, Site};
use crate::core::services::telemetry::{
    Producer,
    activation::{Binding, Ops, Stamp, Store, Target},
    session::{Capture, Limits},
};
use crate::platforms::{memory::file, private_files, process, stages};
use std::{fs::File, io, panic::Location, rc::Rc};

/// O dono da instalação mantém a raiz administrativa aberta e fornece uma
/// verificação atual, inclusive ao consumir. Uma observação anterior da
/// reserva não prova que a instalação ou a sessão ainda é a mesma.
pub(crate) fn reservations<'a>(
    root: &'a File,
    authorize: &'a dyn Fn() -> io::Result<Binding>,
) -> Store<'a> {
    Store {
        root,
        authorize,
        ops: Ops {
            open_lock: private_files::open_lock,
            read: private_files::read_object,
            publish: private_files::publish,
            remove: private_files::remove,
            lock: file::lock_exclusive,
        },
        clock: &stamp,
    }
}

fn stamp() -> io::Result<Stamp> {
    Ok(Stamp {
        boot: process::boot_session()?,
        continuous_ns: process::clock_ns(process::Clock::BootTime)? as u64,
        realtime_ns: process::clock_ns(process::Clock::Realtime)? as u64,
    })
}

/// A reserva é consumida sob lock antes de iniciar a thread de drenagem.
/// Se a criação falhar, outra abertura não deve herdar a autorização.
/// Context contém apenas correlação opaca, nunca a credencial de sessão.
pub(crate) fn begin(
    store: &Store<'_>,
    actual: Target,
    context: impl FnOnce(Binding) -> Context,
) -> io::Result<Option<Capture>> {
    let Some((mode, binding)) = store.claim(actual)? else {
        return Ok(None);
    };
    // A v2 record can carry a mode that no command reserves. Its fixed format
    // has no room for the other choices of a direct request. Discard that
    // one-shot request without starting a collector.
    if actual == Target::Next && mode == crate::core::services::telemetry::activation::Mode::Trace {
        return Err(io::ErrorKind::Unsupported.into());
    }
    start(context(binding), mode).map(Some)
}

/// Também atende o pedido explícito na própria chamada, sem escrever uma
/// reserva em disco para o mesmo processo imediatamente consumir.
pub(crate) fn start(
    context: Context,
    mode: crate::core::services::telemetry::activation::Mode,
) -> io::Result<Capture> {
    start_above(context, mode, None)
}

/// List only what lasted `minimum_ns` and what encloses it. The capture and
/// every value in the report are the same as without a minimum.
pub(crate) fn start_above(
    context: Context,
    mode: crate::core::services::telemetry::activation::Mode,
    minimum_ns: Option<u64>,
) -> io::Result<Capture> {
    let limits = Limits {
        minimum_ns,
        ..Limits::of(mode)
    };
    Capture::start(context, mode, continuous_time, limits)
}

/// O limite usa a mesma base contínua da reserva, inclusive na suspensão.
/// MAX nunca cabe na janela semiaberta. Em erro do relógio, o início recusa
/// o prazo por overflow ou o produtor ativo expira na próxima leitura.
fn continuous_time() -> u64 {
    process::clock_ns(process::Clock::BootTime).map_or(u64::MAX, |v| v as u64)
}

struct Observer(Producer<'static>);

fn site(name: &'static str, caller: &'static Location<'static>) -> Site {
    Site {
        name,
        module: module(caller.file()),
        file: caller.file(),
        line: caller.line(),
    }
}

/// O caminho do fonte sem raiz, extensão nem `mod`. É um recorte estático do
/// local de chamada, não o adaptador que o observou.
fn module(file: &'static str) -> &'static str {
    let path = file.strip_prefix("src/").unwrap_or(file);
    let path = path.strip_suffix(".rs").unwrap_or(path);
    path.strip_suffix("/mod").unwrap_or(path)
}

struct Passage(crate::core::services::telemetry::Handoff);

impl stages::routing::Carrier for Passage {
    fn arrive(self: Box<Self>) -> Rc<dyn stages::routing::Sink> {
        let thread = stages::routing::thread_identity();
        Rc::new(Observer(self.0.adopt(thread)))
    }
}

impl stages::routing::Sink for Observer {
    fn timed(
        &self,
        name: &'static str,
        caller: &'static Location<'static>,
        bytes: u64,
        work: &mut dyn FnMut(),
    ) {
        self.0.timed(site(name, caller), bytes, work)
    }
    fn mark(&self, name: &'static str, caller: &'static Location<'static>) {
        self.0.mark(site(name, caller))
    }
    fn settled(
        &self,
        name: &'static str,
        caller: &'static Location<'static>,
        bytes: u64,
        work: &mut dyn FnMut() -> Option<bool>,
    ) {
        self.0.settled(site(name, caller), bytes, work)
    }
    fn carry(&self) -> Option<Box<dyn stages::routing::Carrier>> {
        let handoff = self.0.handoff()?;
        Some(Box::new(Passage(handoff)))
    }
}

/// Um produtor por trecho autorizado nesta thread. Retirar o produtor
/// antes de finish fecha o canal normalmente. A mudança de thread exige
/// uma adesão explícita e um identificador próprio.
pub(crate) fn observe<T>(
    capture: &Capture,
    thread: u64,
    trace: u64,
    work: impl FnOnce() -> T,
) -> T {
    let observer = Observer(capture.owned_producer(thread, trace));
    stages::routing::scoped(Rc::new(observer), work)
}
#[cfg(test)]
mod reconstrucao_bridge {
    use super::*;
    use crate::core::services::telemetry::activation::Mode;

    #[test]
    fn opening_reuses_existing_stages() -> std::io::Result<()> {
        let ctx = Context {
            session: 1,
            generation: 2,
            process: 3,
            pid: 4,
        };
        let capture = Capture::start(ctx, Mode::Detailed, || 10, Limits::default())?;
        let mut calls = 0;
        let result = observe(&capture, 9, 4, || {
            stages::timed_bytes("select.signature", 73, || {
                stages::mark("quickcore.planned");
                calls += 1;
                Err::<(), _>(42)
            })
        });
        stages::mark("process.main");
        assert_eq!((result, calls), (Err(42), 1));
        let report = capture.finish()?;
        assert_eq!(report.events, 2);
        let json = String::from_utf8(report.json).unwrap();
        assert_eq!(json.matches("select.signature").count(), 1);
        assert_eq!(json.matches("quickcore.planned").count(), 1);
        assert!(json.contains("\"bytes\":\"73\""));
        assert!(json.contains("\"parent\":\"1\""));
        assert!(!json.contains("process.main"));
        Ok(())
    }
    #[test]
    fn consumption_rechecks_authority_and_uses_host_boot() -> io::Result<()> {
        use std::cell::Cell;
        use std::fs;
        use std::os::unix::fs::{DirBuilderExt, MetadataExt};
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let path = std::env::temp_dir().join(format!("profile-{:032x}", u128::from_be_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let tmp = Scratch(path);
        let root = File::open(&tmp.0)?;
        let m = root.metadata()?;
        let active = Cell::new(false);
        let authorize = || {
            Ok(Binding {
                owner: m.uid(),
                volume: (m.dev(), m.ino()),
                instance: [7; 16],
                generation: 3,
                session: active.get().then_some([4; 16]),
            })
        };
        let store = reservations(&root, &authorize);
        let ctx = Context {
            session: 1,
            generation: 3,
            process: 8,
            pid: std::process::id(),
        };
        assert!(begin(&store, Target::Next, |_| ctx)?.is_none());
        store.arm(Target::Next, Mode::Detailed)?;
        assert!(begin(&store, Target::Next, |_| ctx).is_err());
        active.set(true);
        let capture = begin(&store, Target::Next, |_| ctx)?.expect("authorized opening");
        assert!(begin(&store, Target::Next, |_| ctx)?.is_none());
        observe(&capture, 1, 1, || stages::mark("process.main"));
        let report = capture.finish()?;
        assert_eq!(report.events, 1);
        assert!(!report.expired);
        assert_eq!(store.pending()?, None);
        Ok(())
    }
}
