//! Prova e medições do TLS adaptado (AET-014, AET-090). Usa o mesmo harness
//! pthread que produz as observações do kernel de referência.
//!
//! Uso: `differential tls-window [--rodadas N] [estratégia...]`. Sem
//! estratégias, mede todas as compiladas neste build. Cada linha `amostra`
//! traz o tempo bruto de um lote; a primeira rodada serve de aquecimento.
use super::root;
use aether::execution::tls::{self, Strategy};
use std::{
    ffi::{CStr, CString},
    io::Write,
    process::ExitCode,
    time::Instant,
};

const BATCH: u32 = 10_000;
const HOT: usize = 100_000;
const THREADS: usize = 4;
const SCENARIOS: [&str; 4] = ["controle", "independente", "leitura_escrita", "dependente"];

type Run = unsafe extern "C" fn(*const u8) -> i32;
type Bench = unsafe extern "C" fn(*const u8, u32, *mut u32) -> u64;
type Hot = unsafe extern "C" fn(usize, usize);

struct Fixture {
    window: &'static [u8],
    hot: &'static [u8],
    run: Run,
    bench: Bench,
}

impl Fixture {
    fn load() -> Fixture {
        let path = root().join("tests/fixtures/thread-pointer/build/libwindow.dylib");
        let path = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: dylib própria compilada pelo script. Cada símbolo é conferido
        // antes da conversão à assinatura de threads.c; o handle vive até o fim
        // do processo.
        unsafe {
            let handle = libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
            assert!(!handle.is_null(), "dylib da fixture ausente");
            let symbol = |name: &CStr| {
                let ptr = libc::dlsym(handle, name.as_ptr());
                assert!(!ptr.is_null(), "símbolo ausente: {name:?}");
                ptr
            };
            let code = |start: &CStr, end: &CStr, limit: usize| {
                let start = symbol(start).cast::<u8>();
                let len = (symbol(end) as usize)
                    .checked_sub(start as usize)
                    .filter(|n| (1..=limit).contains(n))
                    .unwrap();
                std::slice::from_raw_parts(start, len)
            };
            Fixture {
                window: code(c"tls_window", c"tls_window_end", 1024),
                hot: code(c"tls_hot", c"tls_hot_end", 256),
                run: std::mem::transmute::<*mut libc::c_void, Run>(symbol(c"run_window")),
                bench: std::mem::transmute::<*mut libc::c_void, Bench>(symbol(c"bench_window")),
            }
        }
    }
}

fn clock(code: *const u8, mode: usize) -> u128 {
    // SAFETY: código de window.S, original ou adaptado e vivo em RX, com a
    // assinatura de `tls_hot`.
    let hot = unsafe { std::mem::transmute::<*const u8, Hot>(code) };
    let now = Instant::now();
    // SAFETY: argumentos inteiros da assinatura; o modo está entre 0 e 3.
    unsafe { hot(HOT, mode) };
    now.elapsed().as_nanos()
}

fn flush() {
    std::io::stdout().flush().unwrap();
    // SAFETY: esvazia os buffers de stdio da dylib antes da próxima linha Rust.
    unsafe { libc::fflush(std::ptr::null_mut()) };
}

