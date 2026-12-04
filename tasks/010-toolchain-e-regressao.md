# AET-010 — Tornar as provas Rust e ELF reproduzíveis

**Estado** — Concluída em 4 de dezembro de 2026.

**Dependências** — [AET-003](003-validacao-cli.md) e [AET-005](005-suite-diferencial.md).

- [x] Executar a sequência registrada num checkout limpo com as versões declaradas.
- [x] Verificar a admissão, as falhas do runner e a baseline M00. Registrar a plataforma das medições.

## Como reproduzir

Execute `tests/verify.sh` na máquina macOS ARM64 para a verificação convencional. O script confere a toolchain de certificação, executa rustfmt, reconstrói e verifica todas as fixtures, roda Clippy em todos os alvos com avisos tratados como erros e chama o contador de testes do Cargo. As operações do Cargo usam o `Cargo.lock` versionado. O JSON convencional fica em `target/differential/correctness.json`. [Comando headless](../tests/verify.sh) · [Lock do Cargo](../Cargo.lock)

Com o AVD preparado, `tests/verify.sh --android` executa também a suíte diferencial. O driver inicia ou reaproveita o AVD, confere a identidade, a granularidade e os hashes da imagem, compila o runner de referência e compara os mesmos artefatos. O relatório fica em `target/differential/resultado.json`. Um arquivo de imagem ausente faz a verificação de hash falhar. No controle negativo desta entrega, o SDK temporário omitia apenas `system.img` e a conferência falhou antes de executar a suíte. [Preparação do AVD](../tests/differential/README.md) · [Referência fixada](../tests/differential/reference.lock)

### Ambiente medido

| Componente | Versão e função na prova |
| --- | --- |
| Host | macOS 27.0 (26A428), arm64, página de 16 384 bytes. Os ELF executaram diretamente no processo filho do Mac. |
| Rust | rustc 1.100.1 (`20ddd0171`), Cargo 1.100.1 (`3acc79c0c`), alvo `aarch64-apple-darwin`, componentes rustfmt e Clippy. O MSRV declarado no pacote é 1.85. |
| Ferramentas Apple | Command Line Tools com Apple Clang 21.0.0 (`clang-2100.3.34.2`) e SDK macOS 27.0. |
| Build dos ELF | NDK r28c, revisão 28.2.13676358, Clang 19.0.1. O build fixa o alvo Android ARM64 API 35 e o alinhamento de cada fixture. |
| Build do APK | Plataforma android-35 revisão 2, build-tools 36.1.0 e JDK 25 (`javac --release 11`). O empacotamento usa zip, unzip, shasum e zipalign. |
| Automação e referência | Python 3.11.6, platform-tools 36.0.0, Android Emulator 36.1.9 e imagem API 35 ARM64 de 16 KiB, revisão 5. |

O SDK é procurado em `ANDROID_HOME` ou em `~/Library/Android/sdk`. `ANDROID_NDK_HOME` permite indicar o NDK explicitamente. Para preparar o Rust com rustup, instale a versão certificada e selecione-a apenas para a execução, se a toolchain ativa diferir.

```sh
rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
RUSTUP_TOOLCHAIN=1.100.1 tests/verify.sh --android
```

### Repetição a partir de zero

Em um repositório que contenha a revisão testada, a sequência abaixo cria um clone separado. O cache Cargo, as saídas compiladas, as fixtures e os relatórios começam vazios. A primeira execução precisa obter as dependências do Cargo. O SDK, as ferramentas instaladas e o AVD são pré-requisitos do host.

```sh
lab=$(mktemp -d)
git clone --no-local . "$lab/aether"
git -C "$lab/aether" checkout --detach 8074bf7
(
    cd "$lab/aether" || exit 1
    export CARGO_HOME="$lab/cargo-cache" CARGO_TARGET_DIR="$lab/aether/target"
    tests/verify.sh --android
)
```

## Evidência da execução

A revisão `8074bf7` passou nessa configuração com ambiente de shell reduzido, cache Cargo inicialmente vazio, fixtures reconstruídas e o AVD de referência já em execução. Foram aprovados **95 de 95 testes convencionais**. Os casos existentes confirmaram saída 3 e diagnóstico antes do mapeamento para entradas inválidas e saída 5 após SIGTRAP no filho. O teste adicional verificou o caminho de timeout do supervisor com um processo finito e confirmou via `waitpid` que o filho já havia sido recolhido. É uma regressão do supervisor no host. [Contagem e plataforma](../tests/differential/resultados/aet-010-correctness.json) · [Testes da CLI](../tests/cli.rs) · [Teste do supervisor](../src/core/app/supervisor.rs)

| Indicador | AET-009 | AET-010 |
| --- | ---: | ---: |
| Testes convencionais aprovados / descobertos | 94/94 | 95/95 |
| Equivalência no escopo suportado | 32/36 | 32/36 (88,9%) |
| Equivalência diferencial geral | 40/48 | 40/48 (83,3%) |
| Casos diferenciais executados | 48/48 | 48/48 |
| Conformidade de segurança | 9/9 | 9/9 |
| Classificações esperadas | 48/48 | 48/48 |

Os 48 casos conservaram hashes, resultados, regiões, estados de liberação e classificações da AET-009. O runner Android reconstruído também conservou o SHA-256. O Native Probe devolveu 42 a partir do APK nos dois ambientes. Permanecem sete diferenças conhecidas e uma divergência de diagnóstico. [Execução AET-010](../tests/differential/resultados/aet-010-android15-16k.json) · [Comparação AET-009](../tests/differential/resultados/aet-009-android15-16k.json) · [Baseline M00](../docs/engineering/baseline-m00.md)

A sequência aprovada segue para [AET-011](011-entrada-processo-elf.md), depois [AET-012](012-bionic-e-linker.md). A [AET-013](013-namespaces-linker.md) entra se a fixture exigir isolamento por namespace, antes da [AET-014](014-tls-e-registros.md).
