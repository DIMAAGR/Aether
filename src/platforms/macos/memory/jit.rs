//! Publicação experimental de código por `MAP_JIT` (AET-093).
//!
//! Sob Hardened Runtime, o kernel só executa páginas anônimas criadas com
//! `MAP_JIT`, e só com o entitlement `com.apple.security.cs.allow-jit`
//! (AET-092). O kernel relata essas regiões como `rwx` e recusa `mprotect`
//! nelas. W^X passa a valer por thread: toda thread executa a região e
//! nenhuma escreve nela, exceto a que abriu a janela de
//! `pthread_jit_write_with_callback_np`, enquanto o callback autorizado roda.
//!
//! A publicação escreve numa região `MAP_JIT` nova, que nenhuma outra thread
//! conhece, e a copia para o destino com `mach_vm_remap`. A cópia mantém
//! `MAP_JIT`, a marca de usuário e o W^X por thread; o compartilhamento é
//! recusado pelo kernel. O destino é substituído numa só operação e nunca
//! aparece parcialmente escrito.
//!
//! Sem `allow-jit` sob Hardened Runtime, o `mmap` falha e a publicação
//! devolve o erro. Não há volta ao caminho por cópia RW → RX.

use std::cell::Cell;
use std::io;
use std::ptr;

use super::{anonymous, page_size, regions};

/// Marca de usuário das regiões publicadas (`VM_MEMORY_APPLICATION_SPECIFIC_1
/// + 7`). [`regions`] reconhece por ela o código desta publicação.
pub(super) const TAG: libc::c_uint = 247;

const RWX: libc::c_int = libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC;

/// Publica `[target, target + len)` como código: `data` a partir de `at` e
/// zeros no restante.
///
/// # Safety
/// O intervalo pertence ao chamador e é substituído. Nenhuma referência Rust
/// aponta para ele.
pub(super) unsafe fn publish(target: usize, len: usize, at: usize, data: &[u8]) -> io::Result<()> {
    let page = page_size();
    let fits = at.checked_add(data.len()).is_some_and(|end| end <= len);
    if len == 0 || len % page != 0 || target % page != 0 || !fits {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "publicação MAP_JIT fora das páginas",
        ));
    }
    let source = Source::map(len)?;
    write(source.at + at, data)?;
    // SAFETY: a origem é uma região MAP_JIT desta função e o destino segue o
    // contrato acima. Uma origem MAP_JIT só admite cópia.
    let current = unsafe { anonymous::remap(source.at, target, len, true)? };
    let published = regions::query(target, len).ok();
    // O kernel reporta `rwx` (RWX); a marca confirma o mecanismo e a proteção
    // efetiva por thread do código publicado é `r-x`.
    let placed = matches!(published.as_deref(), Some([code])
        if code.jit && code.range == (0..len)
            && code.protection.read && code.protection.write && code.protection.execute
            && code.effective_protection().to_string() == "r-x");
    if current != RWX || !placed {
        // O destino já recebeu código cuja proteção contraria a invariante.
        std::process::abort();
    }
    // SAFETY: intervalo mapeado e executável; a função só faz manutenção de
    // cache pelo endereço virtual.
    unsafe { super::sys_icache_invalidate(target as *mut libc::c_void, len) };
    Ok(())
}

/// Região MAP_JIT temporária, privada da thread publicadora.
struct Source {
    at: usize,
    len: usize,
}

