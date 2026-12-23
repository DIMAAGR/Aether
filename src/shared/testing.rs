//! Apoio aos testes unitários que exigem um processo próprio.
use std::process::Output;

const CHILD: &str = "AETHER_ISOLATED_TEST";

/// Executa `body` num processo filho em que só esse teste roda. Serve às provas
/// que dependem de nenhuma outra thread mapear memória, como a conferência do
/// kernel depois de um `munmap`: no processo compartilhado do libtest, outro
/// teste pode receber o mesmo intervalo virtual logo após a liberação.
/// `module` é o `module_path!()` do teste e `name`, o nome da função.
pub(crate) fn isolated(module: &str, name: &str, body: impl FnOnce()) {
    let Some(output) = isolated_output(module, name, body) else {
        return;
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{module}::{name} falhou no processo isolado:\n{stdout}\n{stderr}"
    );
    // Um filtro que não encontra o teste também termina com sucesso.
    assert!(
        stdout.contains("test result: ok. 1 passed"),
        "{module}::{name} não executou no processo isolado:\n{stdout}"
    );
}

/// Executa o corpo no filho e devolve ao pai a saída e o status de término.
pub(crate) fn isolated_output(module: &str, name: &str, body: impl FnOnce()) -> Option<Output> {
    // O libtest nomeia os testes sem o nome do crate.
    let path = module
        .split_once("::")
        .map(|(_, path)| path)
        .expect("caminho do módulo de testes");
    let test = format!("{path}::{name}");
    if std::env::var_os(CHILD).is_some_and(|current| current == test.as_str()) {
        body();
        return None;
    }
    let output = crate::platforms::process::sealed(std::env::current_exe().unwrap())
        .args([test.as_str(), "--exact", "--test-threads=1"])
        .env(CHILD, &test)
        .output()
        .unwrap_or_else(|error| panic!("falha ao executar ou recolher {test}: {error}"));
    Some(output)
}

/// Waits for what the end of a channel or lock causes. A process that another
/// test starts holds the descriptors of this one between fork and exec, so
/// that end may come after the `drop`. A real leak lasts as long as the child
/// and still fails.
#[track_caller]
pub(crate) fn eventually(mut reached: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !reached() {
        assert!(
            std::time::Instant::now() < deadline,
            "o descritor continua aberto em outro processo"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
