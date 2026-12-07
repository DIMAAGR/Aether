//! ABI Linux AArch64 da thread inicial do processo de prova.
//! Números Linux só são interpretados aqui. O backend fornece os efeitos no host.
use crate::platforms::process;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

mod descriptors;
mod memory;
mod procfs;
mod runtime;
mod signals;
mod sockets;
mod streams;
mod threads;
use crate::platforms::memory::copy;
use descriptors::Descriptors;
pub use threads::run as run_thread;

pub use memory::PAGE_SIZE;
use memory::{AddressSpace, MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL};
pub(crate) use memory::{ImagePage, ImagePurpose};

const SET_TID_ADDRESS: u64 = 96;
/// # Safety
/// O dono mantém cada página válida e exclusiva pelo restante da sessão
/// descartável. O controle de proteção dessas páginas passa a AddressSpace.
pub(crate) unsafe fn publish_image(pages: Vec<ImagePage>, sp: usize) -> Result<(), Pending> {
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    space.publish_image(pages)?;
    space.set_initial_sp(sp)
}

const GETPID: u64 = 172;
const GUEST_UID: u32 = 2000;
const GETTID: u64 = 178;

/// Syscall fora do contrato atendido. O worker para sem executá-la.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending(pub &'static str);

impl std::fmt::Display for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Pending {}

// Um espaço de endereços por processo convidado; o worker tem uma thread.
static SPACE: Mutex<AddressSpace> = Mutex::new(AddressSpace::new());
static FILES: Mutex<Descriptors> = Mutex::new(Descriptors::new());
static TRACE: AtomicBool = AtomicBool::new(false);
static BOOTSTRAP_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub(crate) fn start_bootstrap_timer() {
    let _ = BOOTSTRAP_START.set(std::time::Instant::now());
}

pub(crate) fn set_trace(trace: bool) {
    TRACE.store(trace, Ordering::Relaxed);
}

fn trace_enabled() -> bool {
    TRACE.load(Ordering::Relaxed)
}

pub(crate) fn inherit_streams() -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .inherit_streams()
}

pub(crate) fn prepare_signals() {
    signals::worker();
}

pub(crate) fn set_guest_name(path: &str) {
    runtime::set_name(path.rsplit('/').next().unwrap_or(path).as_bytes());
}

pub(crate) fn set_guest_cwd(path: &str) -> Result<(), Pending> {
    runtime::set_cwd(path)
}

pub(crate) fn check_art_address_space() {
    SPACE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .check_art_address_space();
}

/// Publica as duas rotinas ARM64 próprias da prova diferencial de sinais.
///
/// # Safety
/// Exige um filho descartável dedicado à fixture, com as faixas RX
/// já verificadas e vivas até a saída. Nenhuma delas pode pertencer a outro
/// código que pudesse ser interrompido com o handler convidado instalado.
#[doc(hidden)]
pub unsafe fn signal_fixture(code: [std::ops::Range<usize>; 2]) -> Result<(), Pending> {
    signals::worker();
    crate::platforms::thread_pointer::reset_x18();
    for range in code {
        signals::add_code(range)?;
    }
    Ok(())
}

/// Publica um arquivo ou diretório já aberto sob um caminho explícito do convidado.
/// O compositor usa esta interface para fornecer recursos de uma sessão.
pub fn publish_readonly_file(path: &[u8], file: std::fs::File) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish(path, file)
}

/// Publica um alias interno. O alvo precisa existir no namespace convidado.
pub fn publish_file_alias(path: &[u8], target: &[u8]) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .alias(path, target)
}

/// Associa a visão do filesystem convidado a um recurso publicado.
pub fn publish_filesystem(path: &[u8], stat: [u8; 120]) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_filesystem(path, stat)
}

/// Publica o deslocamento em páginas do PT_GNU_RELRO de um ELF identificado.
pub fn publish_file_relro(path: &[u8], span: std::ops::Range<u64>) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_relro(path, span)
}