impl Source {
    fn map(len: usize) -> io::Result<Self> {
        // SAFETY: mapeamento anônimo novo, sem endereço fixo. Com `MAP_ANON`,
        // o argumento do descritor carrega a marca `VM_MAKE_TAG(TAG)`.
        let ptr = unsafe {
            libc::mmap(
                ptr::null_mut(),
                len,
                RWX,
                libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_JIT,
                (TAG << 24) as libc::c_int,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            let error = io::Error::last_os_error();
            return Err(io::Error::new(
                error.kind(),
                format!(
                    "MAP_JIT indisponível ({error}); sob Hardened Runtime a publicação exige \
                     com.apple.security.cs.allow-jit"
                ),
            ));
        }
        Ok(Self {
            at: ptr as usize,
            len,
        })
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        // SAFETY: a região foi criada por `Source::map` e o destino já tem a
        // própria cópia; nenhum ponteiro para a origem sobrevive.
        if unsafe { anonymous::unmap(self.at, self.len) }.is_err() {
            std::process::abort();
        }
    }
}

/// Pedido de escrita armado pela thread publicadora.
struct Write {
    to: *mut u8,
    from: *const u8,
    len: usize,
}

thread_local! {
    /// O único pedido que o callback aceita nesta thread, consumido na
    /// primeira chamada. Impede que o callback autorizado sirva de escrita
    /// arbitrária a quem o chame com outro contexto.
    static ARMED: Cell<*const Write> = const { Cell::new(ptr::null()) };
}

type Callback = extern "C" fn(*mut libc::c_void) -> libc::c_int;

/// Callbacks aceitos por `pthread_jit_write_with_callback_np`, no formato de
/// `PTHREAD_JIT_WRITE_ALLOW_CALLBACKS_NP` em <pthread.h>: uma lista por
/// imagem, terminada por nulo. Com `com.apple.security.cs.jit-write-allowlist`,
/// a libpthread recusa a alternância direta e qualquer callback fora dela.
#[used]
#[unsafe(link_section = "__DATA_CONST,__pth_jit_func")]
static ALLOWED: [Option<Callback>; 2] = [Some(copy_into_jit), None];

/// Copia `data` para `to`, dentro da região MAP_JIT recém-criada, com a
/// janela de escrita aberta só para esta thread e só durante o callback.
fn write(to: usize, data: &[u8]) -> io::Result<()> {
    let request = Write {
        to: to as *mut u8,
        from: data.as_ptr(),
        len: data.len(),
    };
    ARMED.set(&request);
    // A janela não mascara sinais: o kernel entrega o tratador com a thread
    // em modo de execução e restaura o modo de escrita no retorno
    // (AET-093, `jit_window.c signal-window`).
    // SAFETY: `copy_into_jit` está na lista autorizada e só aceita o pedido
    // armado acima, que vive até o retorno da chamada.
    let rc = unsafe {
        pthread_jit_write_with_callback_np(copy_into_jit, ptr::from_ref(&request).cast_mut().cast())
    };
    ARMED.set(ptr::null());
    if rc != 0 {
        return Err(io::Error::other(format!("escrita MAP_JIT recusada: {rc}")));
    }
    Ok(())
}

/// Executa com a thread em modo de escrita: não chama código MAP_JIT nem
/// entra em pânico.
extern "C" fn copy_into_jit(context: *mut libc::c_void) -> libc::c_int {
    let armed = ARMED.replace(ptr::null());
    if armed.is_null() || armed != context.cast_const().cast() {
        return libc::EPERM;
    }
    // SAFETY: `armed` aponta para o pedido vivo de `write` nesta thread. O
    // destino está dentro da origem MAP_JIT de `publish`, gravável nesta
    // janela; a fonte é um slice Rust que não se sobrepõe a ela.
    unsafe {
        let request = &*armed;
        ptr::copy_nonoverlapping(request.from, request.to, request.len);
    }
    0
}

unsafe extern "C" {
    // <pthread.h>
    fn pthread_jit_write_with_callback_np(
        callback: Callback,
        context: *mut libc::c_void,
    ) -> libc::c_int;
}

#[cfg(test)]
mod tests {
    use super::super::{Protection, Reservation};
    use super::*;
    use std::io::Write as _;
    use std::os::unix::process::ExitStatusExt;

    /// `mov w0, #42; ret`.
    const RETURN_42: [u8; 8] = [0x40, 0x05, 0x80, 0x52, 0xc0, 0x03, 0x5f, 0xd6];

    fn run(address: usize) -> i32 {
        // SAFETY: o endereço aponta para `RETURN_42` publicado como código,
        // que segue a ABI de chamada AArch64 sem argumentos.
        let function: extern "C" fn() -> i32 = unsafe { std::mem::transmute(address) };
        function()
    }

    #[test]
    fn published_code_runs_and_reads_as_effective_rx() {
        crate::shared::testing::isolated(
            module_path!(),
            "published_code_runs_and_reads_as_effective_rx",
            || {
                let page = page_size();
                let mut reservation = Reservation::new(3 * page).unwrap();
                reservation
                    .load(
                        page..2 * page,
                        page + 16,
                        &RETURN_42,
                        Protection::ReadExecute,
                    )
                    .unwrap();
                let regions = reservation.regions().unwrap();
                // (intervalo, proteção crua do kernel, proteção efetiva, marca)
                let layout: Vec<_> = regions
                    .iter()
                    .map(|r| {
                        (
                            r.range.clone(),
                            r.protection.to_string(),
                            r.effective_protection().to_string(),
                            r.jit,
                        )
                    })
                    .collect();
                assert_eq!(
                    layout,
                    [
                        (0..page, "---".to_owned(), "---".to_owned(), false),
                        // O kernel relata `rwx`; a efetiva por thread é `r-x`.
                        (page..2 * page, "rwx".to_owned(), "r-x".to_owned(), true),
                        (
                            2 * page..3 * page,
                            "---".to_owned(),
                            "---".to_owned(),
                            false
                        ),
                    ]
                );
                let code = &regions[1];
                // A proteção crua viola W^X; a efetiva por thread, não.
                assert!(code.protection.violates_wx());
                assert!(!code.effective_protection().violates_wx());
                assert!(
                    regions
                        .iter()
                        .all(|r| !r.effective_protection().violates_wx())
                );
                let at = reservation.base() + page;
                // SAFETY: página MAP_JIT da reserva; o kernel recusa a proteção.
                let rc = unsafe { libc::mprotect(at as *mut libc::c_void, page, libc::PROT_READ) };
                assert_eq!(rc, -1);
                assert_eq!(
                    io::Error::last_os_error().raw_os_error(),
                    Some(libc::EACCES)
                );
                assert_eq!(run(at + 16), 42);
                let (base, len) = (reservation.base(), reservation.len());
                assert_eq!(reservation.release().unwrap(), len);
                assert_eq!(regions::query(base, len).unwrap(), []);
            },
        );
    }

