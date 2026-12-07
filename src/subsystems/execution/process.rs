//! Pilha e transferência de controle da prova de entrada ELF ARM64.
//! O mapeamento inicial pertence ao carregador de processo. Relocações,
//! dependências e RELRO são responsabilidade do intérprete selecionado.
use super::{
    elf::{PAGE_SIZE, ProcessImage},
    loader::LoadedImage,
};
use crate::platforms::memory::{Protection, Reservation};
use crate::platforms::thread_pointer::Strategy;
use std::{ffi::CString, io, io::Write};

std::arch::global_asm!(
    r#"
.text
.p2align 2
.private_extern _aether_enter_fixture
_aether_enter_fixture:
    stp x29, x30, [sp, #-32]!
    mov x29, sp
    stp x19, x20, [sp, #16]
    mov sp, x1
    blr x0
    mov sp, x29
    ldp x19, x20, [sp, #16]
    ldp x29, x30, [sp], #32
    ret
"#
);
unsafe extern "C" {
    fn aether_enter_fixture(entry: usize, sp: usize) -> i64;
}

// A ABI privada do intérprete da fixture conserva x29 e retorna via LR.
// Este marcador nunca é oferecido ao linker Bionic.
const AT_AETHER_TEST_RETURN: usize = 0x6a11;

struct Invocation<'a> {
    argv: &'a [&'a str],
    env: &'a [&'a str],
    stack_pages: usize,
    cwd: &'a str,
}

fn initial_stack(
    main: &ProcessImage<'_>,
    base: usize,
    interp: usize,
    invocation: &Invocation<'_>,
    cooperative: bool,
) -> io::Result<(Reservation, usize)> {
    let page = PAGE_SIZE as usize;
    let stack_end = (invocation.stack_pages + 1) * page;
    let mut stack = Reservation::new(stack_end + page)?;
    let mut aux = vec![
        (3, base + main.phdr),
        (4, 56),
        (5, usize::from(main.phnum)),
        (6, page),
        (7, interp),
        (9, base + main.entry),
    ];
    if cooperative {
        aux.push((AT_AETHER_TEST_RETURN, 1));
    } else {
        // A sessão não executa imagens set-ID nem promove credenciais.
        aux.push((23, 0)); // AT_SECURE
        aux.push((25, 0)); // AT_RANDOM
    }
    aux.push((0, 0));
    // argc, argv[], NULL, envp[], NULL, auxv e as strings.
    let argc = invocation.argv.len();
    let env_start = argc + 2;
    let mut words = vec![0usize; env_start + invocation.env.len() + 1];
    words[0] = argc;
    let aux_start = words.len();
    for (key, value) in aux {
        words.extend([key, value]);
    }
    let slots = (1..=argc).chain(env_start..env_start + invocation.env.len());
    let args = invocation.argv.iter().chain(invocation.env);
    let mut data = vec![0; words.len() * 8];
    for (slot, string) in slots.clone().zip(args) {
        words[slot] = data.len();
        data.extend_from_slice(
            CString::new(*string)
                .map_err(io::Error::other)?
                .as_bytes_with_nul(),
        );
    }
    let random_offset = data.len();
    if !cooperative {
        let mut random = [0; 16];
        crate::platforms::process::entropy(&mut random)?;
        data.extend(random);
    }
    if data.len() > page {
        return Err(io::Error::other("argumentos excedem uma página"));
    }
    let offset = stack_end - data.len().next_multiple_of(16);
    let sp = stack.base() + offset;
    for slot in slots {
        words[slot] += sp;
    }
    for entry in words[aux_start..].chunks_exact_mut(2) {
        if entry[0] == 25 {
            entry[1] = sp + random_offset;
        }
    }
    for (dst, value) in data.chunks_exact_mut(8).zip(words) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
    stack.load(page..stack_end, offset, &data, Protection::ReadWrite)?;
    Ok((stack, sp))
}

pub const PROBE_INTERP: &str = "/data/local/tmp/aether-diff/aether-interp";
pub const BIONIC_INTERP: &str = "/system/bin/linker64";

/// Intervalo do RELRO no arquivo da revisão auditada do ART.
#[doc(hidden)]
pub fn art_file_relro(sha256: &str) -> Option<std::ops::Range<u64>> {
    crate::platforms::thread_pointer::art_relro(sha256)
}

