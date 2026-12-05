//! Fronteira ARM64 no host, com outro callback e sem Android de referência.
mod common;

use aether::execution::abi::{Invocation, MixedIntegers};
use std::{cell::Cell, sync::Mutex};

static LOADER: Mutex<()> = Mutex::new(());

thread_local! { static CALLBACK: Cell<Option<i64>> = const { Cell::new(None) }; }

extern "C" fn subtract_one(value: i64) -> i64 {
    CALLBACK.set(Some(value));
    value.wrapping_sub(1)
}

fn invoke(symbol: &str, params: MixedIntegers) -> i64 {
    // A liberação consulta a lacuna pelo endereço. Outra chamada concorrente
    // no mesmo processo pode reutilizá-la depois do munmap.
    let _loader = LOADER.lock().unwrap();
    let mut report = Vec::new();
    let result = aether::runner::call(
        &common::artifact("elf-abi/build/libaether_abi.so"),
        symbol,
        Invocation::Mixed(params),
        &mut report,
    )
    .unwrap();
    assert!(
        String::from_utf8(report)
            .unwrap()
            .contains("nenhuma região restante no intervalo")
    );
    result
}

fn arguments() -> MixedIntegers {
    MixedIntegers {
        signed: -7,
        unsigned: 65535,
        words: [4294967299, -4, 5, -6, 7],
        callback: subtract_one,
        stack_signed: 0,
        stack_unsigned: 0,
    }
}

#[test]
fn full_width_callback_roundtrip() {
    let result = invoke("aether_abi_mix", arguments());
    assert_eq!(CALLBACK.take(), Some(21475033162));
    assert_eq!(result, 73);
}

#[test]
fn independent_stack_slots_and_narrow_return() {
    let mut args = arguments();
    args.stack_signed = -128;
    for (bits, expected) in [(0x7fff, 32767), (0x8000, -32768), (0xffff, -1)] {
        args.stack_unsigned = bits;
        assert_eq!(invoke("aether_abi_low16", args), expected);
    }
    assert_eq!(CALLBACK.take(), None);
}
