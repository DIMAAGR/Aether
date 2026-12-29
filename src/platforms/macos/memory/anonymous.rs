//! Mapeamentos anônimos de dados para o espaço de endereços que o convidado
//! administra por syscalls Linux (AET-015). Nenhum deles executa: a fronteira
//! recusa `ReadExecute`, e o tipo [`Protection`] não tem variante RWX.
//!
//! O chamador é dono dos intervalos. Esta fronteira só aplica a operação e
//! devolve o erro do kernel.

use super::{Protection, page_size, regions};
use std::io;

fn native(protection: Protection) -> io::Result<libc::c_int> {
    match protection {
        Protection::ReadExecute => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "memória anônima do convidado não executa",
        )),
        p => Ok(p.to_native()),
    }
}

/// Devolve a granularidade validada para conferir também o endereço do kernel.
fn check(at: usize, len: usize) -> io::Result<usize> {
    let page = page_size();
    if len == 0 || at % page != 0 || len % page != 0 || at.checked_add(len).is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "intervalo anônimo não alinhado à página",
        ));
    }
    Ok(page)
}

/// Mapeia `len` bytes anônimos, privados e zerados. Sem `at`, o kernel escolhe
/// o endereço.
///
/// # Safety
/// Com `at`, o intervalo `[at, at + len)` pertence ao chamador e não guarda
/// dados de mais ninguém: `MAP_FIXED` substitui o que estiver ali.
pub(crate) unsafe fn map(
    at: Option<usize>,
    len: usize,
    protection: Protection,
) -> io::Result<usize> {
    // SAFETY: o contrato de map inclui a posse exclusiva de qualquer destino fixo.
    unsafe { map_with_placement(at.unwrap_or(0), at.is_some(), len, protection) }
}

/// Mapeia memória nova com uma preferência de endereço que o host pode ignorar.
pub(crate) fn hint(address: usize, len: usize, protection: Protection) -> io::Result<usize> {
    // SAFETY: sem MAP_FIXED, a preferência nunca substitui mapeamentos existentes.
    unsafe { map_with_placement(address, false, len, protection) }
}

unsafe fn map_with_placement(
    address: usize,
    fixed: bool,
    len: usize,
    protection: Protection,
) -> io::Result<usize> {
    let page = check(address, len)?;
    let fixed_flag = if fixed { libc::MAP_FIXED } else { 0 };
    // SAFETY: sem MAP_FIXED, cria um mapeamento novo. Com a flag, o
    // chamador garante a posse exclusiva do intervalo substituído.
    let ptr = unsafe {
        libc::mmap(
            address as *mut libc::c_void,
            len,
            native(protection)?,
            libc::MAP_PRIVATE | libc::MAP_ANON | fixed_flag,
            -1,
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    let effective = ptr as usize;
    if (fixed && address != effective) || effective % page != 0 {
        return Err(io::Error::other("mmap devolveu um endereço fora do pedido"));
    }
    Ok(effective)
}

/// Procura estender no endereço adjacente sem substituir nenhum mapeamento.
/// Se estiver ocupado, cria um destino independente e move a origem para lá.
/// # Safety
/// O chamador é dono da origem anônima não executável e sincroniza seus
/// consumidores. Nenhuma referência Rust aponta para a origem.
pub(crate) unsafe fn grow(
    from: usize,
    old_len: usize,
    new_len: usize,
    protection: Protection,
) -> io::Result<usize> {
    check(from, old_len)?;
    check(from, new_len)?;
    let extension = from + old_len;
    let extra = new_len
        .checked_sub(old_len)
        .filter(|len| *len != 0)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "mremap exige crescimento"))?;
    native(protection)?;
    let mut requested = extension as u64;
    // SAFETY: a porta é da própria tarefa e o ponteiro é local. Sem
    // VM_FLAGS_OVERWRITE, Mach reserva o endereço somente se estiver livre.
    let result = unsafe {
        mach_vm_allocate(
            mach_task_self_,
            &mut requested,
            extra as u64,
            VM_FLAGS_FIXED,
        )
    };
    match result {
        0 => {
            // SAFETY: a extensão acaba de ser reservada por esta chamada.
            if let Err(error) = unsafe { protect(extension, extra, protection) } {
                // SAFETY: somente a extensão criada aqui será devolvida.
                unsafe { unmap(extension, extra) }.unwrap_or_else(|_| std::process::abort());
                return Err(error);
            }
            Ok(from)
        }
        KERN_NO_SPACE => {
            // SAFETY: sem destino fixo, o host escolhe uma região livre.
            let to = unsafe { map(None, new_len, protection) }?;
            // SAFETY: origem e destino pertencem ao chamador desta operação.
            if let Err(error) = unsafe { move_pages(from, to, old_len) } {
                // SAFETY: somente o destino criado aqui será devolvido.
                unsafe { unmap(to, new_len) }.unwrap_or_else(|_| std::process::abort());
                return Err(error);
            }
            Ok(to)
        }
        other => Err(io::Error::other(format!(
            "mach_vm_allocate falhou: {other}"
        ))),
    }
}

