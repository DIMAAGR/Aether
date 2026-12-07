//! Medição das estratégias de TLS do convidado (AET-090). A estratégia é
//! escolhida antes da publicação RX; a padrão é [`Strategy::PRODUCTION`].
use super::{elf::ProcessImage, loader::LoadedImage};
use crate::platforms::thread_pointer;
use std::{io, time::Instant};

pub use crate::platforms::thread_pointer::Strategy;
#[cfg(feature = "tls-variants")]
pub use crate::platforms::thread_pointer::{Component, measure_component};

/// Executa `run` com a janela ARM64 fixada, adaptada pela estratégia. O
/// endereço emprestado só é executável durante o callback.
pub fn measure_window<T>(
    strategy: Strategy,
    bytes: &[u8],
    run: impl FnOnce(*const u8) -> T,
) -> io::Result<T> {
    thread_pointer::measure_window_with(strategy, bytes, run)
}

/// Executa `run(índice, entrada)` em `threads` threads ao mesmo tempo, cada
/// uma na própria sessão acoplada.
pub fn measure_window_threads<T: Send>(
    strategy: Strategy,
    bytes: &[u8],
    threads: usize,
    run: impl Fn(usize, *const u8) -> T + Sync,
) -> io::Result<Vec<T>> {
    thread_pointer::measure_window_threads(strategy, bytes, threads, run)
}

/// Resultado de uma carga do linker auditado.
#[derive(Clone, Copy, Debug)]
pub struct Load {
    /// Adaptação, mapeamento e publicação, em nanossegundos.
    pub nanos: u128,
    /// Sítios `mrs`/`msr` adaptados; zero na carga sem adaptação.
    pub sites: usize,
    /// Bytes da área auxiliar: pool de literais e stubs.
    pub stub_bytes: usize,
}

/// Carrega o linker com a estratégia pedida, ou sem adaptação quando
/// `strategy` é `None`, confere W^X e libera as reservas.
pub fn measure_load(strategy: Option<Strategy>, linker: &[u8]) -> io::Result<Load> {
    let image = ProcessImage::parse(linker).map_err(io::Error::other)?;
    if image.interpreter.is_some() {
        return Err(io::Error::other("o linker não declara intérprete"));
    }
    let start = Instant::now();
    let (loaded, sites, stub_bytes) = match strategy {
        None => (
            LoadedImage::map_segments(&image.segments, image.bytes).map_err(io::Error::other)?,
            0,
            0,
        ),
        Some(strategy) => {
            let tail = image
                .segments
                .last()
                .ok_or_else(|| io::Error::other("linker sem PT_LOAD"))?
                .page_range()
                .1 as usize;
            let code = crate::subsystems::linux::arch::aarch64_darwin::prepare_with(
                strategy,
                image.bytes,
                tail,
            )?;
            let loaded =
                LoadedImage::map_segments_with_code(&image.segments, &code.file, &code.stubs)
                    .map_err(io::Error::other)?;
            (loaded, code.sites, code.stubs.len())
        }
    };
    let nanos = start.elapsed().as_nanos();
    if loaded
        .regions()?
        .iter()
        .any(|r| r.effective_protection().violates_wx())
    {
        return Err(io::Error::other("linker carregado viola W^X"));
    }
    loaded.release().map_err(io::Error::other)?;
    Ok(Load {
        nanos,
        sites,
        stub_bytes,
    })
}
