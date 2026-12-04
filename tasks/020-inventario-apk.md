# AET-020 — Inspecionar manifesto, DEX e ABIs de um APK

**Estado** — Concluída em 4 de dezembro de 2026.  
**Dependências** — [AET-003](003-validacao-cli.md).

## Entrega

Expor pela CLI o inventário estático de um APK próprio.

## Critérios de conclusão

- [x] Reportar pacote, Activity inicial quando presente, arquivos DEX e ABIs nativas da fixture.
- [x] Validar limites de leitura e extração com entradas truncadas, duplicadas ou com caminhos inválidos.

## Resultado

`aether inspect <app.apk>` lê o APK uma vez, valida o ZIP inteiro e só então extrai em memória o manifesto, os DEX e as bibliotecas nativas. Nada é executado nem gravado em disco.

```text
$ ./target/debug/aether inspect tests/fixtures/probe-apk/build/probe.apk
APK: tests/fixtures/probe-apk/build/probe.apk (18619 bytes)
sha256: f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154
ZIP: 4 entradas validadas (caminhos, duplicatas, sobreposição e limites)
pacote: dev.aether.probe
versão: 1 (1.0)
SDK: mínimo 35, alvo 35
Activity inicial: dev.aether.probe.MainActivity
Activities declaradas: 1
DEX: classes.dex (632 bytes, versão 039, 1 classe(s), Adler-32 conferido)
ABIs nativas: arm64-v8a
  lib/arm64-v8a/libprobe.so: 1960 bytes, sem compressão, dados em 0x4000 (alinhados a 16 KiB)
    sha256: b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20
inspeção estática: nenhum código do APK foi executado
```

A fixture é o [APK de teste](../tests/fixtures/probe-apk/README.md), montado com o Android SDK a partir de um manifesto, uma Activity vazia e o `libprobe.so` da [AET-065](065-native-probe-42.md). O hash da biblioteca empacotada é o mesmo do artefato isolado.

| Parte | Implementação |
| --- | --- |
| ZIP | [`shared::codecs::zip`](../src/shared/codecs/zip/mod.rs). Exige o fim do diretório central no fim do arquivo e confere cada entrada do diretório central contra o cabeçalho local. Rejeita truncamento, nomes duplicados, caminhos absolutos ou com `..`, `.`, `\`, NUL ou componente vazio, nomes não UTF-8 e entradas sobrepostas. Também rejeita ZIP64, criptografia, vários discos e métodos além de `stored` e `deflate`. A extração confere o tamanho declarado e o CRC-32, e a descompressão para no tamanho declarado. |
| Manifesto | [`android::package::axml`](../src/subsystems/android/package/axml.rs) lê o XML binário conferindo cada chunk contra o chunk pai. [`manifest`](../src/subsystems/android/package/manifest.rs) reconhece atributos `android:` pelo identificador de recurso, como o PackageParser, e resolve a Activity com `MAIN` e `LAUNCHER`. |
| DEX | [`dex`](../src/subsystems/android/package/dex.rs) confere assinatura, versão, ordem de bytes, `file_size` e a soma Adler-32. A assinatura SHA-1 do cabeçalho não é conferida. |
| Limites | APK até 256 MiB, manifesto até 4 MiB, cada DEX ou biblioteca até 64 MiB, até 65.535 entradas e 256 MiB extraídos por inspeção. |

### Casos de rejeição verificados

Os testes em [tests/inspect.rs](../tests/inspect.rs) passam pela CLI. Cada caso abaixo termina com código 3 e sem inventário parcial.

| Entrada | Diagnóstico |
| --- | --- |
| APK truncado em 0, 100, metade e último byte | `erro: zip: truncado` |
| Duas entradas `lib/arm64-v8a/libprobe.so` | `erro: zip: entrada duplicada` |
| APK real com a biblioteca renomeada para `../arm64-v8a//libprobe.so`, caminho absoluto, `\` e `..` | `erro: zip: caminho inválido` |
| Manifesto de 5 MiB que comprime para poucos KiB | `erro: zip: limite` |
| Sem `AndroidManifest.xml` ou com manifesto em texto | `erro: manifesto: …` |

Os testes de unidade cobrem também sobreposição de entradas, CRC-32 errado, deflate que produziria mais que o declarado, ZIP criptografado ou com método não suportado, chunks AXML fora dos limites e o cabeçalho DEX.

### Configuração

| Item | Valor |
| --- | --- |
| Host | macOS 27.0 (26A428), Apple Silicon |
| Toolchain | Rust e Cargo 1.100.1. Dependências `libc` 0.2.191, `sha2` 0.11.0 e `miniz_oxide` 0.9.1 |
| Android SDK | build-tools 36.1.0, plataforma `android-35`, JDK 25 (`javac --release 11`) |
| Verificação | `cargo fmt --check`, `cargo clippy --all-targets` sem avisos e `cargo test --all-targets` com 48 testes, a partir de fixtures regeneradas |

### Limitações

- A inspeção é estática. `extractNativeLibs`, permissões, serviços e recursos ainda não são relatados. A distinção entre estado verificado, incompatível e indeterminado fica com a [AET-021](021-diagnostico-doctor.md).
- A assinatura do APK (esquemas v1 a v4) não é verificada.
- A análise roda no processo da CLI, em Rust seguro e com limites. Isolar a inspeção em processo filho só será necessário se a análise passar a envolver código nativo ou terceiros.

[Referência de escopo](../docs/research/art.md#ordem-das-provas)

### Revisão para o M03

Os oito testes de integração de `inspect` passaram com o APK e o Native Probe da baseline, incluindo truncamento, entradas duplicadas, caminhos inválidos, limites de extração, manifesto e a identificação do DEX e do ELF. Os nove testes de `probe` também passaram, incluindo a execução do símbolo da fixture empacotada e a rejeição por fase e símbolo. O `doctor` usa o mesmo inventário e recebe os bytes das bibliotecas durante uma única extração, dentro dos limites existentes. [Diagnóstico do M03](021-diagnostico-doctor.md) · [Testes de inventário](../tests/inspect.rs) · [Testes de execução](../tests/probe.rs)
