# AET-103 — Comparar publicação de código ARM64 com Android 15/16 KiB

**Estado** — Concluída como investigação experimental. A comparação mede fixtures controladas e não altera o loader de produção. `jit-publication` continua desligado por padrão e a AET-026 permanece condicional.

**Dependências** — [AET-092](092-publicacao-codigo-hardened-runtime.md), [AET-093](093-publicacao-jit-experimental.md) e [AET-042](042-bench-arm64.md). A [AET-026](026-jit-memoria-executavel.md) foi revisada, mas não é dependência: esta tarefa não a implementa nem a fecha.

## Entrega e critérios

- [x] Revisar as quatro tarefas relacionadas, os runners AET-092/AET-093 e a infraestrutura existente. O ID 103 estava livre nas branches verificadas.
- [x] Usar os caminhos reais `Reservation::new/load/release`, sem modificar o loader funcional.
- [x] Comparar Android/Linux/Bionic, Aether por cópia RW → RX, Aether experimental `MAP_JIT` e seção Mach-O assinada.
- [x] Cobrir 16 KiB a 64 MiB, publicação em lote e por página até 256 KiB, execução sustentada, 1/2/4/8 threads e checksums.
- [x] Preservar amostras brutas e estatísticas reproduzíveis em JSON e TSV.
- [x] Inspecionar o código-fonte do ART Android 15 pinado, sem ativar o JIT real nem alterar patches do ART.
- [x] Executar a baseline M00 depois das alterações.

## Método e limites

Em 6 dez. 2026, no Apple M3 Mac15,12, macOS 27.0 (26A428), página host de 16 KiB, Rust 1.100.1, Apple Clang 21 e NDK r28c (28.2.13676358). O build Android usa `-O2 -Wall -Wextra -Werror -pthread -Wl,-z,max-page-size=16384`; o runner Mach-O usa `-O2 -Wall -Wextra -Werror`; o benchmark Rust usa o perfil `release` de `Cargo.toml`.

A referência é Android 15 ARM64, API 35, fingerprint `google/sdk_gphone16k_arm64/emu64a16k:15/AE3A.240806.043/12960925:userdebug/dev-keys`, kernel 6.6.30 e páginas de 16 KiB. Ela roda no AVD `Aether_API35_16K` com 2 GiB de RAM e quatro vCPUs, no emulador 36.1.9 sobre HVF no mesmo Apple M3. **Não é Android bare-metal** e tempos do processo convidado não são tempos do processo host.

A fixture gera uma função ARM64 de 8 bytes (`mov w0, #42; ret`) no início de cada página de 16 KiB e preenche o restante com NOPs. Os checksums de primeira execução, chamadas sustentadas e chamadas concorrentes foram verificados. Não é workload do ART nem mede vazão aritmética geral.

Foram feitas 31 rodadas por cenário: a rodada 0 é a primeira amostra em processo novo com mapeamento novo; as rodadas 1–30 são as amostras aquecidas apresentadas nas tabelas. Isso não equivale a máquina ou caches frios. Tamanhos e ordem dos mecanismos foram embaralhados deterministicamente por tamanho (semente 103), mas as 31 rodadas de cada mecanismo são consecutivas, não pares sincronizados. O intervalo bootstrap de 95% usa 10.000 reamostragens exploratórias, sem correção para comparações múltiplas. A coleta final preserva **14.477 amostras, 934 grupos resumidos e 366 comparações**.

Chamadas sustentadas executam 2 milhões de chamadas por amostra. Os casos concorrentes executam 250 mil chamadas por thread, com o custo de criação, sincronização e junção das threads dentro da janela. A publicação ocorre antes do início desses casos: eles medem execução concorrente de código somente-leitura, não publicação concorrente. O runner Mach-O e o Android usam uma barreira de início; o Aether usa `Barrier`.