fn with_path(
    at: usize,
    dir: i32,
    use_path: impl FnOnce(&[u8]) -> Result<i64, Pending>,
) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut name = Vec::new();
    // PATH_MAX do Linux. Cada bloco fica em uma única página e a leitura
    // termina no primeiro NUL, inclusive no último byte de uma página.
    while name.len() < 4096 {
        let Some(next) = at.checked_add(name.len()) else {
            return Ok(-14);
        };
        let len = (PAGE_SIZE - next % PAGE_SIZE).min(4096 - name.len());
        let mut block = [0u8; 4096];
        let block = &mut block[..len];
        if !space.accessible(next, len, false)? || !copy::read(next, block) {
            return Ok(-14);
        }
        if let Some(n) = block.iter().position(|&b| b == 0) {
            name.extend_from_slice(&block[..n]);
            if !name.is_empty() && name.first() != Some(&b'/') && dir != -100 {
                return Err(Pending(
                    "caminho relativo a descritor de diretório fora do perfil",
                ));
            }
            drop(space);
            return use_path(&name);
        }
        name.extend_from_slice(block);
    }
    Ok(-36)
}

fn openat(args: [u64; 6]) -> Result<i64, Pending> {
    with_path(args[1] as usize, args[0] as i32, |name| {
        let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        match procfs::Node::at(name) {
            Some(node) => files.open_proc(node, args[2] as u32),
            None => files.open(name, args[2] as u32),
        }
    })
}

fn faccessat(args: [u64; 6]) -> Result<i64, Pending> {
    let mode = args[2] as u32;
    if mode & !7 != 0 {
        return Ok(-22);
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        // O dispositivo virtual corresponde ao gerador que atende getrandom.
        let exists = name == b"/dev/urandom"
            || procfs::Node::at(name).is_some()
            || FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .has_path(name);
        if !exists {
            return Ok(-2);
        }
        Ok(if mode & 3 == 0 { 0 } else { -13 })
    })
}

fn getrandom(args: [u64; 6]) -> Result<i64, Pending> {
    let [at, len, flags, ..] = args;
    if flags & !7 != 0 || flags & 6 == 6 {
        return Ok(-22);
    }
    if flags & !1 != 0 || len > 256 {
        return Err(Pending("getrandom fora do perfil"));
    }
    if len == 0 {
        return Ok(0);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let at = at as usize;
    let mut bytes = [0u8; 256];
    let bytes = &mut bytes[..len as usize];
    if !space.accessible(at, bytes.len(), true)? {
        return Ok(-14);
    }
    process::entropy(bytes).map_err(|_| Pending("entropia do host indisponível"))?;
    // SAFETY: faixa RW do convidado, mantida pelo lock durante a cópia.
    if !unsafe { copy::write(at, bytes) } {
        return Ok(-14);
    }
    Ok(len as i64)
}

fn scheduler(tid: i32) -> Result<i64, Pending> {
    if tid < 0 {
        return Ok(-22);
    }
    if tid != 0 && i64::from(tid) != threads::tid()? {
        return Err(Pending("sched_getscheduler para outra thread"));
    }
    Ok(
        match process::scheduling().map_err(|_| Pending("classe de escalonamento indisponível"))? {
            process::Scheduling::Other => 0,
            process::Scheduling::Fifo => 1,
            process::Scheduling::RoundRobin => 2,
        },
    )
}

fn affinity(args: [u64; 6]) -> Result<i64, Pending> {
    let [tid, size, address, ..] = args;
    if tid as i32 != 0 && i64::from(tid as i32) != threads::tid()? {
        return Err(Pending("afinidade de outra thread fora do perfil"));
    }
    let cpus = std::thread::available_parallelism()
        .map_err(|_| Pending("CPUs do hospedeiro indisponíveis"))?
        .get();
    let length = cpus.div_ceil(64) * 8;
    if size < length as u64 || size % 8 != 0 {
        return Ok(-22);
    }
    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, length, true)? {
        return Ok(-14);
    }
    let mut mask = vec![0; length];
    for cpu in 0..cpus {
        mask[cpu / 8] |= 1 << (cpu % 8);
    }
    // SAFETY: buffer RW do convidado, protegido pelo lock.
    Ok(if unsafe { copy::write(address, &mask) } {
        length as i64
    } else {
        -14
    })
}

