//! Reserva transitória no armazenamento administrativo privado da instalação.
//! A composição fornece primitivas de arquivos e revalida a autoridade local.
//! O serviço nunca aceita caminhos, argumentos ou credenciais do convidado.

use std::fs::File;
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::MetadataExt;
use crate::core::contracts::profile_storage::REQUEST_NAME;

/// A expiração inclui tempo de suspensão. A segunda leitura detecta saltos
/// de relógio evidentes, sem servir como identidade de boot.
const TTL: u64 = 300_000_000_000;
const NAME: &[u8] = REQUEST_NAME.to_bytes();
const LOCK: &[u8] = b"profile.lock";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Aggregate,
    Detailed,
    Trace,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Target {
    Next,
    Session([u8; 16]),
}

/// A aplicação verifica instalação e geração, posse e pin do volume e, quando
/// aplicável, o canal da sessão. Não desserializar estes fatos da requisição.
#[derive(Clone, Copy)]
pub(crate) struct Binding {
    pub owner: u32,
    pub volume: (u64, u64),
    pub instance: [u8; 16],
    pub generation: u32,
    pub session: Option<[u8; 16]>,
}

#[derive(Clone, Copy)]
pub(crate) struct Stamp {
    /// Apenas para comparação dentro da reserva. Não identifica a sessão Android.
    pub boot: [u8; 16],
    pub continuous_ns: u64,
    pub realtime_ns: u64,
}

/// A composição liga open_lock/read_object/publish/remove de private_files a
/// lock_exclusive do host. A abertura cria uma descrição própria por chamada.
/// O bloqueio é não bloqueante e cai ao fechar o último descritor.
pub(crate) struct Ops {
    pub open_lock: fn(&File, &[u8]) -> io::Result<File>,
    pub lock: fn(BorrowedFd<'_>) -> io::Result<()>,
    pub read: fn(&File, &[u8], usize) -> io::Result<(Vec<u8>, u64)>,
    pub publish: fn(&File, &[u8], &[u8], bool) -> io::Result<u64>,
    pub remove: fn(&File, &[u8]) -> io::Result<()>,
}

/// O diretório é privado, fixado por descritor e exclusivo da geração
/// instalada, fora de data/ do convidado. O dono mantém a instalação estável
/// durante a operação e revalida os vínculos após tomar o lock. Nunca abra
/// esse diretório a partir de um caminho fornecido pelo pacote.
pub(crate) struct Store<'a> {
    pub root: &'a File,
    pub ops: Ops,
    pub authorize: &'a dyn Fn() -> io::Result<Binding>,
    pub clock: &'a dyn Fn() -> io::Result<Stamp>,
}

const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
const VERSION: u8 = 2;
const RECORD_SIZE: usize = Request::BOOT.end;

impl Binding {
    /// O manifesto admite uma instância toda zero. O perfil exige uma
    /// identidade válida antes de reservar ou sortear a sessão de abertura.
    pub(crate) fn require_installation(&self) -> io::Result<()> {
        if self.instance == [0; 16] || self.generation == 0 {
            return Err(DENIED.into());
        }
        Ok(())
    }
}

impl Target {
    pub(crate) fn require_session(self, binding: Binding) -> io::Result<()> {
        binding.require_installation()?;
        let Some(current) = binding.session.filter(|id| *id != [0; 16]) else {
            return Err(DENIED.into());
        };
        if matches!(self, Self::Session(id) if id != current) {
            return Err(DENIED.into());
        }
        Ok(())
    }
}

/// Formato v2 de largura fixa. Compara o registro canônico inteiro contra
/// os dados atuais da autoridade sem promover campos do arquivo a credenciais.
struct Request {
    target: Target,
    mode: Mode,
    issued: Stamp,
}

impl Request {
    // v2 uses a zero session for Next. The authority occupies bytes 18..58.
    // Only the request and clock fields are read back. Binding is reconstructed
    // exclusively from the owner under the lock before comparing all 90 bytes.
    const SESSION_ID: std::ops::Range<usize> = 2..18;
    const DEVICE: std::ops::Range<usize> = 22..30;
    const CONTINUOUS: std::ops::Range<usize> = 58..66;
    const REALTIME: std::ops::Range<usize> = 66..74;
    const BOOT: std::ops::Range<usize> = 74..90;

