use super::{HOT, Strategy, WINDOW, adapt_image, in_session, sha256_hex};
use std::io;

/// Janela própria publicada em RX com a estratégia pedida.
struct Window {
    memory: crate::platforms::memory::Reservation,
}

impl Window {
    fn publish(strategy: Strategy, bytes: &[u8]) -> io::Result<Window> {
        use crate::platforms::memory::{Protection, Reservation, page_size};
        let identity = sha256_hex(bytes);
        if !matches!(identity.as_str(), WINDOW | HOT) {
            return Err(io::Error::other("janela ARM64 desconhecida"));
        }
        let page = page_size();
        let adapted = adapt_image(bytes, 0..bytes.len(), page, None, strategy)?;
        let mut memory = Reservation::new(2 * page)?;
        memory.load(0..page, 0, &adapted.file, Protection::ReadExecute)?;
        memory.load(
            page..2 * page,
            page,
            &adapted.stubs,
            Protection::ReadExecute,
        )?;
        // Em MAP_JIT o kernel relata `rwx`; a efetiva por thread tem de ser RX.
        let regions = memory.regions()?;
        if regions.is_empty()
            || regions.iter().any(|r| {
                let effective = r.effective_protection();
                !effective.execute || effective.write
            })
        {
            return Err(io::Error::other("janela de TLS sem proteção RX"));
        }
        Ok(Window { memory })
    }

    fn entry(&self) -> *const u8 {
        self.memory.base() as *const u8
    }
}

/// Mantém a imagem própria viva até o fim de todos os callbacks da medição.
pub(crate) fn measure_window<T>(bytes: &[u8], run: impl FnOnce(*const u8) -> T) -> io::Result<T> {
    measure_window_with(Strategy::PRODUCTION, bytes, run)
}

pub(crate) fn measure_window_with<T>(
    strategy: Strategy,
    bytes: &[u8],
    run: impl FnOnce(*const u8) -> T,
) -> io::Result<T> {
    let window = Window::publish(strategy, bytes)?;
    let result = in_session(|| run(window.entry()));
    window.memory.release()?;
    Ok(result)
}

/// Executa `run` em `threads` threads, cada uma acoplada à própria sessão.
/// A janela é liberada depois que todas terminam.
pub(crate) fn measure_window_threads<T: Send>(
    strategy: Strategy,
    bytes: &[u8],
    threads: usize,
    run: impl Fn(usize, *const u8) -> T + Sync,
) -> io::Result<Vec<T>> {
    let window = Window::publish(strategy, bytes)?;
    let entry = window.entry() as usize;
    let results = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|index| {
                let run = &run;
                scope.spawn(move || in_session(|| run(index, entry as *const u8)))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("thread da medição"))
            .collect()
    });
    window.memory.release()?;
    Ok(results)
}