fn clock_gettime(args: [u64; 6]) -> Result<i64, Pending> {
    let [clock, address, ..] = args;
    let source = match clock {
        0 => process::Clock::Realtime,
        1 | 6 => process::Clock::Monotonic,
        2 => process::Clock::ProcessCpuTime,
        3 => process::Clock::ThreadCpuTime,
        7 => process::Clock::BootTime,
        _ => return Err(Pending("clock_gettime fora dos relógios do perfil")),
    };
    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, 16, true)? {
        return Ok(-14);
    }
    let (seconds, nanos) =
        process::clock_time(source).map_err(|_| Pending("relógio Darwin indisponível"))?;
    let nanos = if clock == 6 {
        nanos / 1_000_000 * 1_000_000
    } else {
        nanos
    };
    let mut data = [0; 16];
    data[..8].copy_from_slice(&seconds.to_le_bytes());
    data[8..].copy_from_slice(&nanos.to_le_bytes());
    // SAFETY: o intervalo de saída é válido e gravável sob o lock.
    Ok(if unsafe { copy::write(address, &data) } {
        0
    } else {
        -14
    })
}

fn gettimeofday(args: [u64; 6]) -> Result<i64, Pending> {
    let [address, timezone, ..] = args;
    if timezone != 0 {
        return Err(Pending("gettimeofday com timezone fora do perfil"));
    }
    if address == 0 {
        return Ok(0);
    }
    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, 16, true)? {
        return Ok(-14);
    }
    let (seconds, nanos) = process::clock_time(process::Clock::Realtime)
        .map_err(|_| Pending("relógio de tempo real Darwin indisponível"))?;
    let mut data = [0; 16];
    data[..8].copy_from_slice(&seconds.to_le_bytes());
    data[8..].copy_from_slice(&(nanos / 1000).to_le_bytes());
    // SAFETY: a faixa de saída permanece gravável no espaço convidado sob o lock.
    Ok(if unsafe { copy::write(address, &data) } {
        0
    } else {
        -14
    })
}

fn fstat(fd: i32, address: usize) -> Result<i64, Pending> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(node) = files.proc_node(fd) {
        drop(files);
        return write_stat_bytes(&node.metadata(), address);
    }
    let file = files.resolve(fd);
    drop(files);
    let Some(file) = file else { return Ok(-9) };
    write_stat(&file, address)
}

fn fstatfs(fd: i32, address: usize) -> Result<i64, Pending> {
    let info = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filesystem(fd)?;
    let Some(info) = info else { return Ok(-9) };
    write_filesystem(address, &info)
}

fn statfs(path: usize, address: usize) -> Result<i64, Pending> {
    with_path(path, -100, |name| {
        let info = FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .filesystem_by_path(name)?;
        let Some(info) = info else { return Ok(-2) };
        write_filesystem(address, &info)
    })
}

fn write_filesystem(address: usize, info: &[u8; 120]) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, info.len(), true)? {
        return Ok(-14);
    }
    // SAFETY: buffer do convidado validado e mantido pelo lock.
    Ok(if unsafe { copy::write(address, info) } {
        0
    } else {
        -14
    })
}

fn fstatat(args: [u64; 6]) -> Result<i64, Pending> {
    let flags = args[3] as u32;
    if flags & !(0x100 | 0x1000) != 0 {
        return Ok(-22);
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        if name.is_empty() && flags & 0x1000 != 0 {
            return fstat(args[0] as i32, args[2] as usize);
        }
        if let Some(node) = procfs::Node::at(name) {
            return write_stat_bytes(&node.metadata(), args[2] as usize);
        }
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if flags & 0x100 != 0 && files.link(name).is_some() {
            return Err(Pending("metadados do próprio link fora do perfil"));
        }
        let file = files.by_path(name);
        drop(files);
        let Some(file) = file else { return Ok(-2) };
        write_stat(&file, args[2] as usize)
    })
}