O overhead de relógio não foi calibrado isoladamente e não foi subtraído. Os tempos são amostras observadas; os custos menores podem incluir uma parcela relevante de cronometragem/harness e não justificam subtrair uma constante inferida de outro relógio/runtime. O JSON preserva p50, p95, mínimo, máximo, MAD, amplitude p95–p05, checksums e amostras; os valores abaixo usam p50/p95 aquecidos (`n=30`).

O host tinha 8 GiB e estava em bateria. A memória livre reportada subiu de 28% para 32%; swap usado subiu de 7.029 MiB para 7.116 MiB. Não houve alerta térmico/performance reportado. O AVD reportou aproximadamente 584 MiB disponíveis antes e 615 MiB depois. A pressão de memória e o swap ainda limitam a generalização dos tempos. SIP não foi alterado; o estado foi confirmado habilitado depois da coleta, mas não consta do snapshot temporizado. Assinaturas e entitlements do benchmark são temporários: cópia usa Hardened Runtime com `allow-unsigned-executable-memory`, `MAP_JIT` usa Hardened Runtime com `allow-jit` e o portador Mach-O é assinado ad hoc sem Hardened Runtime. Nenhum entitlement permanente foi acrescentado.

O registro contém o commit-base `7a24816fc8246fce23b9f5558243bd698b0c7f12` e indica que a worktree estava modificada durante a coleta; hashes dos runners, fontes, imagens, binários e perfis temporários estão no [JSON](../tests/differential/resultados/aet-103-publication.json).

## Custos observados por operação

Medianas aquecidas em 1 MiB. Valores em µs, exceto chamadas sustentadas e memória.

| Operação | Android original | Aether cópia RW → RX | Aether `MAP_JIT` | Mach-O assinado |
| --- | ---: | ---: | ---: | ---: |
| Reservar espaço virtual | 0,792 / 1,125 | 0,542 / 0,916 | 0,584 / 1,375 | 0,792 / 3,375, **mapear seção estática; não equivalente** |
| Materializar páginas (mapeamento separado, primeira escrita) | 31,958 / 48,000 | Não isolado; incluído em `load` | Não isolado; incluído em `load` | Não aplicável ao código estático mapeado |
| Copiar código | 49,500 / 59,125 | Agregado em `Reservation::load` | Agregado em `Reservation::load` | Não há cópia/geração dinâmica |
| Proteger RW | 0,417 / 0,541 | Agregado em `load` | Agregado em `load` | Não aplicável |
| Proteger RX | 71,625 / 83,833 | Agregado em `load` | Agregado em `load` | Não aplicável |
| Invalidação de I-cache | 63,042 / 77,500 | Agregada em `load` | Agregada em `load` | Não medida para a seção assinada |
| Pipeline de publicação (sem reserva) | 186,584 / 223,541 | 169,875 / 190,625 | 523,646 / 1.497,750 | 21,896 / 55,000, **só mapear seção estática; não comparável** |
| Pipeline total (reserva + publicação) | 187,459 / 224,249 | 170,417 / 191,083 | 524,084 / 1.498,250 | 22,750 / 62,250, **só mapear seção estática; não comparável** |
| RW → RX → RW por par | 2,304 / 2,516 | Não medido no caminho de publicação | Não há transição repetida após publicação nesse caminho | Não aplicável |
| Primeira execução do conjunto de páginas | 0,958 / 1,209 | 138,958 / 207,209 | 1,063 / 1,708 | 69,855 / 93,542 |
| Chamada sustentada, 2 milhões | 1.647,146 / 1.721,750 µs; **0,8236 ns/chamada** | 1.631,230 / 1.686,875 µs; **0,8156 ns/chamada** | 1.650,438 / 1.802,917 µs; **0,8252 ns/chamada** | 2.024,479 / 3.645,458 µs; **1,0122 ns/chamada** |
| Liberação | 6,771 / 10,291 | 25,792 / 79,916 | 30,271 / 61,416 | 5,583 / 10,416 |
| RSS / privado depois da primeira execução | 6.096 / 3.376 KiB | Não disponível neste harness | Não disponível neste harness | Não equivalente; mede-se delta de phys_footprint |
| CPU do processo por rodada (usuário / sistema) | 4.593,5 / 713 µs | 5.170 / 557 µs | 5.176 / 775 µs | Não coletado |