/// Aplica `protection` às páginas `[at, at + len)`.
///
/// # Safety
/// O intervalo pertence ao chamador. Nenhuma referência Rust aponta para ele.
pub(crate) unsafe fn protect(at: usize, len: usize, protection: Protection) -> io::Result<()> {
    check(at, len)?;
    // SAFETY: intervalo alinhado e do chamador, pelo contrato acima.
    if unsafe { libc::mprotect(at as *mut libc::c_void, len, native(protection)?) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Devolve as páginas `[at, at + len)` ao kernel.
///
/// # Safety
/// O intervalo pertence ao chamador e ninguém o usa depois da chamada.
pub(crate) unsafe fn unmap(at: usize, len: usize) -> io::Result<()> {
    check(at, len)?;
    // SAFETY: intervalo alinhado e do chamador, pelo contrato acima.
    if unsafe { libc::munmap(at as *mut libc::c_void, len) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Move as páginas `[from, from + len)` para `[to, to + len)`, com conteúdo e
/// proteção, e deixa a origem sem mapeamento, como `mremap` no Linux.
///
/// # Safety
/// Os dois intervalos pertencem ao chamador e não se sobrepõem. Nenhuma
/// referência Rust aponta para eles; o destino é substituído.
pub(crate) unsafe fn move_pages(from: usize, to: usize, len: usize) -> io::Result<()> {
    check(from, len)?;
    check(to, len)?;
    if from < to + len && to < from + len {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "origem e destino sobrepostos",
        ));
    }
    // SAFETY: sem cópia, o destino passa a referenciar os objetos de memória
    // da origem; `VM_FLAGS_OVERWRITE` substitui apenas o intervalo do
    // chamador, pelo contrato acima.
    let current = unsafe { remap(from, to, len, false)? };
    if current & libc::PROT_EXEC != 0 {
        return Err(io::Error::other(
            "mach_vm_remap publicou páginas executáveis",
        ));
    }
    // SAFETY: a origem é do chamador; o destino já guarda as páginas.
    unsafe { unmap(from, len) }
}

/// Instala uma imagem RX preparada no destino fixo em uma só operação.
///
/// Uma origem em `MAP_JIT` (AET-093) não admite compartilhamento: o kernel
/// devolve `KERN_PROTECTION_FAILURE`. Nesse caso o destino recebe uma cópia,
/// que mantém `MAP_JIT`, a marca da região e o W^X por thread.
///
/// # Safety
/// O destino pertence ao convidado e pode ser substituído. O chamador
/// mantém a origem RX viva e inacessível a escritas durante o remapeamento.
pub(crate) unsafe fn install_rx(source: &super::Reservation, target: usize) -> io::Result<()> {
    check(target, source.len())?;
    let original = source.regions()?;
    let [code] = original.as_slice() else {
        return Err(io::Error::other("origem de código fora de RX"));
    };
    // A proteção efetiva por thread tem de ser exatamente RX: numa origem por
    // cópia anônima isso é a própria proteção crua; numa origem MAP_JIT o
    // kernel relata `rwx`, mas a thread que executa não grava.
    let effective = code.effective_protection();
    if code.range != (0..source.len()) || !effective.execute || effective.write {
        return Err(io::Error::other("origem de código fora de RX"));
    }
    // SAFETY: a origem RX e o destino exclusivo seguem o contrato acima.
    let current = unsafe { remap(source.base(), target, source.len(), code.jit)? };
    let expected = if code.jit {
        libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC
    } else {
        libc::PROT_READ | libc::PROT_EXEC
    };
    let copied = || regions::query(target, source.len()).ok().as_deref() == Some(&original);
    if current != expected || (code.jit && !copied()) {
        // Após sucesso, recusar voltar para código se o kernel publicou
        // algo que não satisfaça a invariante de execução.
        std::process::abort();
    }
    Ok(())
}

/// Remapeia `[from, from + len)` sobre `[to, to + len)` numa só operação e
/// devolve a proteção atual do destino. Sem `copy`, o destino compartilha os
/// objetos de memória da origem; com `copy`, recebe uma cópia sob demanda.
///
/// # Safety
/// O destino pertence ao chamador e é substituído. Nenhuma referência Rust
/// aponta para ele.
pub(super) unsafe fn remap(
    from: usize,
    to: usize,
    len: usize,
    copy: bool,
) -> io::Result<libc::c_int> {
    let mut target = to as u64;
    let (mut current, mut maximum) = (0, 0);
    // SAFETY: os ponteiros de saída são locais válidos; o destino segue o
    // contrato acima.
    let kr = unsafe {
        mach_vm_remap(
            mach_task_self_,
            &mut target,
            len as u64,
            0,
            VM_FLAGS_FIXED | VM_FLAGS_OVERWRITE,
            mach_task_self_,
            from as u64,
            libc::c_int::from(copy),
            &mut current,
            &mut maximum,
            VM_INHERIT_COPY,
        )
    };
    if kr != 0 {
        return Err(io::Error::other(format!("mach_vm_remap falhou: {kr}")));
    }
    if target != to as u64 {
        return Err(io::Error::other("mach_vm_remap fora do destino"));
    }
    Ok(current)
}

/// Indica se nenhum mapeamento do host toca `[at, at + len)`.
pub(crate) fn is_free(at: usize, len: usize) -> io::Result<bool> {
    check(at, len)?;
    Ok(regions::query(at, len)?.is_empty())
}

// <mach/vm_statistics.h> e <mach/vm_inherit.h>.
const KERN_NO_SPACE: libc::c_int = 3;
const VM_FLAGS_FIXED: libc::c_int = 0x0000;
const VM_FLAGS_OVERWRITE: libc::c_int = 0x4000;
const VM_INHERIT_COPY: libc::c_uint = 1;

unsafe extern "C" {
    // <mach/mach_init.h>: `mach_task_self()` é um macro que lê esta porta.
    static mach_task_self_: libc::mach_port_t;

    // <mach/mach_vm.h>
    fn mach_vm_allocate(
        target: libc::mach_port_t,
        address: *mut u64,
        size: u64,
        flags: libc::c_int,
    ) -> libc::c_int;

    fn mach_vm_remap(
        target_task: libc::mach_port_t,
        target_address: *mut u64,
        size: u64,
        mask: u64,
        flags: libc::c_int,
        src_task: libc::mach_port_t,
        src_address: u64,
        copy: libc::c_int,
        cur_protection: *mut libc::c_int,
        max_protection: *mut libc::c_int,
        inheritance: libc::c_uint,
    ) -> libc::c_int;
}

pub(crate) enum Advice {
    Random,
    Sequential,
    WillNeed,
}

impl Advice {
    fn darwin(&self) -> libc::c_int {
        match self {
            Self::Random => libc::MADV_RANDOM,
            Self::Sequential => libc::MADV_SEQUENTIAL,
            Self::WillNeed => libc::MADV_WILLNEED,
        }
    }
}

/// # Safety
/// O intervalo inteiro permanece mapeado e sob posse do chamador.
pub(crate) unsafe fn advise(at: usize, len: usize, advice: Advice) -> io::Result<()> {
    // SAFETY: o chamador confirmou a posse e validou o intervalo.
    if unsafe { libc::madvise(at as *mut libc::c_void, len, advice.darwin()) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_map_replaces_with_zeroed_pages_and_never_executes() {
        crate::shared::testing::isolated(
            module_path!(),
            "fixed_map_replaces_with_zeroed_pages_and_never_executes",
            || {
                let page = page_size();
                // SAFETY: mapeamentos novos deste teste, liberados no fim.
                unsafe {
                    let at = map(None, 2 * page, Protection::ReadWrite).unwrap();
                    (at as *mut u8).write(0x5a);
                    assert_eq!(map(Some(at), page, Protection::Read).unwrap(), at);
                    assert_eq!((at as *const u8).read(), 0);
                    let error = protect(at, page, Protection::ReadExecute).unwrap_err();
                    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
                    assert!(!super::super::protection_at(at).unwrap().unwrap().execute);
                    unmap(at, 2 * page).unwrap();
                    assert!(is_free(at, 2 * page).unwrap());
                }
            },
        );
    }

    #[test]
    fn moved_pages_keep_content_and_protection() {
        crate::shared::testing::isolated(
            module_path!(),
            "moved_pages_keep_content_and_protection",
            || {
                let page = page_size();
                // SAFETY: mapeamentos novos deste teste, liberados no fim.
                unsafe {
                    let from = map(None, page, Protection::ReadWrite).unwrap();
                    let to = map(None, 2 * page, Protection::None).unwrap();
                    (from as *mut u8).write(0x5a);
                    protect(from, page, Protection::Read).unwrap();
                    move_pages(from, to + page, page).unwrap();
                    assert!(is_free(from, page).unwrap());
                    assert_eq!(((to + page) as *const u8).read(), 0x5a);
                    let moved = super::super::protection_at(to + page).unwrap().unwrap();
                    assert_eq!(moved.to_string(), "r--");
                    assert!(move_pages(to, to, page).is_err());
                    unmap(to, 2 * page).unwrap();
                }
            },
        );
    }

    #[test]
    fn rejects_unaligned_ranges_before_the_kernel() {
        let page = page_size();
        // SAFETY: as chamadas falham na validação, sem tocar memória.
        unsafe {
            assert!(map(Some(1), page, Protection::Read).is_err());
            assert!(protect(page, 1, Protection::Read).is_err());
            assert!(unmap(page + 1, page).is_err());
        }
    }
}
