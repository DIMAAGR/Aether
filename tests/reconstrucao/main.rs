//! Public contract checks for AET-241. No legacy discovery, device, or suite
//! runner lives here. The controller checks the compiled names separately.
#![forbid(unsafe_code)]

#[path = "abi_convidada.rs"]
mod reconstrucao_abi;
#[path = "adaptadores_comuns.rs"]
mod reconstrucao_adaptadores;
#[path = "admissao_identidade.rs"]
mod reconstrucao_admissao;
#[path = "autoridades_android.rs"]
mod reconstrucao_autoridades;
#[path = "bases_core.rs"]
mod reconstrucao_core;
#[path = "apresentacao_controle.rs"]
mod reconstrucao_display;
#[path = "governanca_arquitetural.rs"]
mod reconstrucao_governanca;
#[path = "recursos_host.rs"]
mod reconstrucao_host;
#[path = "preservacao_isolamento.rs"]
mod reconstrucao_isolamento;
#[path = "perfil_controles.rs"]
mod reconstrucao_perfil;
#[path = "ciclo_sessao.rs"]
mod reconstrucao_sessao;
#[path = "perfil_hierarquico.rs"]
mod reconstrucao_telemetria;

/// Only side-effect-free parser operations should use this helper. The
/// process receives no caller environment or interactive input.
fn cli(args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_aether"))
        .env_clear()
        .args(args)
        .output()
        .unwrap()
}