Cada célula temporal mostra p50 / p95. `Reservation::load` é o caminho real do backend, mas agrega cópia, proteção, invalidação e trabalho específico de publicação; não há decomposição interna observada para as variantes Aether. `first_touch` Android usa um mapeamento separado e não deve ser somado ao pipeline. O `reserve` e a primeira execução Mach-O medem uma seção estática file-backed, não uma reserva anônima ou código gerado dinamicamente. O CPU por rodada cobre operações e chamadas do benchmark e não é diretamente comparável entre processo convidado emulado e processo host.

`smaps_rollup` é o total do processo Android após a execução, não memória incremental do código. O portador Mach-O mediu delta de phys_footprint de 0 KiB até 16 MiB e 32 KiB em 64 MiB; páginas de arquivo compartilhadas podem não aparecer como footprint privado. Nenhuma dessas grandezas autoriza comparar RSS Android com footprint macOS. O Aether não teve RSS/footprint instrumentado nesta prova.

O custo amortizado aritmético do pipeline total de 1 MiB por 2 milhões de chamadas é 0,0937 ns/chamada no Android, 0,0852 ns na cópia e 0,2620 ns no `MAP_JIT`. Isso é apenas a divisão do custo observado de publicação pelo número de chamadas do cenário, não uma medição separada.

## Escalabilidade e publicação em lotes

Pipeline total aquecido, p50 / p95 em µs. A coluna Mach-O é somente mapear um portador estático assinado, sem copiar código nem transicionar proteções; é fornecida como observação, não como baseline de publicação.

| Código | Android | Aether cópia | Diferença p50 vs Android | Aether `MAP_JIT` | Diferença p50 vs Android | Mach-O estático |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 KiB | 4,583 / 5,542 | 5,813 / 6,750 | +26,8% · Android mais rápido | 16,750 / 19,625 | +265,5% · Android mais rápido | 23,646 / 39,125 |
| 64 KiB | 13,333 / 17,291 | 13,771 / 16,042 | +3,3% · inconclusiva | 39,646 / 48,126 | +197,4% · Android mais rápido | 23,459 / 30,293 |
| 256 KiB | 48,416 / 58,416 | 46,667 / 50,959 | −3,6% · inconclusiva | 130,250 / 234,999 | +169,0% · Android mais rápido | 23,125 / 82,375 |
| 1 MiB | 187,459 / 224,249 | 170,417 / 191,083 | −9,1% · Aether mais rápido | 524,084 / 1.498,250 | +179,6% · Android mais rápido | 22,750 / 62,250 |
| 4 MiB | 643,542 / 793,458 | 732,438 / 910,625 | +13,8% · Android mais rápido | 2.226,729 / 3.034,416 | +246,0% · Android mais rápido | 21,604 / 39,333 |
| 16 MiB | 2.805,812 / 3.240,125 | 3.036,041 / 3.389,541 | +8,2% · Android mais rápido | 8.679,771 / 14.585,500 | +209,3% · Android mais rápido | 20,229 / 69,625 |
| 64 MiB | 11.648,666 / 12.352,333 | 11.616,021 / 13.294,250 | −0,3% · inconclusiva | 34.062,792 / 41.677,833 | +192,4% · Android mais rápido | 81,001 / 141,875 |

O pipeline da cópia foi mais lento em 16 KiB, 4 MiB e 16 MiB; mais rápido em 1 MiB; e inconclusivo em 64 KiB, 256 KiB e 64 MiB, pelos ICs bootstrap exploratórios. `MAP_JIT` foi mais lento que o Android em todos os sete tamanhos, com ICs exploratórios sem sobreposição zero. Esses intervalos não têm correção para múltiplas comparações. A medição de 1 MiB não é prova de ganho geral nem converte a segurança inconclusiva da AET-093 em recomendação de produção.

