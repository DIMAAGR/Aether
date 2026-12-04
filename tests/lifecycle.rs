//! Inicializadores e finalizadores de bibliotecas ELF (AET-068), sem emulador.
mod common;

use aether::execution::abi::{HostCallback, Invocation};
use aether::runner;
use common::artifact;
use std::sync::Mutex;

static STEPS: Mutex<Vec<i64>> = Mutex::new(Vec::new());

extern "C" fn finalizer(step: i64) -> i64 {
    STEPS.lock().unwrap().push(step);
    step
}

fn consumer() -> std::path::PathBuf {
    artifact("elf-lifecycle/build/libaether_provider.so");
    artifact("elf-lifecycle/build/libaether_lifecycle.so")
}

#[test]
fn runs_initializers_in_dependency_order_and_finalizers_in_reverse() {
    let mut report = Vec::new();
    let result = runner::call(
        &consumer(),
        "aether_lifecycle",
        Invocation::Callback(HostCallback(finalizer)),
        &mut report,
    )
    .unwrap();
    // Provedor (1) antes do consumidor (2, 3), todos com argc, argv e envp.
    assert_eq!(result, 123);
    // DT_FINI_ARRAY do consumidor em ordem inversa (4, 5), depois o provedor (6).
    assert_eq!(*STEPS.lock().unwrap(), [4, 5, 6]);
    let report = String::from_utf8(report).unwrap();
    let order: Vec<_> = report
        .lines()
        .filter(|l| {
            l.contains("inicializadores:")
                || l.contains("finalizadores:")
                || l.starts_with("chamada:")
                || l.contains("liberados")
        })
        .collect();
    assert_eq!(
        order,
        [
            "provedor | inicializadores: 1",
            "inicializadores: 2",
            "chamada: aether_lifecycle(callback)",
            "finalizadores: 2",
            "provedor | finalizadores: 1",
            "provedor | mapeamentos liberados: 65536 bytes, nenhuma região restante no intervalo",
            "mapeamentos liberados: 65536 bytes, nenhuma região restante no intervalo",
        ]
    );
}

#[test]
fn rejects_an_initializer_outside_executable_code_before_mapping() {
    let mut bytes = std::fs::read(consumer()).unwrap();
    // Addend da primeira R_AARCH64_RELATIVE de DT_INIT_ARRAY (.rela.dyn em
    // 0x358): passa a apontar para o próprio array, em dados.
    assert_eq!(
        u64::from_le_bytes(bytes[0x358..0x360].try_into().unwrap()),
        0x84a0
    );
    bytes[0x368..0x370].copy_from_slice(&0x84a0u64.to_le_bytes());
    let mut report = Vec::new();
    let error = runner::call_image(
        "mutado",
        &bytes,
        "aether_lifecycle",
        Invocation::Int64(&[0]),
        &mut report,
    )
    .unwrap_err();
    assert_eq!(error.class(), aether::FailureClass::Rejected);
    assert!(
        error
            .to_string()
            .contains("DT_INIT_ARRAY aponta para 0x84a0"),
        "{error}"
    );
    let report = String::from_utf8(report).unwrap();
    assert!(!report.contains("mapeamento:") && !report.contains("inicializadores"));
}