/// Mede apenas as imagens próprias da prova e o bootstrap upstream identificado.
/// O resolvedor recebe o caminho PT_INTERP no ambiente Android.
///
/// # Safety
/// O executável e o intérprete cooperativo devem ser as fixtures verificadas:
/// usam apenas o bloco de entrada fornecido, conservam x29 e devolvem o
/// controle sincronicamente. O linker Bionic segue pelo diagnóstico separado.
pub unsafe fn probe(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    arg: &str,
    env: &str,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    // SAFETY: encaminha as mesmas imagens e o contrato da função pública.
    unsafe {
        probe_impl(
            bytes,
            Profile::Tls,
            resolve,
            Invocation {
                argv: &["aether-entry", arg],
                env: &[env],
                stack_pages: 4,
                cwd: "/",
            },
            out,
        )
    }
}

/// Controle sem adaptação da AET-012. Serve para comparar a mesma carga.
///
/// # Safety
/// Os artefatos e o callback seguem as mesmas invariantes de [`probe`].
pub unsafe fn measure_original_prefix(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    arg: &str,
    env: &str,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    // SAFETY: o driver valida os mesmos bytes e a ABI cooperativa.
    unsafe {
        probe_impl(
            bytes,
            Profile::Original,
            resolve,
            Invocation {
                argv: &["aether-entry", arg],
                env: &[env],
                stack_pages: 4,
                cwd: "/",
            },
            out,
        )
    }
}

#[derive(PartialEq)]
enum Profile {
    Original,
    Tls,
    LinuxWorker { tls: Strategy, trace: bool },
}

/// Executa o bootstrap no filho dedicado. Uma syscall desconhecida encerra o filho.
///
/// # Safety
/// Exige um processo descartável com uma única thread, o PIE e o linker de
/// referência verificados pelo driver. A função pode encerrar o processo.
pub unsafe fn bootstrap_worker(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    arg: &str,
    env: &str,
    out: &mut impl Write,
    tls: Strategy,
    trace: bool,
) -> Result<i64, Box<dyn std::error::Error>> {
    // SAFETY: a entrada está limitada à fixture de bootstrap identificada por hash.
    unsafe {
        probe_impl(
            bytes,
            Profile::LinuxWorker { tls, trace },
            resolve,
            Invocation {
                argv: &["aether-entry", arg],
                env: &[env],
                stack_pages: 4,
                cwd: "/",
            },
            out,
        )
    }
}

/// Executa um dos pontos de entrada M03 identificados por SHA-256.
///
/// # Safety
/// O chamador fornece o linker original, um namespace de recursos verificado
/// e um filho descartável e sem código de terceiros. A função pode encerrar o
/// processo.
pub unsafe fn launch_worker(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    argv: &[&str],
    env: &[&str],
    cwd: &str,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    if argv.is_empty() {
        return Err("argv do processo convidado está vazio".into());
    }
    // SAFETY: o perfil valida a identidade do PIE e aplica os gates do M02.
    unsafe {
        probe_impl(
            bytes,
            Profile::LinuxWorker {
                tls: Strategy::PRODUCTION,
                trace: true,
            },
            resolve,
            Invocation {
                argv,
                env,
                stack_pages: 64,
                cwd,
            },
            out,
        )
    }
}