De 1 MiB a 64 MiB (64 vezes mais bytes), o p50 do pipeline cresceu 62 vezes no Android, 68 vezes na cópia e 65 vezes no `MAP_JIT`, compatível com custo variável aproximadamente linear nesse intervalo. Em tamanhos pequenos, reserva e chamadas do sistema formam uma parcela maior. Não se ajusta um custo fixo/variável confiável: há apenas sete pontos, memória/swap sob pressão, mecanismos com trabalho interno não decomposto e amostras sem pareamento.

Razão p50 `individual_page_calls / batch` para o pipeline total; acima de 1 favorece lote:

| Código | Android | Aether cópia | Aether `MAP_JIT` |
| ---: | ---: | ---: | ---: |
| 16 KiB | 0,99× | 0,88× | 1,08× |
| 64 KiB | 1,51× | 1,24× | 1,38× |
| 256 KiB | 1,25× | 1,27× | 1,42× |

Uma página não demonstra benefício de lote. Em 64 e 256 KiB, lotes reduziram o p50 observado entre aproximadamente 19% e 34%, conforme o mecanismo.

## Execução e threads

As comparações de execução não são equivalentes a AET-042: o corpo é só `mov` + `ret`, os harnesses usam C no Android/Mach-O e Rust no Aether, e o Android roda em HVF. O Mach-O é código estático em arquivo. Os resultados são específicos da fixture, não vazão computacional ARM64 geral.

Em execução sustentada de uma thread, a cópia Aether teve p50 aproximadamente 0,6–2,8% mais rápido que o Android; os ICs exploratórios foram inconclusivos em 1 e 4 MiB e favoreceram Aether nos outros cinco tamanhos. Para `MAP_JIT`, p50 ficou próximo do Android (−0,2–3,1% em tempo por chamada); os ICs foram inconclusivos em 1 MiB e 64 MiB e favoreceram Aether nos outros tamanhos. Não houve correção por 366 comparações, então esses ICs não são confirmação independente de uma otimização.

Contra a chamada sustentada do Mach-O estático, a razão p50 de vazão Aether/Mach-O em 1 MiB foi 1,241× para cópia e 1,227× para `MAP_JIT`; em 64 MiB, ambas ficaram próximas de 0,99×. Esse resultado é de chamada em regime, não de publicação: harnesses e toolchains não são idênticos e o Mach-O contém código pré-compilado.

Na primeira execução do conjunto de páginas, a variante Aether por cópia foi mais lenta que Android em todos os tamanhos; em 1 MiB, 138,958 µs contra 0,958 µs. A variante `MAP_JIT` teve resultado misto: em 1 MiB seu p50 foi 1,063 µs e em 64 MiB foi 488,917 µs contra 538,562 µs do Android. Essa medição percorre as páginas num laço Rust no Aether e num laço C no Android; é um resultado do caminho completo do harness e do estado das páginas, não atribuição isolada ao custo da instrução ARM64.

Chamadas concorrentes a 1 MiB: p50 de tempo por chamada, em ns, derivado do tempo de parede dividido por 250 mil chamadas por thread.

| Threads | Android | Aether cópia | Aether `MAP_JIT` | Mach-O estático |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 1,3002 | 0,9205 | 0,9134 | 0,9015 |
| 2 | 0,8240 | 0,4898 | 0,4762 | 0,4647 |
| 4 | 0,7282 | 0,2727 | 0,2771 | 0,2513 |
| 8 | 0,5491 | 0,2428 | 0,2519 | 0,2602 |

O harness inclui spawn, sincronização e join nas quatro variantes e confere o checksum agregado. A vantagem observada do host sobre o Android emulado não significa vantagem sobre Android bare-metal; as linguagens e runtimes dos runners também diferem. Nenhuma publicação concorrente foi testada. Os demais tamanhos e as 1/2/4/8 threads estão nas amostras brutas e resumos.

## ART original: fonte e execução

