use super::*;
use crate::platforms::memory::{Protection, Reservation, page_size};
use crate::shared::testing::isolated;
std::arch::global_asm!(include_str!("check.S"));
std::arch::global_asm!(include_str!("probe.S"));
unsafe extern "C" {
    fn aether_tls_check() -> usize;
    static aether_tls_check_end: u8;
    fn aether_tls_snapshot(before: *mut u64, after: *mut u64);
    static aether_tls_snapshot_end: u8;
    fn aether_probe_spin(expected: usize, iterations: usize) -> usize;
    static aether_probe_spin_end: u8;
}

/// Bytes de uma função própria delimitada por dois símbolos de Assembly.
fn function(start: usize, end: usize) -> &'static [u8] {
    assert!(end > start && end - start < page_size());
    // SAFETY: os símbolos delimitam instruções do próprio binário, que vivem
    // até o fim do processo.
    unsafe { std::slice::from_raw_parts(start as *const u8, end - start) }
}

/// Publica a função adaptada em RX. As provas que liberam a reserva rodam em
/// processo isolado: a conferência posterior ao `munmap` exige que nenhuma
/// outra thread mapeie memória no intervalo.
fn publish(strategy: Strategy, code: &[u8]) -> Reservation {
    let page = page_size();
    let plan = Plan::resolve(strategy).unwrap();
    let adapted = encode(code, 0..code.len(), page, None, &plan).unwrap();
    assert!(adapted.stubs.len() <= page);
    let mut image = Reservation::new(2 * page).unwrap();
    image
        .load(0..page, 0, &adapted.file, Protection::ReadExecute)
        .unwrap();
    if !adapted.stubs.is_empty() {
        image
            .load(
                page..2 * page,
                page,
                &adapted.stubs,
                Protection::ReadExecute,
            )
            .unwrap();
    }
    image
}

fn set_cell(value: usize) {
    // SAFETY: célula TLV desta thread, acessada só por ela.
    unsafe { cell().write(value) }
}

fn get_cell() -> usize {
    // SAFETY: célula TLV desta thread, acessada só por ela.
    unsafe { cell().read() }
}

#[test]
fn preserves_live_registers_and_resets_nested_session() {
    isolated(
        module_path!(),
        "preserves_live_registers_and_resets_nested_session",
        || {
            let code = function(
                aether_tls_check as *const () as usize,
                &raw const aether_tls_check_end as usize,
            );
            for &strategy in Strategy::ALL {
                let image = publish(strategy, code);
                in_session(|| {
                    set_cell(73);
                    in_session(|| {
                        assert_eq!(get_cell(), 0);
                        // SAFETY: instruções da fixture própria, assinatura e
                        // retorno de check.S, imagem viva em RX. A função só usa a
                        // sua pilha e TLS.
                        let result = unsafe {
                            std::mem::transmute::<usize, unsafe extern "C" fn() -> usize>(
                                image.base(),
                            )()
                        };
                        assert_eq!(result, 114, "{strategy:?}");
                        assert_eq!(get_cell(), 41, "{strategy:?}");
                    });
                    assert_eq!(get_cell(), 73, "{strategy:?}");
                });
                image.release().unwrap();
            }
        },
    );
}

#[test]
fn preserves_full_simd_status_and_general_registers_for_xzr() {
    isolated(
        module_path!(),
        "preserves_full_simd_status_and_general_registers_for_xzr",
        || {
            let code = function(
                aether_tls_snapshot as *const () as usize,
                &raw const aether_tls_snapshot_end as usize,
            );
            for &strategy in Strategy::ALL {
                let image = publish(strategy, code);
                let mut before = [0u64; 100];
                let mut after = [0u64; 100];
                in_session(|| {
                    set_cell(123);
                    // SAFETY: os dois buffers exclusivos têm os 800 bytes escritos
                    // pela fixture. Código e stubs ficam vivos durante toda a chamada.
                    unsafe {
                        std::mem::transmute::<usize, unsafe extern "C" fn(*mut u64, *mut u64)>(
                            image.base(),
                        )(before.as_mut_ptr(), after.as_mut_ptr());
                    }
                    assert_eq!(before, after, "{strategy:?}");
                    assert_eq!(before[98] & (3 << 22), 1 << 22);
                    assert_ne!(before[99] & (1 << 27), 0);
                    assert_eq!(get_cell(), 0, "{strategy:?}");
                });
                image.release().unwrap();
            }
        },
    );
}

