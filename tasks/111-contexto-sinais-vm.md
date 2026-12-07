# AET-111 — Isolar a projeção Darwin e o dono da reserva

**Estado** — Em andamento. O delimitador da AET-104 foi verificado no candidato preservado e nos controles.

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-105](105-pilares-fisicos.md), [AET-109](109-ownership-memoria-observacao.md)

## Entrega do lote 8

Após 1, 2b e 6a. 8a. `platforms/macos/memory/{reservation,protection}`, com `release/Drop` juntos. 8b. Separar `alt_stack/actions/code_ranges/frame` do Linux em passos próprios. 8c. Projetar os campos de `ucontext_t` em `platforms/macos/signals/context`.

## Critérios de conclusão e validação

A–F no perfil atingido. Nas falhas de load/unmap, confirmar dono e liberação única. No sinal, conferir máscaras, altstack, GPR, FP/SIMD, x18 e retomada. Preservar sincronização/atomics da inscrição e ausência de heap ou lock adicional no handler. Reverter VM, grupos de sinal e projeção nativa separadamente.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Separar reserva, proteção, pilha alternativa, ações e projeção de contexto.

## Bloqueio do primeiro subpasso

A revisão de controle é `da164c5`, conclusão da AET-110. O candidato `818c8fa` move a reserva com `release`, `unmap`, `Drop` e seus testes para `memory/reservation.rs`. A branch local `investigacao/aet-111-abi-reserva` conserva esse candidato. A implementação da reserva na `main` continua na revisão aceita.

O verificador versionado compara o número de instruções, a desmontagem normalizada e os destinos de chamadas de cada um dos cinco quadros. Em release convencional, os cinco coincidem. No perfil experimental, quatro coincidem e o último, `_aether_linux_leave_thread`, tem 31 linhas no relatório. O valor de referência é 16. O comando documentado retornou 1 tanto na compilação inicial quanto na reconstrução com diretório Cargo vazio. [Critério da AET-104](104-contratos-origem-worker.md) · [Referência](evidencias/104-quadros-arm64.tsv) · [Execuções e status](evidencias/111-validacoes.tsv)

| Artefato observado | Instruções até o retorno | Bytes entre o retorno e o próximo símbolo | Gate oficial |
| --- | ---: | ---: | --- |
| Release JIT de controle | 16 | 0 | Aprovado |
| Release convencional do candidato | 16 | 0 | Aprovado |
| Objeto ARM64 do candidato JIT, antes do link | 16 | 0 | Inspeção do objeto |
| Release JIT do candidato, nas duas compilações | 16 | 60 | Reprovado |

O objeto contém o quadro no intervalo `[0x608, 0x648)`, termina em `ret` a `0x644` e o próximo símbolo começa em `0x648`. No primeiro executável JIT do candidato, o quadro começa em `0x1000539c8`, o retorno fica em `0x100053a04` e o símbolo seguinte começa em `0x100053a44`. As quinze palavras entre eles são zeros. O desassemblador as mostra como `udf #0`. O coletor atribui todas as linhas até o próximo rótulo ao quadro. A desmontagem do objeto e os bytes do executável localizam a diferença após a restauração da pilha hospedeira e seu retorno.

O SHA-256 dos 64 bytes executados até `ret` é `388e58e78564a15b970136528f14f6a63be7f85ba80184f04894f04605a1b849` nos três drivers inspecionados e na reconstrução. O digest histórico da **desmontagem normalizada** é `1e1a5069c160a654be1a24c41510ae671328db8b5999755cbe6806631c2cab0a`. O coletor produziu `ba0ecf8f8fbdcf6d6a59e97226987ab419dd0ad89642c6dc68342d71154e5fd7` ao incluir o preenchimento. Os cinco destinos C-ABI e os 20 símbolos preservaram ligação e identidade.

**Verificações independentes.** Passaram a formatação, os dois Clippy, a compilação com todas as features, a M00 e os inventários de 134 e 140 testes. As 62 páginas públicas por perfil mantiveram suas 491 declarações. A reserva conservou as fixtures e as referências versionadas. A comparação do handler de sinais manteve as contagens de chamada indireta e de cópia. A transferência Bionic e a entrada cooperativa passaram nos dois perfis. Os resultados do gate JIT continuam registrados como falhas. Os subpassos seguintes aguardam a resolução do bloqueio.

**Condição de retomada.** Validar separadamente um método que determine a extensão do quadro por uma fonte independente do código esperado, confira cada instrução e cada destino no executável ligado e identifique qualquer preenchimento entre símbolos. Conservar as cinco contagens e os cinco digests da AET-104. Uma regra que simplesmente descarta tudo após o primeiro `ret` poderia ocultar outro bloco de código. A pendência diz respeito à leitura do Mach-O e é independente da proteção MAP_JIT acompanhada na AET-117.

**Retomada autorizada.** O gate corrigido identificou os 60 bytes de preenchimento e aprovou os cinco quadros originais. Os status 1 do primeiro verificador continuam no registro histórico. [Correção, critérios e execuções](104-contratos-origem-worker.md#delimitação-dos-quadros-no-mach-o)