    fn encode(&self, binding: Binding) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        bytes[0] = VERSION;
        bytes[1] = match self.mode {
            Mode::Aggregate => 1,
            Mode::Detailed => 2,
            Mode::Trace => 3,
        };
        if let Target::Session(generation) = self.target {
            bytes[Self::SESSION_ID].copy_from_slice(&generation);
        }
        bytes[18..22].copy_from_slice(&binding.owner.to_le_bytes());
        bytes[Self::DEVICE].copy_from_slice(&binding.volume.0.to_le_bytes());
        bytes[30..38].copy_from_slice(&binding.volume.1.to_le_bytes());
        bytes[38..54].copy_from_slice(&binding.instance);
        bytes[54..58].copy_from_slice(&binding.generation.to_le_bytes());
        bytes[Self::CONTINUOUS].copy_from_slice(&self.issued.continuous_ns.to_le_bytes());
        bytes[Self::REALTIME].copy_from_slice(&self.issued.realtime_ns.to_le_bytes());
        bytes[Self::BOOT].copy_from_slice(&self.issued.boot);
        bytes
    }

    fn decode(bytes: &[u8], binding: Binding) -> io::Result<Self> {
        if bytes.len() != RECORD_SIZE || bytes[0] != VERSION {
            return Err(INVALID.into());
        }
        let session: [u8; 16] = bytes[Self::SESSION_ID].try_into().unwrap();
        let request = Self {
            mode: match bytes[1] {
                1 => Mode::Aggregate,
                2 => Mode::Detailed,
                3 => Mode::Trace,
                _ => return Err(INVALID.into()),
            },
            target: if session == [0; 16] {
                Target::Next
            } else {
                Target::Session(session)
            },
            issued: Stamp {
                boot: bytes[Self::BOOT].try_into().unwrap(),
                continuous_ns: u64::from_le_bytes(bytes[Self::CONTINUOUS].try_into().unwrap()),
                realtime_ns: u64::from_le_bytes(bytes[Self::REALTIME].try_into().unwrap()),
            },
        };
        if request.encode(binding) != bytes {
            return Err(DENIED.into());
        }
        Ok(request)
    }

    fn valid(&self, now: Stamp) -> bool {
        let Some(elapsed) = now.continuous_ns.checked_sub(self.issued.continuous_ns) else {
            return false;
        };
        let Some(wall) = now.realtime_ns.checked_sub(self.issued.realtime_ns) else {
            return false;
        };
        now.boot != [0; 16]
            && now.boot == self.issued.boot
            && elapsed < TTL
            && wall < TTL
            && elapsed.abs_diff(wall) <= 1_000_000_000
    }
}

