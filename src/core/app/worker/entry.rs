//! Project the admitted ELF pages and transfer control with reservations alive.
use super::*;

/// Both parsed images borrow their backing bytes until entry returns.
pub(super) struct Launch<'a> {
    pub(super) prepared: PreparedProcess,
    pub(super) main: ProcessImage<'a>,
    pub(super) interp: ProcessImage<'a>,
    pub(super) invocation: Invocation<'a>,
    pub(super) name: &'a str,
    pub(super) profile: Profile,
    pub(super) cooperative: bool,
    pub(super) adapt_tls: bool,
    pub(super) check_address_space: bool,
}

/// # Safety
/// Only the admitted images may be used. Non-cooperative entry requires a
/// disposable worker. The diagnostic path never jumps to Bionic.
pub(super) unsafe fn enter(
    launch: Launch<'_>,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    let Launch {
        prepared,
        main,
        interp,
        invocation,
        name,
        profile,
        cooperative,
        adapt_tls,
        check_address_space,
    } = launch;
    let entry = prepared.entry;
    let sp = prepared.sp;
    if let Profile::LinuxWorker { trace, .. } = profile {
        use crate::subsystems::linux::{ImagePage, ImagePurpose};
        let mut pages = Vec::new();
        let interpreter_base = prepared.interpreter_base();
        for (image, base, path) in [
            (&main, prepared.pie_base(), invocation.argv[0]),
            (&interp, interpreter_base, name),
        ] {
            let path = path
                .starts_with('/')
                .then(|| std::sync::Arc::<str>::from(path));
            let relro = image.relro.map(|r| r.page_range());
            for segment in &image.segments {
                let (start, end) = segment.page_range();
                let flags = segment.flags();
                // File extents and alignment belong to the segment, not the page.
                let file_end = flags.write.then(|| segment.vaddr() + segment.filesz());
                let file = path
                    .as_ref()
                    .map(|path| (path, segment.offset() / PAGE_SIZE * PAGE_SIZE));
                for offset in (start..end).step_by(PAGE_SIZE as usize) {
                    let purpose = if flags.execute {
                        ImagePurpose::Code(base + start as usize)
                    } else if relro.is_some_and(|(lo, hi)| (lo..hi).contains(&offset)) {
                        ImagePurpose::Relro { sealed: false }
                    } else if flags.write {
                        ImagePurpose::Data
                    } else {
                        ImagePurpose::ReadOnly
                    };
                    let bss = file_end.is_some_and(|end| offset >= end);
                    pages.push(ImagePage {
                        address: base + offset as usize,
                        purpose,
                        bss,
                        image: file
                            .filter(|_| !bss)
                            .map(|(path, file)| (path.clone(), file + offset - start)),
                    });
                }
            }
        }
        let page = PAGE_SIZE as usize;
        let stack_base = prepared.stack_base();
        pages.extend((1..=invocation.stack_pages).map(|index| ImagePage {
            address: stack_base + index * page,
            purpose: ImagePurpose::Stack,
            bss: false,
            image: None,
        }));
        #[cfg(feature = "vdso-clock-diagnostics")]
        if let Some(address) = prepared.vdso_base() {
            pages.push(ImagePage {
                address,
                purpose: ImagePurpose::Code(address),
                bss: false,
                image: None,
            });
        }
        pages.sort_unstable_by_key(|p| p.address);
        writeln!(out, "processo: base do intérprete {:#x}", interpreter_base)?;
        out.flush()?;
        linux::inherit_streams()?;
        return linux::run_thread(|| {
            crate::platforms::thread_pointer::in_session(|| {
                linux::prepare_signals();
                linux::set_guest_name(invocation.argv[0]);
                linux::set_guest_cwd(invocation.cwd)?;
                if check_address_space {
                    linux::check_art_address_space();
                }
                linux::set_trace(trace);
                // SAFETY: PT_LOAD e pilha publicados, fora guardas e stubs.
                // Não há saída que libere as reservas depois da publicação.
                unsafe { linux::publish_image(pages, sp)? };
                crate::platforms::thread_pointer::reset_x18();
                bionic_worker_boundary(entry);
                linux::start_bootstrap_timer();
                // SAFETY: ELF aprovado, SVC fechados, SP convidado e reservas vivas.
                // _start do linker não retorna pelo ABI de chamada Darwin.
                unsafe { process::enter_bionic(entry, sp) }
            })
        })?;
    }
    let result = if cooperative {
        // SAFETY: contrato documentado acima; as três reservas ficam vivas.
        Ok(unsafe { process::aether_enter_fixture(entry, sp) })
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
    prepared.release()?;
    writeln!(out, "processo: três reservas liberadas e conferidas")?;
    Ok(result?)
}
