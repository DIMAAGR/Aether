//! ABI Linux AArch64 da thread inicial do processo de prova.
//! Números Linux só são interpretados aqui. O backend fornece os efeitos no host.
use crate::platform::process;
use std::sync::Mutex;

mod descriptors;
mod memory;
mod threads;
use crate::platform::memory::copy;
use descriptors::Descriptors;
pub use threads::run as run_thread;

pub use memory::PAGE_SIZE;
use memory::{AddressSpace, MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL};
pub(crate) use memory::{ImagePage, ImagePurpose};

const SET_TID_ADDRESS: u64 = 96;
/// # Safety
/// O dono mantém cada página válida e exclusiva pelo restante da sessão
/// descartável. O controle de proteção dessas páginas passa a AddressSpace.
pub(crate) unsafe fn publish_image(pages: Vec<ImagePage>) -> Result<(), Pending> {
    SPACE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_image(pages)
}

const GETPID: u64 = 172;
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

/// Publica um arquivo regular já aberto sob um caminho explícito do convidado.
/// O compositor usa esta interface para fornecer recursos de uma sessão.
pub fn publish_readonly_file(path: &[u8], file: std::fs::File) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish(path, file)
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
            if name.first() != Some(&b'/') && dir != -100 {
                return Err(Pending(
                    "caminho relativo a descritor de diretório fora do perfil",
                ));
            }
            return use_path(&name);
        }
        name.extend_from_slice(block);
    }
    Ok(-36)
}

fn openat(args: [u64; 6]) -> Result<i64, Pending> {
    with_path(args[1] as usize, args[0] as i32, |name| {
        FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .open(name, args[2] as u32)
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

fn fstat(fd: i32, address: usize) -> Result<i64, Pending> {
    use std::os::unix::fs::MetadataExt;
    let file = FILES.lock().unwrap_or_else(|e| e.into_inner()).resolve(fd);
    let Some(file) = file else { return Ok(-9) };
    let stat = file
        .metadata()
        .map_err(|_| Pending("metadados do arquivo indisponíveis"))?;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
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
        (16, 0o100444u32),
        (20, stat.nlink() as u32),
        (24, stat.uid()),
        (28, stat.gid()),
        (56, stat.blksize() as u32),
    ] {
        result[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    if !space.accessible(address, result.len(), true)? {
        return Ok(-14);
    }
    // SAFETY: o destino é uma faixa RW do convidado e permanece mapeado
    // sob o lock até a conclusão da cópia Mach.
    Ok(if unsafe { copy::write(address, &result) } {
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
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if files.resolve(fd as i32).is_none() {
        return Ok(-9);
    }
    if len == 0 {
        return Ok(0);
    }
    if !space.accessible(at as usize, len as usize, true)? {
        return Ok(-14);
    }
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
        98 => threads::futex(args),
        120 => scheduler(args[0] as i32),
        278 => getrandom(args),
        25 => FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fcntl(args[0] as i32, args[1] as u32),
        48 => faccessat(args),
        56 => openat(args),
        57 => Ok(FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .close(args[0] as i32)),
        63 | 67 => read(args, number == 67),
        80 => fstat(args[0] as i32, args[1] as usize),
        MMAP => {
            let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            space.map(args, |fd| {
                FILES.lock().unwrap_or_else(|e| e.into_inner()).resolve(fd)
            })
        }
        MPROTECT => memory(AddressSpace::mprotect),
        MUNMAP => memory(AddressSpace::munmap),
        MREMAP => memory(AddressSpace::mremap),
        PRCTL => memory(AddressSpace::name),
        _ => Err(Pending("syscall fora do contrato")),
    }
}

/// Proteção efetiva no host da página que contém `address`, no formato
/// `rwx` de `/proc/self/maps`, ou `None` se ela não estiver mapeada.
pub fn effective_protection(address: usize) -> std::io::Result<Option<String>> {
    Ok(crate::platform::memory::protection_at(address)?.map(|p| p.to_string()))
}

// SAFETY: símbolo chamado exclusivamente pela ponte ARM64 com x0..x8 salvos
// numa pilha alinhada e válida, no filho dedicado ao bootstrap da imagem fixada.
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_svc(regs: *const [u64; 9]) -> i64 {
    // SAFETY: a cópia dos registradores vive até o retorno da ponte.
    let regs = unsafe { &*regs };
    let nr = regs[8];
    let args = regs[..6].try_into().expect("seis argumentos");
    match syscall(nr, args) {
        Ok(value) => {
            eprintln!("linux: nr={nr} retorno={value:#x}");
            value
        }
        Err(Pending(why)) => {
            eprintln!("linux: syscall pendente nr={nr} args={args:x?}: {why}");
            process::exit_worker(3)
        }
    }
}