pub(super) fn run() -> ExitCode {
    let mut args = std::env::args().skip(2).peekable();
    let mut rounds = 8;
    if args.peek().map(String::as_str) == Some("--rodadas") {
        args.next();
        rounds = args
            .next()
            .and_then(|n| n.parse().ok())
            .expect("número de rodadas");
    }
    let mut strategies: Vec<Strategy> = args
        .map(|name| Strategy::from_name(&name).unwrap_or_else(|| panic!("estratégia: {name}")))
        .collect();
    if strategies.is_empty() {
        strategies = Strategy::ALL.to_vec();
    }
    let fixture = Fixture::load();
    let linker = std::fs::read(root().join("target/differential/bionic/linker64")).ok();
    let mut ok = true;

    // Prova de correção: duas threads, callback, suspensão e retomada.
    for &strategy in &strategies {
        println!("estrategia={} fase=janela", strategy.name());
        flush();
        // SAFETY: a janela adaptada vive em RX durante o callback.
        let status = tls::measure_window(strategy, fixture.window, |code| unsafe {
            (fixture.run)(code)
        })
        .expect("janela validada e liberada");
        flush();
        if status != 0 {
            eprintln!("{}: run_window devolveu {status}", strategy.name());
            ok = false;
        }
    }

    for round in 0..rounds {
        let mut order = strategies.clone();
        order.rotate_left(round % strategies.len());
        for &strategy in &order {
            let name = strategy.name();
            let original = fixture.window.as_ptr();
            let (o, od, a, ad) = tls::measure_window(strategy, fixture.window, |code| {
                let (mut od, mut ad) = (0, 0);
                // SAFETY: janelas original e adaptada vivas, assinatura de threads.c.
                let (o, a) = unsafe {
                    if round % 2 == 0 {
                        let o = (fixture.bench)(original, BATCH, &mut od);
                        (o, (fixture.bench)(code, BATCH, &mut ad))
                    } else {
                        let a = (fixture.bench)(code, BATCH, &mut ad);
                        ((fixture.bench)(original, BATCH, &mut od), a)
                    }
                };
                (o, od, a, ad)
            })
            .expect("janela de medição");
            println!(
                "amostra rodada={round} estrategia={name} cenario=janela iteracoes={BATCH} original_ns={o} adaptado_ns={a} divergencias_original={od} divergencias_adaptado={ad}"
            );
            // A janela adaptada não admite divergência; o controle nativo, sim (R01).
            if o == 0 || a == 0 || ad != 0 {
                eprintln!("{name}: medição da janela inválida ({o}, {a}, {ad})");
                ok = false;
            }
            let hot = fixture.hot.as_ptr();
            tls::measure_window(strategy, fixture.hot, |code| {
                for (mode, scenario) in SCENARIOS.iter().enumerate() {
                    let (o, a) = if round % 2 == 0 {
                        (clock(hot, mode), clock(code, mode))
                    } else {
                        let a = clock(code, mode);
                        (clock(hot, mode), a)
                    };
                    println!(
                        "amostra rodada={round} estrategia={name} cenario={scenario} iteracoes={HOT} original_ns={o} adaptado_ns={a}"
                    );
                }
            })
            .expect("janela quente");
            let hot_addr = hot as usize;
            let threads = tls::measure_window_threads(strategy, fixture.hot, THREADS, |_, code| {
                (clock(hot_addr as *const u8, 1), clock(code, 1))
            })
            .expect("janela concorrente");
            for (thread, (o, a)) in threads.into_iter().enumerate() {
                println!(
                    "amostra rodada={round} estrategia={name} cenario=concorrente thread={thread} iteracoes={HOT} original_ns={o} adaptado_ns={a}"
                );
            }
            if let Some(linker) = &linker {
                let (o, a) = if round % 2 == 0 {
                    let o = tls::measure_load(None, linker).expect("carga original");
                    (
                        o,
                        tls::measure_load(Some(strategy), linker).expect("carga adaptada"),
                    )
                } else {
                    let a = tls::measure_load(Some(strategy), linker).expect("carga adaptada");
                    (tls::measure_load(None, linker).expect("carga original"), a)
                };
                println!(
                    "amostra rodada={round} estrategia={name} cenario=carga iteracoes=1 original_ns={} adaptado_ns={} sitios={} bytes_auxiliares={}",
                    o.nanos, a.nanos, a.sites, a.stub_bytes
                );
            }
        }
        #[cfg(feature = "tls-variants")]
        for (scenario, component) in [
            ("quadro", tls::Component::Frame),
            ("acessor", tls::Component::Accessor),
            ("thunk", tls::Component::Thunk),
        ] {
            let ns = tls::measure_component(component, HOT as u64).as_nanos();
            println!(
                "amostra rodada={round} estrategia=componente cenario={scenario} iteracoes={HOT} adaptado_ns={ns}"
            );
        }
    }
    flush();
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