impl Store<'_> {
    /// O arquivo de lock nunca é trocado ou apagado. Usar o arquivo de
    /// reserva para o lock seria incorreto porque publish troca seu inode.
    fn acquire(&self) -> io::Result<(File, Binding)> {
        let meta = self.root.metadata()?;
        if !meta.is_dir() || meta.mode() & 0o7777 != 0o700 {
            return Err(DENIED.into());
        }
        let lock = (self.ops.open_lock)(self.root, LOCK)?;
        let file = lock.metadata()?;
        if !file.is_file()
            || file.nlink() != 1
            || file.uid() != meta.uid()
            || file.mode() & 0o7777 != 0o600
        {
            return Err(DENIED.into());
        }
        (self.ops.lock)(lock.as_fd())?;
        let binding = (self.authorize)()?;
        if binding.owner != meta.uid() || binding.generation == 0 {
            return Err(DENIED.into());
        }
        Ok((lock, binding))
    }

    fn clear(&self) -> io::Result<()> {
        (self.ops.remove)(self.root, NAME)?;
        self.root.sync_all()
    }

    fn read(&self, binding: Binding) -> io::Result<Option<Request>> {
        self.read_for(binding, false)
    }

    fn read_for(&self, binding: Binding, cancelling: bool) -> io::Result<Option<Request>> {
        let bytes = match (self.ops.read)(self.root, NAME, RECORD_SIZE) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => other?.0,
        };
        let request = match Request::decode(&bytes, binding) {
            // APFS may renumber the device on a later boot. Only explicit
            // cancellation can discard that record. Recheck the entire v2
            // authority except the device and never return it for consumption.
            Err(e) if cancelling && e.kind() == DENIED && bytes.len() == RECORD_SIZE => {
                let mut previous = binding;
                previous.volume.0 = u64::from_le_bytes(bytes[Request::DEVICE].try_into().unwrap());
                let old = Request::decode(&bytes, previous)?;
                let boot = (self.clock)()?.boot;
                if boot == [0; 16] || old.issued.boot == [0; 16] || boot == old.issued.boot {
                    return Err(e);
                }
                self.clear()?;
                return Ok(None);
            }
            other => other?,
        };
        if !request.valid((self.clock)()?) {
            self.clear()?;
            return Ok(None);
        }
        Ok(Some(request))
    }

    pub(crate) fn arm(&self, target: Target, mode: Mode) -> io::Result<()> {
        let (_guard, binding) = self.acquire()?;
        // Validar aqui mantém a consulta e o cancelamento de reservas v2
        // antigas pelo mesmo dono, sem publicar uma reserva inconsumível.
        match target {
            Target::Next => binding.require_installation()?,
            Target::Session(_) => target.require_session(binding)?,
        }
        if self.read(binding)?.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let issued = (self.clock)()?;
        if issued.boot == [0; 16] {
            return Err(INVALID.into());
        }
        let bytes = Request {
            mode,
            target,
            issued,
        }
        .encode(binding);
        // publish pode falhar após rename durante a sincronização. Retirar
        // apenas o próprio registro enquanto o lock ainda exclui concorrentes.
        if let Err(error) = (self.ops.publish)(self.root, NAME, &bytes, false) {
            if error.kind() != io::ErrorKind::AlreadyExists
                && (self.ops.read)(self.root, NAME, RECORD_SIZE).is_ok_and(|v| v.0 == bytes)
            {
                self.clear()?;
            }
            return Err(error);
        }
        Ok(())
    }

    pub(crate) fn pending(&self) -> io::Result<Option<Mode>> {
        let (_guard, binding) = self.acquire()?;
        Ok(self.read(binding)?.map(|request| request.mode))
    }

    pub(crate) fn consume(&self, actual: Target) -> io::Result<Option<Mode>> {
        Ok(self.claim(actual)?.map(|(mode, _)| mode))
    }

    /// Pass on the binding inspected under this lock. A separate read before
    /// or after consumption could charge an opening to the wrong generation.
    pub(crate) fn claim(&self, actual: Target) -> io::Result<Option<(Mode, Binding)>> {
        let (_guard, binding) = self.acquire()?;
        let Some(request) = self.read(binding)? else {
            return Ok(None);
        };
        if request.target != actual {
            return Ok(None);
        }
        actual.require_session(binding)?;
        // Ponto de consumo. Nunca repor após remoção, nem em falha de sync.
        self.clear()?;
        Ok(Some((request.mode, binding)))
    }

    pub(crate) fn cancel(&self) -> io::Result<()> {
        let (_guard, binding) = self.acquire()?;
        if self.read_for(binding, true)?.is_some() {
            self.clear()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod reconstrucao_activation {
    use super::*;
    use crate::platforms::{memory::file, private_files, process};
    use std::cell::Cell;
    use std::fs;
    use std::os::unix::fs::{DirBuilderExt, symlink};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    const SESSION: [u8; 16] = [5; 16];

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> io::Result<Self> {
            let mut random = [0; 16];
            process::entropy(&mut random)?;
            let path =
                std::env::temp_dir().join(format!("p245-{:032x}", u128::from_be_bytes(random)));
            fs::DirBuilder::new().mode(0o700).create(&path)?;
            Ok(Self(path))
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn binding(root: &File) -> Binding {
        let m = root.metadata().unwrap();
        Binding {
            owner: m.uid(),
            volume: (m.dev(), m.ino()),
            instance: [9; 16],
            generation: 3,
            session: Some(SESSION),
        }
    }

    fn store<'a>(root: &'a File, authorize: &'a dyn Fn() -> io::Result<Binding>) -> Store<'a> {
        Store {
            root,
            authorize,
            clock: &|| {
                Ok(Stamp {
                    boot: [1; 16],
                    continuous_ns: 10,
                    realtime_ns: 50,
                })
            },
            ops: Ops {
                open_lock: private_files::open_lock,
                lock: file::lock_exclusive,
                read: private_files::read_object,
                publish: private_files::publish,
                remove: private_files::remove,
            },
        }
    }

    #[test]
    fn single_consumer() -> io::Result<()> {
        use std::io::{Read, Write};
        const CHILD: &str = "AETHER_P245_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let mut path = String::new();
            std::io::stdin().read_to_string(&mut path)?;
            let root = File::open(path)?;
            match store(&root, &|| Ok(binding(&root))).consume(Target::Next) {
                Ok(Some(Mode::Trace)) => println!("acquired-profile"),
                Ok(None) => (),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                other => panic!("unexpected claim: {other:?}"),
            }
            return Ok(());
        }

        let fixture = Fixture::new()?;
        let root = File::open(&fixture.0)?;
        let auth = || Ok(binding(&root));
        let service = store(&root, &auth);
        service.arm(Target::Next, Mode::Trace)?;
        let spawn = || {
            Command::new(std::env::current_exe()?)
                .args([
                    concat!(module_path!(), "::single_consumer")
                        .split_once("::")
                        .unwrap()
                        .1,
                    "--exact",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
        };
        let mut children = [spawn()?, spawn()?];
        for child in &mut children {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(fixture.0.as_os_str().as_encoded_bytes())?;
        }
        let mut wins = 0;
        for child in children {
            let output = child.wait_with_output()?;
            assert!(output.status.success());
            let text = String::from_utf8(output.stdout).unwrap();
            assert!(text.contains("1 passed; 0 failed; 0 ignored"));
            wins += text.matches("acquired-profile").count();
        }
        assert_eq!(wins, 1);
        assert_eq!(service.consume(Target::Next)?, None);
        Ok(())
    }

    #[test]
    fn scope_and_expiry() -> io::Result<()> {
        let fixture = Fixture::new()?;
        let root = File::open(&fixture.0)?;
        let original = binding(&root);
        let current = Cell::new(original);
        let auth = || Ok(current.get());
        let mut service = store(&root, &auth);
        let session = Target::Session(SESSION);
        service.arm(session, Mode::Detailed)?;
        assert!(service.arm(Target::Next, Mode::Trace).is_err());
        assert_eq!(service.consume(Target::Next)?, None);
        for other in [
            Binding {
                generation: 4,
                ..original
            },
            Binding {
                instance: [1; 16],
                ..original
            },
            Binding {
                volume: (42, 73),
                ..original
            },
            Binding {
                session: Some([6; 16]),
                ..original
            },
            Binding {
                owner: original.owner + 1,
                ..original
            },
        ] {
            current.set(other);
            assert!(service.consume(session).is_err());
        }
        current.set(original);
        assert_eq!(service.consume(session)?, Some(Mode::Detailed));
        service.arm(Target::Next, Mode::Aggregate)?;
        service.clock = &|| {
            Ok(Stamp {
                boot: [1; 16],
                continuous_ns: 10 + TTL,
                realtime_ns: 50 + TTL,
            })
        };
        assert_eq!(service.consume(Target::Next)?, None);
        assert_eq!(service.pending()?, None);
        service.arm(Target::Next, Mode::Trace)?;
        service.cancel()?;
        assert_eq!(service.pending()?, None);
        Ok(())
    }

    #[test]
    fn observer_cannot_claim_next() -> io::Result<()> {
        let fixture = Fixture::new()?;
        let root = File::open(&fixture.0)?;
        let active = binding(&root);
        let current = Cell::new(Binding {
            session: None,
            ..active
        });
        let auth = || Ok(current.get());
        let service = store(&root, &auth);
        service.arm(Target::Next, Mode::Aggregate)?;
        assert!(service.consume(Target::Next).is_err());
        current.set(Binding {
            session: Some([0; 16]),
            ..active
        });
        assert!(service.consume(Target::Next).is_err());
        current.set(active);
        assert_eq!(service.consume(Target::Next)?, Some(Mode::Aggregate));
        Ok(())
    }

    #[test]
    fn rejects_invalid_storage() -> io::Result<()> {
        let fixture = Fixture::new()?;
        let root = File::open(&fixture.0)?;
        let auth = || Ok(binding(&root));
        let mut service = store(&root, &auth);
        private_files::publish(&root, NAME, b"unknown-version", false)?;
        assert!(service.consume(Target::Next).is_err());
        private_files::remove(&root, NAME)?;
        symlink("missing", fixture.0.join("profile.once"))?;
        assert!(service.consume(Target::Next).is_err());
        private_files::remove(&root, NAME)?;
        service.ops.publish = |_, _, _, _| Err(io::ErrorKind::StorageFull.into());
        assert!(service.arm(Target::Next, Mode::Trace).is_err());
        assert_eq!(service.pending()?, None);
        service.ops.publish = private_files::publish;
        service.arm(Target::Next, Mode::Trace)?;
        service.ops.remove = |dir, name| {
            private_files::remove(dir, name)?;
            Err(io::ErrorKind::Other.into())
        };
        assert!(service.consume(Target::Next).is_err());
        assert_eq!(service.pending()?, None);
        Ok(())
    }

    #[test]
    fn expires_across_boot() -> io::Result<()> {
        let fixture = Fixture::new()?;
        let root = File::open(&fixture.0)?;
        let auth = || Ok(binding(&root));
        let mut service = store(&root, &auth);
        let initial = (service.clock)()?;
        let boot = Cell::new([2; 16]);
        let now = || {
            Ok(Stamp {
                boot: boot.get(),
                ..initial
            })
        };
        service.clock = &now;
        service.arm(Target::Next, Mode::Trace)?;
        assert_eq!(service.pending()?, Some(Mode::Trace));
        // Both clocks agree. Only the host boot distinguishes the two opens.
        boot.set([3; 16]);
        assert_eq!(service.consume(Target::Next)?, None);
        assert_eq!(service.pending()?, None);
        service.arm(Target::Next, Mode::Aggregate)?;
        assert_eq!(service.consume(Target::Next)?, Some(Mode::Aggregate));
        boot.set([0; 16]);
        assert!(service.arm(Target::Next, Mode::Trace).is_err());
        Ok(())
    }
}