unsafe fn probe_impl(
    bytes: &[u8],
    profile: Profile,
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    invocation: Invocation<'_>,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    let adapt_tls = profile != Profile::Original;
    let identity = matches!(profile, Profile::LinuxWorker { .. })
        .then(|| crate::shared::algorithms::digest::sha256_hex(bytes));
    if identity.as_deref().is_some_and(|hash| {
        !matches!(
            hash,
            "22d67ff7c67a72af068551afb5f4e3cc0dc80488766b674019406beebb98ff4e" // Native bootstrap
            | "36ebae527c3236a03c1347257fa52e4cad001a78b4b5cf5df90e48d61df7111a" // Namespace Probe
            | "25d6cfdb0c6fd92d3076df03ec969bebeade7e6e59519501e937c8590a543d47" // dalvikvm64
            | "fb513b7b6c994c9a6567c0646ae118bf018a2e5e7114a1969641a06d71f942de" // ART reference component probe
            | "2be5176ffc95354e39ea94f64a4ecbd562a0e257d21a2ee2c293e98ec7e04351" // ART LOS bitmap probe
            | "c491ab3ce1653ef53cc380be1035bb25954c84bd552aef42a52f5d277e152df5" // ART CPU clock contract probe
            | "e3107dca11d8d743aca77e02caa499d8fc248f7c4324c2a6ca6655751e01985d" // ProcFS Probe
            | "7fa0783aa4d272bdcaa386a39d6578fce69bec68b16d1bce5f1acb27f7a2b448" // ProcFS Memory Probe
        )
    }) {
        return Err("PIE fora da prova de bootstrap".into());
    }
    let main = ProcessImage::parse(bytes)?;
    let name = main.interpreter.ok_or("PT_INTERP ausente")?;
    let interpreter = resolve(name)?.ok_or_else(|| format!("intérprete ausente: {name}"))?;
    let interp = ProcessImage::parse(&interpreter)?;
    if interp.interpreter.is_some() || !matches!(name, PROBE_INTERP | BIONIC_INTERP) {
        return Err("intérprete fora da prova".into());
    }
    let is_art = identity.as_deref() == Some(crate::platforms::thread_pointer::DALVIKVM);
    let app = if is_art {
        let tail = main
            .segments
            .last()
            .expect("PT_LOAD admitido")
            .page_range()
            .1 as usize;
        let code = crate::platforms::thread_pointer::prepare_dalvikvm(bytes, tail)?;
        writeln!(
            out,
            "processo: {} acessos TLS de dalvikvm64 adaptados na carga",
            code.sites
        )?;
        LoadedImage::map_segments_with_code(&main.segments, &code.file, &code.stubs)?
    } else {
        LoadedImage::map_segments(&main.segments, main.bytes)?
    };
    let cooperative = name == PROBE_INTERP;
    let load_start = std::time::Instant::now();
    let ld = if cooperative || !adapt_tls {
        LoadedImage::map_segments(&interp.segments, interp.bytes)?
    } else {
        let tail = interp
            .segments
            .last()
            .expect("PT_LOAD admitido")
            .page_range()
            .1 as usize;
        let mut code = if let Profile::LinuxWorker { tls, .. } = profile {
            crate::platforms::thread_pointer::prepare_with(tls, interp.bytes, tail)?
        } else {
            crate::platforms::thread_pointer::prepare(interp.bytes, tail)?
        };
        if matches!(profile, Profile::LinuxWorker { .. }) {
            crate::platforms::thread_pointer::add_linux_gates(interp.bytes, &mut code, tail)?;
        }
        writeln!(
            out,
            "processo: {} acessos TLS adaptados na carga",
            code.sites
        )?;
        LoadedImage::map_segments_with_code(&interp.segments, &code.file, &code.stubs)?
    };
    if !cooperative {
        writeln!(
            out,
            "medição: carga do intérprete ns {}",
            load_start.elapsed().as_nanos()
        )?;
    }
    let (stack, sp) = initial_stack(&main, app.base(), ld.base(), &invocation, cooperative)?;
    for (label, regions) in [
        ("PIE", app.regions()?),
        ("intérprete", ld.regions()?),
        ("pilha", stack.regions()?),
    ] {
        if label == "pilha" {
            let page = PAGE_SIZE as usize;
            // A pilha nunca é MAP_JIT, então a efetiva coincide com a crua.
            let layout: Vec<_> = regions
                .iter()
                .map(|r| (r.range.clone(), r.effective_protection().to_string()))
                .collect();
            if layout
                != [
                    (0..page, "---".into()),
                    (page..(1 + invocation.stack_pages) * page, "rw-".into()),
                    (
                        (1 + invocation.stack_pages) * page..(2 + invocation.stack_pages) * page,
                        "---".into(),
                    ),
                ]
            {
                return Err("pilha ou guardas com proteção inesperada".into());
            }
        }
        // O PIE e o intérprete podem ter código em MAP_JIT (kernel rwx): a
        // verificação é sobre a proteção efetiva por thread.
        if regions.is_empty()
            || regions.iter().any(|r| {
                let effective = r.effective_protection();
                effective.violates_wx() || (label == "pilha" && effective.execute)
            })
        {
            return Err("proteções do processo incompatíveis".into());
        }
        writeln!(out, "processo: {label} mapeado, W^X verificado")?;
    }
    let entry = ld.base() + interp.entry;
    if let Profile::LinuxWorker { trace, .. } = profile {
        use crate::subsystems::linux::{ImagePage, ImagePurpose};
        let mut pages = Vec::new();
        for (image, base, path) in [
            (&main, app.base(), invocation.argv[0]),
            (&interp, ld.base(), name),
        ] {
            let path: std::sync::Arc<str> = path.into();
            let relro = image.relro.map(|r| r.page_range());
            for segment in &image.segments {
                let (start, end) = segment.page_range();
                let flags = segment.flags();
                for offset in (start..end).step_by(PAGE_SIZE as usize) {
                    let purpose = if flags.execute {
                        ImagePurpose::Code
                    } else if relro.is_some_and(|(lo, hi)| (lo..hi).contains(&offset)) {
                        ImagePurpose::Relro { sealed: false }
                    } else if flags.write {
                        ImagePurpose::Data
                    } else {
                        ImagePurpose::ReadOnly
                    };
                    let bss = flags.write && offset >= segment.vaddr() + segment.filesz();
                    pages.push(ImagePage {
                        address: base + offset as usize,
                        purpose,
                        bss,
                        image: (!bss && path.starts_with('/')).then(|| {
                            (
                                path.clone(),
                                segment.offset() / PAGE_SIZE * PAGE_SIZE + offset - start,
                            )
                        }),
                    });
                }
            }
        }
        let page = PAGE_SIZE as usize;
        pages.extend((1..=invocation.stack_pages).map(|index| ImagePage {
            address: stack.base() + index * page,
            purpose: ImagePurpose::Stack,
            bss: false,
            image: None,
        }));
        pages.sort_unstable_by_key(|p| p.address);
        writeln!(out, "processo: base do intérprete {:#x}", ld.base())?;
        out.flush()?;
        crate::subsystems::linux::inherit_streams()?;
        return crate::subsystems::linux::run_thread(|| {
            crate::platforms::thread_pointer::in_session(|| {
                crate::subsystems::linux::prepare_signals();
                crate::subsystems::linux::set_guest_name(invocation.argv[0]);
                crate::subsystems::linux::set_guest_cwd(invocation.cwd)?;
                if is_art {
                    crate::subsystems::linux::check_art_address_space();
                }
                crate::subsystems::linux::set_trace(trace);
                // SAFETY: PT_LOAD e pilha publicados, fora guardas e stubs.
                // Não há saída que libere as reservas depois da publicação.
                unsafe { crate::subsystems::linux::publish_image(pages, sp)? };
                crate::platforms::thread_pointer::reset_x18();
                bionic_worker_boundary(entry);
                crate::subsystems::linux::start_bootstrap_timer();
                // SAFETY: ELF aprovado, SVC fechados, SP convidado e reservas vivas.
                // _start do linker não retorna pelo ABI de chamada Darwin.
                unsafe {
                    std::arch::asm!("mov sp,{s}", "br {e}", s=in(reg)sp,e=in(reg)entry,options(noreturn))
                }
            })
        })?;
    }
    let result = if cooperative {
        // SAFETY: contrato documentado acima; as três reservas ficam vivas.
        Ok(unsafe { aether_enter_fixture(entry, sp) })
    } else {
        Err(crate::platforms::thread_pointer::in_session(|| {
            bionic_boundary(
                entry,
                sp,
                crate::platforms::thread_pointer::current_cell(),
                adapt_tls,
            )
        }))
    };
    app.release()?;
    ld.release()?;
    stack.release()?;
    writeln!(out, "processo: três reservas liberadas e conferidas")?;
    Ok(result?)
}

#[inline(never)]
extern "C" fn bionic_worker_boundary(entry: usize) {
    std::hint::black_box(entry);
}

// Ponto de observação para a prova em depurador, antes da transferência.
// O caminho normal mantém o TLS da thread Darwin sob controle do host.
#[inline(never)]
fn bionic_boundary(entry: usize, sp: usize, cell: usize, adapted: bool) -> String {
    std::hint::black_box(cell);
    if adapted {
        return "bootstrap Bionic pendente: entrada preparada para observação".into();
    }
    format!("bootstrap Bionic pendente: TLS inicial (TPIDR_EL0), entrada {entry:#x}, SP {sp:#x}")
}

/// Driver de conformidade da janela ARM64 fixada pelo backend. O endereço
/// emprestado só é executável durante o callback e exige a assinatura da fixture.
pub fn measure_thread_pointer<T>(bytes: &[u8], run: impl FnOnce(*const u8) -> T) -> io::Result<T> {
    crate::platforms::thread_pointer::measure_window(bytes, run)
}