fn readlinkat(args: [u64; 6]) -> Result<i64, Pending> {
    let len = args[3] as i32;
    if len <= 0 {
        return Ok(-22);
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let Some(link) = files.link(name) else {
            return Ok(
                if files.has_path(name) || procfs::Node::at(name).is_some() {
                    -22
                } else {
                    -2
                },
            );
        };
        let link = link[..link.len().min(len as usize)].to_vec();
        drop(files);
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(args[2] as usize, link.len(), true)? {
            return Ok(-14);
        }
        // SAFETY: buffer de dados RW publicado, mantido pelo lock durante a cópia.
        Ok(if unsafe { copy::write(args[2] as usize, &link) } {
            link.len() as i64
        } else {
            -14
        })
    })
}

fn write_stat(file: &std::fs::File, address: usize) -> Result<i64, Pending> {
    use std::os::unix::fs::MetadataExt;
    let stat = file
        .metadata()
        .map_err(|_| Pending("metadados do arquivo indisponíveis"))?;
    let mut result = [0u8; 128];
    // ABI asm-generic stat de 64 bits. Campos e padding são serializados
    // explicitamente. A identidade vem do mesmo arquivo aberto usado em mmap.
    for (offset, value) in [
        (0, stat.dev()),
        (8, stat.ino()),
        (32, stat.rdev()),
        (48, stat.size()),
        (64, stat.blocks()),
        (72, stat.atime() as u64),
        (80, stat.atime_nsec() as u64),
        (88, stat.mtime() as u64),
        (96, stat.mtime_nsec() as u64),
        (104, stat.ctime() as u64),
        (112, stat.ctime_nsec() as u64),
    ] {
        result[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    for (offset, value) in [
        (
            16,
            if stat.is_dir() {
                0o40555u32
            } else {
                0o100444u32
            },
        ),
        (20, stat.nlink() as u32),
        (24, stat.uid()),
        (28, stat.gid()),
        (56, stat.blksize() as u32),
    ] {
        result[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    write_stat_bytes(&result, address)
}

fn write_stat_bytes(result: &[u8; 128], address: usize) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, result.len(), true)? {
        return Ok(-14);
    }
    // SAFETY: o destino é uma faixa RW do convidado e permanece mapeado
    // sob o lock até a conclusão da cópia Mach.
    Ok(if unsafe { copy::write(address, result) } {
        0
    } else {
        -14
    })
}

fn available(fd: i32, address: usize) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let value = match files.available(fd)? {
        Ok(value) => value.to_le_bytes(),
        Err(errno) => return Ok(errno),
    };
    if !space.accessible(address, value.len(), true)? {
        return Ok(-14);
    }
    // SAFETY: escrita na faixa RW de quatro bytes enquanto SPACE mantém a posse.
    Ok(if unsafe { copy::write(address, &value) } {
        0
    } else {
        -14
    })
}

fn read(args: [u64; 6], positional: bool) -> Result<i64, Pending> {
    let [fd, at, len, offset, ..] = args;
    if positional && (offset as i64) < 0 {
        return Ok(-22);
    }
    if len > 1024 * 1024 {
        return Err(Pending("leitura acima do limite do perfil"));
    }
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if !files.readable(fd as i32) {
        return Ok(-9);
    }
    if len == 0 {
        return Ok(0);
    }
    if !space.accessible(at as usize, len as usize, true)? {
        return Ok(-14);
    }
    files.materialize(fd as i32, |node| node.render(&mut space))?;
    let mut bytes = vec![0; len as usize];
    files.read(
        fd as i32,
        &mut bytes,
        positional.then_some(offset),
        |bytes| {
            // SAFETY: somente páginas RW publicadas para dados do convidado.
            // O lock impede desmapeamento durante a cópia.
            unsafe { copy::write(at as usize, bytes) }
        },
    )
}

/// Executa a syscall Linux `number` com os argumentos x0..x5 e devolve o valor
/// de x0 visto pelo convidado: resultado ou `-errno`.
pub fn syscall(number: u64, args: [u64; 6]) -> Result<i64, Pending> {
    let memory = |op: fn(&mut AddressSpace, [u64; 6]) -> Result<i64, Pending>| {
        let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        op(&mut space, args)
    };
    match number {
        SET_TID_ADDRESS => threads::set_tid_address(args[0] as usize),
        GETPID => Ok(i64::from(process::pid())),
        GETTID => threads::tid(),
        29 if args[1] == 0x541b => available(args[0] as i32, args[2] as usize), // FIONREAD
        17 => runtime::getcwd(args[0] as usize, args[1]),
        98 => threads::futex(args),
        113 => clock_gettime(args),
        131 => signals::tgkill(args),
        132 => signals::sigaltstack(args),
        134 => signals::sigaction(args),
        135 => signals::sigprocmask(args),
        137 => signals::sigtimedwait(args),
        141 if args[0] == 0 && (args[1] == 0 || args[1] as i64 == threads::tid()?) => {
            let nice = process::process_nice()
                .map_err(|_| Pending("prioridade do worker indisponível"))?;
            Ok(i64::from(20 - nice.clamp(-20, 19)))
        }
        140 if args[0] == 0 && (args[1] == 0 || args[1] as i64 == threads::tid()?) => {
            // Darwin nice tem escopo de processo. Não mudamos a prioridade das
            // outras threads para atender ao pedido Linux de uma única thread.
            Ok(-13)
        }

        120 => scheduler(args[0] as i32),
        123 => affinity(args),
        124 => {
            std::thread::yield_now();
            Ok(0)
        }
        278 => getrandom(args),
        25 => {
            let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            let fd = args[0] as i32;
            let cmd = args[1] as u32;
            if cmd == 2 {
                Ok(files.set_fd_flags(fd, args[2]))
            } else {
                files.fcntl(fd, cmd)
            }
        }
        44 => fstatfs(args[0] as i32, args[1] as usize),
        43 => statfs(args[0] as usize, args[1] as usize),
        48 => faccessat(args),
        56 => openat(args),
        57 => Ok(FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .close(args[0] as i32)),
        64 | 66 => streams::write(args, number == 66),
        62 => FILES.lock().unwrap_or_else(|e| e.into_inner()).seek(
            args[0] as i32,
            args[1] as i64,
            args[2] as u32,
        ),
        63 | 67 => read(args, number == 67),
        78 => readlinkat(args),
        79 => fstatat(args),
        80 => fstat(args[0] as i32, args[1] as usize),
        MMAP => {
            let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            space.map(args, |fd| {
                FILES
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .mapping_file(fd)
            })
        }
        MPROTECT => memory(AddressSpace::mprotect),
        MUNMAP => memory(AddressSpace::munmap),
        MREMAP => memory(AddressSpace::mremap),
        233 => memory(AddressSpace::madvise),
        227 => memory(AddressSpace::msync_probe),
        // PR_GET_DUMPABLE: o perfil de prova não executa imagens set-ID.
        // Esta é a disposição Linux inicial, independente de core dumps Darwin.
        PRCTL if args[0] == 3 => Ok(1),
        // Nenhum PR_SET_NO_NEW_PRIVS foi aplicado nesta sessão descartável.
        // O perfil limita a execução pelo Gate In e não implementa execve.
        PRCTL if args[0] == 39 => Ok(0),
        PRCTL if matches!(args[0], 15 | 16) => runtime::thread_name(args),
        PRCTL if args[0] == 54 => Ok(-22), // PAC do Linux não é disponibilizado ao convidado.
        PRCTL if args[0] == 56 => Ok(0),   // Tagged addresses estão desativados.
        160 => runtime::uname(args[0] as usize),
        163 => runtime::getrlimit(args[0], args[1] as usize),
        282 => Ok(-38), // O backend não fornece userfaultfd.
        // O perfil não aceita endereços etiquetados cruzando a fronteira.
        PRCTL if args[0] == 55 => Ok(-22),
        169 => gettimeofday(args),
        174 => Ok(i64::from(GUEST_UID)), // Credencial virtual do perfil shell Android de referência.
        198 => sockets::create(args),
        209 => sockets::get_option(args),
        PRCTL => memory(AddressSpace::name),
        _ => Err(Pending("syscall fora do contrato")),
    }
}

/// Proteção efetiva no host da página que contém `address`, no formato
/// `rwx` de `/proc/self/maps`, ou `None` se ela não estiver mapeada.
pub fn effective_protection(address: usize) -> std::io::Result<Option<String>> {
    Ok(crate::platforms::memory::protection_at(address)?.map(|p| p.to_string()))
}

// SAFETY: símbolo chamado exclusivamente pela ponte ARM64 com x0..x8 salvos
// numa pilha alinhada e válida, no filho dedicado ao bootstrap da imagem fixada.
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_svc(regs: *const [u64; 9]) -> i64 {
    // SAFETY: a cópia dos registradores vive até o retorno da ponte.
    let regs = unsafe { &*regs };
    let nr = regs[8];
    let args = regs[..6].try_into().expect("seis argumentos");
    if nr == 94 {
        let status = (regs[0] & 0xff) as i32;
        if let Some(start) = BOOTSTRAP_START.get() {
            eprintln!(
                "medição: execução do bootstrap ns {}",
                start.elapsed().as_nanos()
            );
        }
        eprintln!("linux: exit_group={status}");
        process::exit_worker(status);
    }
    match syscall(nr, args) {
        Ok(value) => {
            if trace_enabled() && nr != 227 {
                eprintln!("linux: nr={nr} retorno={value:#x}");
            }
            value
        }
        Err(Pending(why)) => {
            eprintln!("linux: syscall pendente nr={nr} args={args:x?}: {why}");
            process::exit_worker(3)
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_clone(regs: *const [u64; 9], resume: usize) -> i64 {
    // SAFETY: cópia íntegra dos registradores feita pelo gate Bionic em RX.
    match threads::clone_bionic(unsafe { &*regs }, resume) {
        Ok(tid) => {
            if trace_enabled() {
                eprintln!("linux: clone retorno={tid}");
            }
            tid
        }
        Err(Pending(why)) => {
            eprintln!("linux: syscall pendente nr=220: {why}");
            process::exit_worker(3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_clocks_write_arm64_timestamp_and_reject_invalid_destinations() {
        let address = syscall(MMAP, [0, PAGE_SIZE as u64, 3, 0x22, u64::MAX, 0]).unwrap();
        assert!(address > 0);
        let address = address as u64;
        let read_timestamp = || {
            let mut data = [0; 16];
            assert!(copy::read(address as usize, &mut data));
            (
                i64::from_le_bytes(data[..8].try_into().unwrap()),
                i64::from_le_bytes(data[8..].try_into().unwrap()),
            )
        };

        assert_eq!(syscall(113, [2, address, 0, 0, 0, 0]), Ok(0));
        let cpu_time = read_timestamp();
        assert!(cpu_time.0 >= 0 && (0..1_000_000_000).contains(&cpu_time.1));
        assert_eq!(syscall(113, [2, address, 0, 0, 0, 0]), Ok(0));
        assert!(read_timestamp() >= cpu_time);
        assert_eq!(syscall(113, [2, 1, 0, 0, 0, 0]), Ok(-14));

        assert_eq!(syscall(169, [address, 0, 0, 0, 0, 0]), Ok(0));
        let wall_time = read_timestamp();
        assert!(wall_time.0 > 0 && (0..1_000_000).contains(&wall_time.1));
        assert_eq!(syscall(169, [1, 0, 0, 0, 0, 0]), Ok(-14));
        assert_eq!(
            syscall(MUNMAP, [address, PAGE_SIZE as u64, 0, 0, 0, 0]),
            Ok(0)
        );
    }
}