// Cada caso de probe.S tem um símbolo de início e outro de fim.
macro_rules! probe_cases {
    ($($name:ident = $end:literal: $read:expr, $reg:expr;)*) => {
        unsafe extern "C" {
            $(
                fn $name(before: *mut u64, after: *mut u64);
            )*
        }
        fn probes() -> Vec<(usize, usize, bool, u32)> {
            mod ends {
                unsafe extern "C" {
                    $(
                        #[link_name = $end]
                        pub(super) static $name: u8;
                    )*
                }
            }
            vec![$((
                $name as *const () as usize,
                &raw const ends::$name as usize,
                $read,
                $reg,
            )),*]
        }
    };
}

probe_cases! {
    aether_probe_mrs_x0 = "aether_probe_mrs_x0_end": true, 0;
    aether_probe_mrs_x1 = "aether_probe_mrs_x1_end": true, 1;
    aether_probe_mrs_x8 = "aether_probe_mrs_x8_end": true, 8;
    aether_probe_mrs_x9 = "aether_probe_mrs_x9_end": true, 9;
    aether_probe_mrs_x15 = "aether_probe_mrs_x15_end": true, 15;
    aether_probe_mrs_x16 = "aether_probe_mrs_x16_end": true, 16;
    aether_probe_mrs_x17 = "aether_probe_mrs_x17_end": true, 17;
    aether_probe_mrs_x19 = "aether_probe_mrs_x19_end": true, 19;
    aether_probe_mrs_x21 = "aether_probe_mrs_x21_end": true, 21;
    aether_probe_mrs_x28 = "aether_probe_mrs_x28_end": true, 28;
    aether_probe_mrs_x29 = "aether_probe_mrs_x29_end": true, 29;
    aether_probe_mrs_x30 = "aether_probe_mrs_x30_end": true, 30;
    aether_probe_mrs_xzr = "aether_probe_mrs_xzr_end": true, 31;
    aether_probe_msr_x0 = "aether_probe_msr_x0_end": false, 0;
    aether_probe_msr_x8 = "aether_probe_msr_x8_end": false, 8;
    aether_probe_msr_x16 = "aether_probe_msr_x16_end": false, 16;
    aether_probe_msr_x17 = "aether_probe_msr_x17_end": false, 17;
    aether_probe_msr_x21 = "aether_probe_msr_x21_end": false, 21;
    aether_probe_msr_x30 = "aether_probe_msr_x30_end": false, 30;
    aether_probe_msr_xzr = "aether_probe_msr_xzr_end": false, 31;
}

#[test]
fn every_destination_and_source_keeps_the_abi() {
    isolated(
        module_path!(),
        "every_destination_and_source_keeps_the_abi",
        || {
            const TP: u64 = 0x7e57_0000_1234_5678;
            for &strategy in Strategy::ALL {
                for (start, end, read, reg) in probes() {
                    let image = publish(strategy, function(start, end));
                    let mut before = [0u64; 100];
                    let mut after = [0u64; 100];
                    let cell = in_session(|| {
                        set_cell(TP as usize);
                        // SAFETY: caso de probe.S com a assinatura declarada, imagem
                        // viva em RX e buffers exclusivos de 800 bytes.
                        unsafe {
                            std::mem::transmute::<usize, unsafe extern "C" fn(*mut u64, *mut u64)>(
                                image.base(),
                            )(before.as_mut_ptr(), after.as_mut_ptr());
                        }
                        get_cell() as u64
                    });
                    let case = format!("{strategy:?} {} x{reg}", if read { "mrs" } else { "msr" });
                    let mut expected = before;
                    if read && reg != 31 {
                        expected[reg as usize] = TP;
                    }
                    assert_eq!(after, expected, "{case}");
                    let written = match (read, reg) {
                        (true, _) => TP,
                        (false, 31) => 0,
                        (false, _) => before[reg as usize],
                    };
                    assert_eq!(cell, written, "{case}");
                    // Padrões conferidos: NZCV com N e C, FPCR RP e FPSR QC.
                    assert_eq!(before[97] >> 28, 0xa, "{case}");
                    image.release().unwrap();
                }
            }
        },
    );
}

