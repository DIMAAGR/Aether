//! Pilha e transferência de controle da prova de entrada ELF ARM64.
//! O mapeamento inicial pertence ao carregador de processo. Relocações,
//! dependências e RELRO são responsabilidade do intérprete selecionado.
mod entry;
pub(crate) use entry::{aether_enter_fixture, enter_bionic};
#[cfg(feature = "vdso-clock-diagnostics")]
mod diagnostic_vdso;
mod initial_stack;

use super::{
    elf::{PAGE_SIZE, ProcessImage},
    loader::LoadedImage,
};
use crate::platforms::thread_pointer::Strategy;
use std::{io, io::Write};

pub(crate) struct Invocation<'a> {
    pub(crate) argv: &'a [&'a str],
    pub(crate) env: &'a [&'a str],
    pub(crate) stack_pages: usize,
    pub(crate) cwd: &'a str,
}

pub const PROBE_INTERP: &str = "/data/local/tmp/aether-diff/aether-interp";
pub const BIONIC_INTERP: &str = "/system/bin/linker64";
#[doc(hidden)]
pub const BIONIC_BOOTSTRAP_INTERP: &str = "/system/bin/bootstrap/linker64";

/// Intervalo do RELRO no arquivo da revisão auditada do ART.
pub(crate) enum MainLoad {
    Original,
    Dalvik,
    ServiceManager,
}

#[doc(hidden)]
pub fn art_file_relro(sha256: &str) -> Option<std::ops::Range<u64>> {
    crate::platforms::thread_pointer::art_relro(sha256)
}

/// Forma de carregar o intérprete depois da seleção do perfil.
pub(crate) enum InterpreterLoad {
    Original,
    Tls,
    Linux(Strategy),
}

/// As reservas permanecem vivas até a volta cooperativa ou o término do filho.
/// Em falha, a ordem dos campos preserva a ordem inversa de aquisição.
pub(crate) struct PreparedProcess {
    stack: crate::platforms::memory::Reservation,
    #[cfg(feature = "vdso-clock-diagnostics")]
    vdso: Option<crate::platforms::memory::Reservation>,
    interpreter: LoadedImage,
    pie: LoadedImage,
    pub(crate) sp: usize,
    pub(crate) entry: usize,
}

impl PreparedProcess {
    pub(crate) fn load(
        main: &ProcessImage<'_>,
        interp: &ProcessImage<'_>,
        invocation: &Invocation<'_>,
        cooperative: bool,
        main_load: MainLoad,
        mode: InterpreterLoad,
        out: &mut impl Write,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let app = match main_load {
            MainLoad::Original => LoadedImage::map_segments(&main.segments, main.bytes)?,
            mode => {
                let tail = main
                    .segments
                    .last()
                    .expect("PT_LOAD admitido")
                    .page_range()
                    .1 as usize;
                let (code, image) = match mode {
                    MainLoad::Dalvik => (
                        crate::platforms::thread_pointer::prepare_dalvikvm(main.bytes, tail)?,
                        "dalvikvm64",
                    ),
                    MainLoad::ServiceManager => (
                        crate::platforms::thread_pointer::prepare(main.bytes, tail)?,
                        "servicemanager",
                    ),
                    MainLoad::Original => unreachable!(),
                };
                writeln!(
                    out,
                    "processo: {} acessos TLS de {image} adaptados na carga",
                    code.sites
                )?;
                LoadedImage::map_segments_with_code(&main.segments, &code.file, &code.stubs)?
            }
        };
        let load_start = std::time::Instant::now();
        let ld = if matches!(mode, InterpreterLoad::Original) {
            LoadedImage::map_segments(&interp.segments, interp.bytes)?
        } else {
            let tail = interp
                .segments
                .last()
                .expect("PT_LOAD admitido")
                .page_range()
                .1 as usize;
            let mut code = if let InterpreterLoad::Linux(tls) = mode {
                crate::platforms::thread_pointer::prepare_with(tls, interp.bytes, tail)?
            } else {
                crate::platforms::thread_pointer::prepare(interp.bytes, tail)?
            };
            if matches!(mode, InterpreterLoad::Linux(_)) {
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
        #[cfg(feature = "vdso-clock-diagnostics")]
        let vdso = matches!(mode, InterpreterLoad::Linux(_))
            .then(diagnostic_vdso::map)
            .transpose()?;
        let (stack, sp) = initial_stack::build(
            main,
            app.base(),
            ld.base(),
            invocation,
            cooperative,
            #[cfg(feature = "vdso-clock-diagnostics")]
            vdso.as_ref()
                .map(crate::platforms::memory::Reservation::base),
        )?;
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
                            (1 + invocation.stack_pages) * page
                                ..(2 + invocation.stack_pages) * page,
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
        Ok(Self {
            stack,
            #[cfg(feature = "vdso-clock-diagnostics")]
            vdso,
            interpreter: ld,
            pie: app,
            sp,
            entry,
        })
    }

    pub(crate) fn pie_base(&self) -> usize {
        self.pie.base()
    }
    pub(crate) fn interpreter_base(&self) -> usize {
        self.interpreter.base()
    }
    #[cfg(feature = "vdso-clock-diagnostics")]
    pub(crate) fn vdso_base(&self) -> Option<usize> {
        self.vdso
            .as_ref()
            .map(crate::platforms::memory::Reservation::base)
    }

    pub(crate) fn stack_base(&self) -> usize {
        self.stack.base()
    }

    pub(crate) fn release(self) -> Result<(), Box<dyn std::error::Error>> {
        self.pie.release()?;
        self.interpreter.release()?;
        self.stack.release()?;
        Ok(())
    }
}

/// Driver de conformidade da janela ARM64 fixada pelo backend. O endereço
/// emprestado só é executável durante o callback e exige a assinatura da fixture.
pub fn measure_thread_pointer<T>(bytes: &[u8], run: impl FnOnce(*const u8) -> T) -> io::Result<T> {
    crate::platforms::thread_pointer::measure_window(bytes, run)
}
