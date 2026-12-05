# AET-042 — Medir a execução ARM64 direta no Mac

**Estado** — Concluída para código ARM64 puro já carregado.

**Dependências** — [AET-005](005-suite-diferencial.md), [AET-009](009-abi-arm64.md).

## Entrega

Comparar a vazão da função ARM64 com uma compilação Mach-O equivalente.

## Critérios de conclusão

- [x] Registrar corpo de instruções, inputs, hardware, modo de build, amostras e dispersão.
- [x] Separar o custo de entrada na função do custo de executar o trecho e comparar com a meta experimental pertinente.

## Método

O [mesmo assembly](../tests/fixtures/arm64-bench/payload.S) gera um ELF Android ARM64 de 16 KiB com o NDK r28c (28.2.13676358) e uma biblioteca Mach-O com Apple Clang 21.0.0 (clang-2100.3.34.2). O driver Rust roda em modo `release` com Rust 1.100.1. Usamos um Apple M3 Mac15,12 com quatro núcleos de desempenho, quatro de eficiência, 8 GiB e macOS 27.0 (26A428), ligado à tomada e sem alertas térmicos ou de desempenho reportados pelo `pmset`.

O driver resolve os alvos pelo carregador do Aether e pelo `dlsym` antes de cronometrar. Ele confirma que os bytes em memória são idênticos e que os alvos começam em endereços alinhados a 64 bytes. A mesma função Rust chama ambos os alvos pela AAPCS64. O Aether confirmou W^X e a liberação dos 49.152 bytes da reserva ao fim da sessão.

| Janela | Código medido | Trabalho por amostra |
| --- | --- | --- |
| Entrada | Um `ret`, 4 bytes. Mede chamada, retorno e o laço de medição compartilhado | 4.000.000 de chamadas |
| Corpo | 52 bytes. Três cadeias de `add` e `eor` com rotação, com oito instruções por iteração no laço | 512 chamadas de 65.536 iterações |

Cada execução tem quatro rodadas de aquecimento e 40 pares medidos por janela. A ordem ELF/Mach-O se alterna a cada par. Cada par medido começa com a semente `0x123456789abcdef0 XOR (4 + rodada do TSV)`. Um oráculo em Rust valida três entradas fixas antes da coleta, e os checksums de ambas as versões devem coincidir em todas as amostras. O cronômetro fica depois da carga, da resolução e da entrada inicial no runner.

## Resultados

| Execução | Entrada Mach-O p50 (ns/chamada) | Entrada ELF p50 (ns/chamada) | Corpo Mach-O p50 (ns/iteração) | Corpo ELF p50 (ns/iteração) | Vazão ELF / Mach-O (p05 / p50 / p95) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 0,838 | 0,841 | 0,858 | 0,858 | 93,47% / **99,83%** / 101,63% |
| 2 | 0,861 | 0,843 | 0,861 | 0,867 | 82,94% / **99,77%** / 105,89% |
| 3 · Emulador desligado | 1,397 | 1,398 | 1,455 | 1,452 | 94,98% / **99,90%** / 110,38% |
| 4 · Emulador desligado | 1,397 | 1,394 | 1,299 | 1,302 | 93,23% / **100,21%** / 111,67% |

A vazão relativa de cada par é o tempo Mach-O dividido pelo tempo ELF para o mesmo trabalho. A mediana superou a [meta experimental de 95%](../docs/engineering/validacao.md#metas-experimentais) nas quatro execuções. O p05 ficou abaixo de 95% nas quatro. A diferença mediana pareada de entrada variou entre −0,013 e +0,003 ns por chamada, dentro da dispersão observada. O recorte cobre a função ARM64 pura após carga e resolução. Bootstrap, TLS, syscalls e ART ficam fora da janela cronometrada.

### Interferência do ambiente

O operador relatou travamentos perceptíveis do macOS durante os benchmarks iniciais. O relato indica possível interferência ambiental. Nas execuções 1 e 2, o roteiro registrava alimentação e alertas do `pmset` ao final. Faltam registros contemporâneos de pressão de memória, swap, carga e presença do emulador para atribuir uma causa àquelas amostras.

Nas execuções 3 e 4, encerramos o Android Emulator antes de medir e confirmamos sua ausência imediatamente antes e depois de chamar o driver. As demais aplicações ficaram abertas. O macOS continuou com atividade de outros processos, com `systemstats` e `WindowServer` entre os maiores consumidores de CPU registrados. O `pmset` não reportou alertas térmicos nem de desempenho nessas coletas. A coleta em dois instantes deixa a frequência por núcleo e eventuais alterações breves sem medição.

| Execução | Percentual livre reportado por `memory_pressure -Q` | Swap em uso (MiB) | Δ swapins / swapouts (páginas de 16 KiB) | Carga de 1 min |
| --- | ---: | ---: | ---: | ---: |
| 3 | 37% → 34% | 4.512,06 → 4.480,06 | +1.564 / 0 | 11,37 → 10,62 |
| 4 | 36% → 38% | 4.448,06 → 4.448,06 | +143 / 0 | 7,04 → 6,64 |

Houve paginação de volta do swap mesmo sem o emulador. Os dados sustentam concorrência por recursos no host, sem estabelecer a causa dos travamentos nem confirmar redução térmica de frequência. Os tempos absolutos das chamadas vazias subiram nas repetições. A vazão relativa mediana ficou próxima de 100% e a cauda continuou variando. Preservamos os 320 pares, incluindo os tempos desfavoráveis e os saltos em ambos os formatos. [Coletas do host](../tests/differential/resultados/aet-042-ambiente.txt)

```sh
tests/differential/host/arm64-bench.sh
```

O relatório `target/bench/arm64/resultado.json` inclui as coletas do host imediatamente antes e depois, hashes dos artefatos e do código em memória, amostras e quantis. Os tempos brutos e checksums das quatro execuções estão no [TSV de evidência](../tests/differential/resultados/aet-042-arm64.tsv).

| Artefato das quatro execuções | SHA-256 |
| --- | --- |
| ELF | `dac9eda7b0757c9655111c8ace4075330ffa77cd705559a2eae819a530c52684` |
| Mach-O | `7468b9f7b28adb5310d4978b08556c19835f194743e31a2fbbab6bfb282cbe8e` |
| Entrada em memória, em ambos os formatos | `110f46b5b35c069160560c6ad6786f647dd44e8760a52a46fc22dbbcd7630b91` |
| Corpo em memória, em ambos os formatos | `a28307252aa31366279b6626aab322215a79f822b959102503a0a4f16f823466` |

## Regressão

`tests/verify.sh --android` passou com a baseline M00, 131/131 testes convencionais, 72/72 classificações diferenciais esperadas e 11/11 políticas de segurança. A comparação com o [registro diferencial do M03](../tests/differential/resultados/m03-native-android15-16k.json) confirmou os hashes estáveis, os resultados, as proteções e a liberação nos 72 casos. As provas de TLS e relógio de CPU também passaram.
