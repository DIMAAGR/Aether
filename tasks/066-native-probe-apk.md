# AET-066 — Extrair e executar o Native Probe a partir de um APK

**Estado** — Concluída em 4 de dezembro de 2026.

**Dependências** — [AET-065](065-native-probe-42.md) e [AET-020](020-inventario-apk.md).

## Entrega

Um APK controlado que inclua o mesmo ELF já demonstrado de forma isolada, em `lib/arm64-v8a/libprobe.so`, e uma forma pela CLI de executar o símbolo nativo extraído.

## Critérios de conclusão

- [x] Registrar o build do APK, seu manifesto, ABI e hash da biblioteca incluída. Validar entradas e limites de leitura no caminho de extração.
- [x] Verificar que o ELF extraído tem o mesmo hash do artefato de referência e usar o runner ELF da prova isolada para obter `42`.
- [x] Registrar a etapa atingida em caso de ZIP inválido, biblioteca ausente ou ELF rejeitado. A evidência do caso válido identifica execução da biblioteca, com lifecycle e DEX fora do recorte desta prova.

## Resultado

O APK é a [fixture `probe-apk`](../tests/fixtures/probe-apk/README.md) da [AET-020](020-inventario-apk.md). O build registrado gera o SHA-256 `f919a1b7…6154`. O manifesto declara o pacote `dev.aether.probe` e a Activity `.MainActivity`, e o APK contém `lib/arm64-v8a/libprobe.so` sem compressão, com dados em `0x4000`. O `verify.sh` da fixture confere que essa biblioteca é idêntica ao artefato da [AET-065](065-native-probe-42.md).

`aether probe` passou a aceitar um APK além da biblioteca isolada. O formato é decidido pelo conteúdo do arquivo (`\x7fELF` ou `PK\x03\x04`). No processo filho, o fluxo [`core::app::probe`](../src/core/app/probe.rs) executa estes passos:

1. Lê o APK com o limite de 256 MiB e faz o inventário da AET-020, que valida o ZIP inteiro, o manifesto e o DEX.
2. Extrai em memória `lib/arm64-v8a/libprobe.so`, com limite de 64 MiB e CRC-32 conferido.
3. Passa os bytes extraídos a `runner::call_image`, o mesmo caminho de validação ELF, mapeamento com W^X, chamada e liberação da prova isolada.

A composição fica em `core/app` porque liga dois subsistemas. Assim, `execution` continua sem depender de `android`.

```text
$ ./target/debug/aether probe tests/fixtures/probe-apk/build/probe.apk
APK: …/tests/fixtures/probe-apk/build/probe.apk (18619 bytes)
sha256 do APK: f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154
APK analisado: pacote dev.aether.probe, 4 entradas, ABIs arm64-v8a
biblioteca extraída: lib/arm64-v8a/libprobe.so (1960 bytes, CRC-32 conferido)
arquivo: …/probe.apk!lib/arm64-v8a/libprobe.so (1960 bytes)
sha256: b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20
ELF: ELF64 AArch64 ET_DYN, SONAME libprobe.so
PT_LOAD 0x00000..0x0025a r-- offset 0x0 align 0x4000
PT_LOAD 0x0425c..0x04264 r-x offset 0x25c align 0x4000
PT_LOAD 0x08268..0x082f8 rw- offset 0x268 align 0x4000
símbolo: aether_probe em 0x425c (8 bytes)
assinatura: int32_t aether_probe(void)
mapeamento: 49152 bytes em 0x100a88000
  +0x00000..+0x04000 r--
  +0x04000..+0x08000 r-x
  +0x08000..+0x0c000 rw-
W^X: nenhuma região gravável e executável
chamada: aether_probe()
retorno: 42
mapeamentos liberados: 49152 bytes, nenhuma região restante no intervalo
filho 90633: saída 0
```

O SHA-256 do ELF extraído, `b3e0f52e…df20`, é o mesmo de `native-probe/build/libprobe.so`. O retorno `42` vem do código desse ELF, executado no filho. O build de controle da AET-065 mostra que outro binário pelo mesmo caminho devolve outro valor. O manifesto e o DEX só são validados; nenhum código gerenciado nem ciclo de vida é executado.

### Etapa atingida nos casos de falha

Cada linha do relatório marca uma etapa concluída, e o erro traz a etapa em que a execução parou. Os testes em [tests/probe.rs](../tests/probe.rs) conferem os dois lados.

| Entrada | Última etapa no relatório | Diagnóstico | Saída |
| --- | --- | --- | --- |
| APK truncado na metade | `APK:` (lido) | `erro: zip: truncado: …` | 3 |
| APK real com a biblioteca renomeada para `libother.so` | `APK analisado` | ``erro: biblioteca: `lib/arm64-v8a/libprobe.so` ausente no APK (ABI arm64-v8a); ABIs presentes: arm64-v8a`` | 3 |
| APK com o build de 4 KiB como `libprobe.so` | `biblioteca extraída` | `erro: alinhamento: PT_LOAD em 0x0: p_align 0x1000 menor que 16 KiB…` | 3 |
| Arquivo que não é ELF nem ZIP | nenhuma | `erro: formato: o arquivo não é ELF nem APK (ZIP)` | 3 |

Nenhum desses casos chega a `mapeamento:`. Os limites do caminho de extração são os do inventário: truncamento, duplicatas, caminhos inválidos, sobreposição, tamanho declarado e CRC-32. Eles foram verificados na [AET-020](020-inventario-apk.md#casos-de-rejeição-verificados).

### Configuração

| Item | Valor |
| --- | --- |
| Host | macOS 27.0 (26A428), Apple Silicon, página de 16.384 bytes |
| Toolchain | Rust e Cargo 1.100.1. NDK r28c para o ELF. Android SDK build-tools 36.1.0 e plataforma `android-35` para o APK |
| Assinatura do executável | Ad-hoc gerada pelo linker, sem hardened runtime |
| Verificação | `cargo fmt --check`, `cargo clippy --all-targets` sem avisos e `cargo test --all-targets` com 53 testes, a partir de fixtures regeneradas |

### Limitações

- A biblioteca é copiada do APK para memória anônima, como na prova isolada. O mapeamento direto a partir do arquivo, que o alinhamento de 16 KiB no ZIP permite, não foi exercitado.
- A ABI e o nome da biblioteca são fixos no contrato do Native Probe (`lib/arm64-v8a/libprobe.so`). A escolha de ABI e de biblioteca pela configuração do app fica para as provas com JNI.
- O APK não é assinado, e a assinatura não é verificada.

[Native Probe](../docs/engineering/aether-probe.md#native-probe)
