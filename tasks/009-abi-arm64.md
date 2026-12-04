# AET-009 — Exercitar a fronteira ABI Android e Darwin

**Estado** — Concluída em 4 de dezembro de 2026.

**Dependência** — [AET-008](008-importacao-elf.md).

- [x] Comparar argumentos em registradores e na pilha, tipos estreitos e retorno com uma fixture controlada.
- [x] Exercitar o callback, a preservação de x19 na volta ao convidado e o alinhamento da pilha na entrada. Delimitar as assinaturas verificadas.

## Fronteira medida

A prova usa um único protótipo fixo com retorno `int16_t`. O callee recebe `int8_t` em x0, `uint16_t` em x1, cinco inteiros de 64 bits em x2–x6, um ponteiro de callback em x7 e dois argumentos na pilha, `int8_t` e `uint16_t`. O callback síncrono tem a assinatura `int64_t f(int64_t)`. No Android de referência, o runner C chama o endereço devolvido por `dlsym` pelo protótipo completo compilado pelo NDK. No Mac, um filho do driver diferencial usa o loader e o runner normais da biblioteca Rust. O endereço de cada callback pertence ao seu próprio processo. [Fixture e reprodução](../tests/fixtures/elf-abi/README.md) · [Invocação](../src/subsystems/execution/abi.rs)

**Inspeção do compilador.** Ao compilar o mesmo C com o Clang do NDK r28c para os dois alvos, o `int8_t` da pilha está em SP de entrada +0 em ambos. O `uint16_t` seguinte está em +2 em Darwin e +8 em Android. A regra padrão da AAPCS64 reserva slots de pelo menos oito bytes para esses argumentos. A ABI da Apple permite empacotá-los. O teste reproduz a inspeção dos offsets e do prólogo. [Verificação](../tests/fixtures/elf-abi/verify.sh) · [AAPCS64 2025Q1, §6.8 e §6.9](https://github.com/ARM-software/abi-aa/blob/2025Q1/aapcs64/aapcs64.rst) · [ABI ARM64 da Apple](https://developer.apple.com/documentation/xcode/writing-arm64-code-for-apple-platforms)

**Execução.** O adaptador estático prepara os dois slots Android numa pilha alinhada a 16 bytes. Uma instrução `blr` chama o endereço ELF já resolvido. A função convidada pode chamar diretamente o callback do host. Na volta ao Mac, `sxth` interpreta os 16 bits baixos do resultado com sinal. Não há busca de símbolos por chamada, geração de código ou tradução das instruções do ELF. [Adaptador](../src/subsystems/execution/abi_mixed.S)

## Resultados observados

A mesma biblioteca de SHA-256 `759c02a3190cb6129a56f9108f941e7ee75fdb7602234df4dc73cf782668514b` executou no macOS 27.0 (26A428) ARM64 e no Android 15 API 35 ARM64 de 16 KiB do lock. Os seis casos tiveram as mesmas regiões, proteções e liberação confirmada de 49 152 bytes por processo. [Resultados por caso](../tests/differential/resultados/aet-009-android15-16k.json) · [Referência](../tests/differential/reference.lock)

| Caso | Entrada → saída do callback nos dois ambientes | Retorno do ELF em ambos |
| --- | --- | ---: |
| `abi_registers` | 21 475 033 162 → 42 950 066 327 | 151 |
| `abi_stack_signed` | −2 432 → −4 861 | −4 861 |
| `abi_stack_unsigned` | 1 507 305 → 3 014 613 | −43 |
| `abi_mixed` | 4 295 821 743 → 8 591 643 489 | 4 961 |
| `abi_return_positive` | Zero chamadas | 32 767 |
| `abi_return_negative` | Zero chamadas | −32 768 |

Nos quatro primeiros casos a fixture verifica a sentinela em x19 após o callback. Nos dois últimos, a função folha verifica SP na entrada e deixa padrões conhecidos nos bits superiores de x0. O comparador exige os eventos previstos de callback, o argumento e o retorno completos de 64 bits, além do resultado final. Um teste convencional troca o callback por uma função que subtrai um e obtém `73` com os mesmos argumentos do primeiro caso. [Manifesto e oráculos](../tests/differential/cases.tsv) · [Teste convencional](../tests/abi.rs)

| Indicador | AET-008 | AET-009 |
| --- | ---: | ---: |
| Testes convencionais aprovados / descobertos | 91/91 | 94/94 |
| Equivalência no escopo suportado | 26/30 | 32/36 (88,9%) |
| Equivalência diferencial geral | 34/42 | 40/48 (83,3%) |
| Casos diferenciais executados | 42/42 | 48/48 |
| Conformidade de segurança | 9/9 | 9/9 |
| Classificações esperadas | 42/42 | 48/48 |

A revisão executada foi `fd02c46`, com Rust 1.100.1. Os 42 casos históricos conservaram os hashes dos artefatos, os retornos ou rejeições, as regiões, os estados de liberação e as classificações. A baseline M00 inclui o retorno 42 a partir do APK. As sete diferenças conhecidas e a divergência do ELF de 4 KiB seguem registradas. [Contagem convencional](../tests/differential/resultados/aet-009-correctness.json) · [Baseline M00](../docs/engineering/baseline-m00.md)

## Decisão e limites

O adaptador fixo cobre a diferença de layout observada e mantém a execução ARM64 direta. Uma chamada pelo protótipo C nativo de Darwin colocaria o último argumento no offset errado. Uma API genérica de FFI exigiria provar outras classificações de argumentos. A CLI continua com `call` de zero a dois inteiros de 64 bits e o Native Probe. A assinatura mista entra na suíte pelo driver de testes. Reavaliar o recorte quando uma biblioteca real ou a primeira prova JNI exigir outra assinatura.

As observações de registradores preservados cobrem x19 no retorno do callback. Float/SIMD, agregados, variádicas, retorno indireto, callbacks assíncronos, unwind e arm64e ficam fora do resultado. A fixture evita x18. TLS e registradores de plataforma seguem na AET-014, contexto de sinais na AET-017 e o layout ELF de 4 KiB na AET-061. [ABI do Android NDK](https://developer.android.com/ndk/guides/abis#arm64-v8a) · [AET-014](014-tls-e-registros.md) · [AET-017](017-sinais-e-contexto.md) · [AET-061](061-compatibilidade-4k.md)