    #[test]
    fn published_code_is_not_writable_outside_the_window() {
        const READY: &str = "AET-117: página publicada, iniciando a escrita\n";
        let Some(output) = crate::shared::testing::isolated_output(
            module_path!(),
            "published_code_is_not_writable_outside_the_window",
            || {
                let page = page_size();
                let mut reservation = Reservation::new(page).unwrap();
                reservation
                    .load(0..page, 0, &RETURN_42, Protection::ReadExecute)
                    .unwrap();
                let at = reservation.base();
                assert_eq!(run(at), 42);
                for signal in [libc::SIGBUS, libc::SIGSEGV] {
                    // SAFETY: disposição padrão de um sinal válido no filho isolado.
                    let old = unsafe { libc::signal(signal, libc::SIG_DFL) };
                    assert_ne!(
                        old,
                        libc::SIG_ERR,
                        "signal({signal}): {}",
                        io::Error::last_os_error()
                    );
                }
                // O pai exige esta linha para distinguir um sinal durante a preparação.
                io::stderr().write_all(READY.as_bytes()).unwrap();
                // SAFETY: página alinhada do host, sob posse da reserva e sem
                // referências Rust. A falha encerra o processo com a ação padrão.
                unsafe {
                    (at as *mut u32).write_volatile(0);
                    libc::_exit(1);
                }
            },
        ) else {
            return;
        };
        let status = output.status;
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.lines().any(|line| line == READY.trim_end())
                && status.signal() == Some(libc::SIGBUS),
            "esperado SIGBUS após o marcador de escrita; waitpid={:#06x}, {status}\n{}\n{stderr}",
            status.into_raw(),
            String::from_utf8_lossy(&output.stdout),
        );
    }

    #[test]
    fn install_rx_copies_published_code_to_the_guest_address() {
        crate::shared::testing::isolated(
            module_path!(),
            "install_rx_copies_published_code_to_the_guest_address",
            || {
                let page = page_size();
                let mut image = Reservation::new(page).unwrap();
                image
                    .load(0..page, 0, &RETURN_42, Protection::ReadExecute)
                    .unwrap();
                let guest = Reservation::new(2 * page).unwrap();
                // SAFETY: o destino é uma página da reserva `guest`, deste teste.
                unsafe { anonymous::install_rx(&image, guest.base() + page).unwrap() };
                drop(image);
                let regions = guest.regions().unwrap();
                assert!(matches!(regions.as_slice(), [_, code]
                    if code.jit
                        && code.protection.to_string() == "rwx"
                        && code.effective_protection().to_string() == "r-x"));
                assert_eq!(run(guest.base() + page), 42);
            },
        );
    }

    #[test]
    fn rwx_without_the_publication_tag_still_violates_wx() {
        crate::shared::testing::isolated(
            module_path!(),
            "rwx_without_the_publication_tag_still_violates_wx",
            || {
                let page = page_size();
                // SAFETY: região MAP_JIT nova, sem marca, liberada no fim.
                let at = unsafe {
                    libc::mmap(
                        ptr::null_mut(),
                        page,
                        RWX,
                        libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_JIT,
                        -1,
                        0,
                    )
                };
                assert_ne!(at, libc::MAP_FAILED);
                let regions = regions::query(at as usize, page).unwrap();
                // Sem a marca, não há mecanismo reconhecido: a efetiva é a crua
                // e continua violando W^X.
                assert!(matches!(regions.as_slice(), [r]
                    if !r.jit
                        && r.protection.violates_wx()
                        && r.effective_protection().violates_wx()));
                // SAFETY: região criada acima.
                unsafe { anonymous::unmap(at as usize, page).unwrap() };
            },
        );
    }

    #[test]
    fn the_callback_only_writes_the_armed_request() {
        let mut target = [0u8; 4];
        let source = [7u8; 4];
        let request = Write {
            to: target.as_mut_ptr(),
            from: source.as_ptr(),
            len: 4,
        };
        let context = ptr::from_ref(&request).cast_mut().cast();
        assert_eq!(copy_into_jit(context), libc::EPERM);
        let other = Write { ..request };
        ARMED.set(&other);
        assert_eq!(copy_into_jit(context), libc::EPERM);
        assert!(ARMED.get().is_null(), "o pedido é consumido mesmo recusado");
        assert_eq!(target, [0; 4]);
    }

    #[test]
    fn allowlist_holds_the_callback() {
        assert_eq!(
            ALLOWED[0].map(|f| f as usize),
            Some(copy_into_jit as Callback as usize)
        );
        assert!(ALLOWED[1].is_none());
    }
}