Foi inspecionada a revisão `android-15.0.0_r1`, commit `bebbc3cc49f2d9d5420197df0a336fbc3fcbea40`. O código-fonte do ART indica o caminho normal de cache JIT com `memfd_create`/`ftruncate`, visões compartilhadas gravável e executável do mesmo backing e escrita por `ScopedCodeCacheWrite`; o caminho alternativo de visão única troca proteção RX/RWX sob a condição `rwx_memory_allowed`. A coerência e sincronização também envolvem os helpers de cache e `membarrier` sync-core. Referências: [jit_memory_region.cc](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/jit/jit_memory_region.cc#68), [publicação](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/jit/jit_memory_region.cc#390) e [membarrier.cc](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/libartbase/base/membarrier.cc#77).

Isso é inspeção estática, não evidência de execução. O JIT real do ART não foi ativado (`runtime_jit_activated=false` no JSON), os patches do ART não foram alterados e a fixture sintética não reproduz o cache, o escalonamento ou os contratos completos do ART. Portanto, `mprotect` isolado não é apresentado como custo do JIT original.

## Conclusão, comparabilidade e recomendações

- **Aether convencional vs Android:** o p50 do pipeline total foi 9,1% menor em 1 MiB, mas maior em 16 KiB, 4 MiB e 16 MiB; 64 KiB, 256 KiB e 64 MiB foram inconclusivos pelos ICs exploratórios. Chamadas sustentadas ficaram próximas e o p50 Aether foi 0,6–2,8% menor; a primeira execução do conjunto de páginas e a liberação foram mais caras no Aether. Não é possível atribuir o resultado do pipeline a cópia, proteção ou cache individualmente, pois `Reservation::load` agrega esses custos.
- **Aether `MAP_JIT`:** o pipeline total teve p50 169–266% maior que Android nos sete tamanhos. A execução sustentada ficou próxima, mas isso não compensa automaticamente a penalidade observada na publicação. Manter a implementação experimental desligada por padrão; não promover com base neste benchmark.
- **Mach-O assinado:** é referência de código estático já compilado. Reserva, primeira execução e chamadas são observáveis, mas copiar/publicar código gerado e alternar RW/RX não se aplicam. Não calcular speedup de pipeline contra ele.
- **Memória e CPU:** RSS/private do Android, phys_footprint do Mach-O e ausência de telemetria equivalente do Aether não formam uma comparação direta. CPU do processo Android fica dentro do guest; CPU host não foi coletada para o Mach-O.
- **AET-026:** continua aberta/condicional. Esta investigação não prova o cache JIT do ART, uma estratégia de aliases equivalente, segurança de W^X para código não confiável nem execução publicada concorrente.
- **Próximas provas:** instrumentar separadamente cópia/proteção/cache no Aether; melhorar a repetição em condições de pressão de memória baixa; usar device Android bare-metal antes de qualquer afirmação sobre desempenho do dispositivo; e só então comparar com carga de geração de código representativa do ART.

Reprodução em worktree limpa com o AVD e toolchains fixados:

```sh
python3 tests/differential/host/publication_benchmark.py
```

O benchmark é opt-in e não entra em `cargo test` convencional. Os resultados atuais estão em [JSON com metadados, resumos, comparações e amostras](../tests/differential/resultados/aet-103-publication.json) e [TSV bruto](../tests/differential/resultados/aet-103-publication.tsv).

## Regressão M00

`tests/verify.sh --android` passou depois do gate da feature opt-in: 131/131 testes convencionais e 72/72 classificações diferenciais coincidiram com os resultados esperados (61 equivalentes, 10 diferenças conhecidas e 1 divergência registrada). A verificação regenerou e conferiu as fixtures M00; ART clock e ponteiro de thread também passaram. Após estender o runner compartilhado, `python3 tests/differential/host/code_publication.py` também passou sua comparação histórica de 162 casos; 13 encerramentos por sinal não tiveram relatório do macOS, condição já documentada na AET-092. O benchmark AET-103 não altera nem conta como teste convencional da baseline.