#[test]
fn concurrent_threads_read_only_their_own_cell() {
    isolated(
        module_path!(),
        "concurrent_threads_read_only_their_own_cell",
        || {
            let code = function(
                aether_probe_spin as *const () as usize,
                &raw const aether_probe_spin_end as usize,
            );
            for &strategy in Strategy::ALL {
                let image = publish(strategy, code);
                let entry = image.base();
                let mismatches: Vec<usize> = std::thread::scope(|scope| {
                    let handles: Vec<_> = (0..4)
                        .map(|index| {
                            scope.spawn(move || {
                                in_session(|| {
                                    let value = 0x1000 * (index + 1);
                                    set_cell(value);
                                    // SAFETY: laço de probe.S, imagem viva em RX
                                    // até o fim do escopo das threads.
                                    let spin = unsafe {
                                        std::mem::transmute::<
                                            usize,
                                            unsafe extern "C" fn(usize, usize) -> usize,
                                        >(entry)
                                    };
                                    // SAFETY: argumentos inteiros da assinatura acima.
                                    let wrong = unsafe { spin(value, 200_000) };
                                    assert_eq!(get_cell(), value);
                                    wrong
                                })
                            })
                        })
                        .collect();
                    handles.into_iter().map(|h| h.join().unwrap()).collect()
                });
                assert_eq!(mismatches, [0, 0, 0, 0], "{strategy:?}");
                image.release().unwrap();
            }
        },
    );
}

#[test]
fn refuses_unknown_images_and_unreachable_stubs() {
    assert!(prepare(&MRS.to_le_bytes(), 16384).is_err());
    assert!(branch(0, 1 << 27).is_err());
    assert!(branch(0, 3).is_err());
}

#[test]
fn production_strategy_rewrites_mrs_xzr_without_a_stub() {
    let plan = Plan::resolve(Strategy::PRODUCTION).unwrap();
    let code = [MRS | 31, NOP].map(u32::to_le_bytes).concat();
    let adapted = encode(&code, 0..8, 16, None, &plan).unwrap();
    assert_eq!(adapted.sites, 1);
    assert_eq!(&adapted.file[..4], &NOP.to_le_bytes());
    assert_eq!(adapted.stubs, plan.pool());
}

#[test]
fn stub_area_ends_aligned_for_appended_literals() {
    // Um único `mrs x21` gera 16 bytes de pool e 44 de stub, 60 no total.
    let code = (MRS | 21).to_le_bytes();
    let plan = Plan::resolve(Strategy::Tlv).unwrap();
    let adapted = encode(&code, 0..4, 16, None, &plan).unwrap();
    assert_eq!(adapted.stubs.len(), 64);
    assert_eq!(&adapted.stubs[60..], &NOP.to_le_bytes());
}

#[test]
fn branches_to_lower_private_reservation_preserve_tls() {
    isolated(
        module_path!(),
        "branches_to_lower_private_reservation_preserve_tls",
        || {
            let text = function(
                aether_tls_check as *const () as usize,
                &raw const aether_tls_check_end as usize,
            );
            let page = page_size();
            let plan = Plan::resolve(Strategy::PRODUCTION).unwrap();
            let adapted = adaptation::encode_at(text, 0..text.len(), page, 0, None, &plan).unwrap();
            assert!(adapted.stubs.len() <= page);
            let mut image = Reservation::new(2 * page).unwrap();
            image
                .load(0..page, 0, &adapted.stubs, Protection::ReadExecute)
                .unwrap();
            image
                .load(page..2 * page, page, &adapted.file, Protection::ReadExecute)
                .unwrap();
            in_session(|| {
                // SAFETY: live RX mapping of check.S with its original C ABI.
                // Its private TLV code is on the preceding page.
                let result = unsafe {
                    std::mem::transmute::<usize, unsafe extern "C" fn() -> usize>(
                        image.base() + page,
                    )()
                };
                assert_eq!(result, 114);
                assert_eq!(get_cell(), 41);
            });
            assert!(
                adaptation::encode_at(text, 0..text.len(), (1 << 27) + page, 0, None, &plan)
                    .is_err()
            );
        },
    );
}
