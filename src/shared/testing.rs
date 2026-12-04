//! Apoio aos testes unitários que exigem um processo próprio.
use std::process::Command;

const CHILD: &str = "AETHER_ISOLATED_TEST";

/// Executa `body` num processo filho em que só esse teste roda. Serve às provas
/// que dependem de nenhuma outra thread mapear memória, como a conferência do
/// kernel depois de um `munmap`: no processo compartilhado do libtest, outro
/// teste pode receber o mesmo intervalo virtual logo após a liberação.
/// `module` é o `module_path!()` do teste e `name`, o nome da função.
pub(crate) fn isolated(module: &str, name: &str, body: impl FnOnce()) {
    // O libtest nomeia os testes sem o nome do crate.
    let path = module
        .split_once("::")
        .map(|(_, path)| path)
        .expect("caminho do módulo de testes");
    let test = format!("{path}::{name}");
    if std::env::var_os(CHILD).is_some_and(|current| current == test.as_str()) {
        body();
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args([test.as_str(), "--exact", "--test-threads=1"])
        .env(CHILD, &test)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{test} falhou no processo isolado:\n{stdout}\n{stderr}"
    );
    // Um filtro que não encontra o teste também termina com sucesso.
    assert!(
        stdout.contains("test result: ok. 1 passed"),
        "{test} não executou no processo isolado:\n{stdout}"
    );
}
