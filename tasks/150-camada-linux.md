# AET-150 — Custo da camada Linux no caminho do ART

**Marco de aceite** · [M11](../docs/roadmap/roadmap.md#provas-incrementais)

**Build 44 concluído** · M11 · Camada Linux (memória do convidado) · referência AET-133, complementa AET-134 e AET-144.

## Investigação de 18/12/2026

Fatos medidos, sem mudança de código.

- **Árvore do SystemServer** ([services_tree.py](evidencias/140/services_tree.py)), 50 sessões dos builds 41 a 43 (mediana e faixa, em ms). StartServices 5051 (3045–9472). startOtherServices 2934. startBootstrapServices 2029, com StartPackageManagerService 1350 (831–2458). InitBeforeStartServices 984. Uns 20 serviços de 50 a 420 ms cada. Dentro do PackageManager, `PackageManagerTiming` mostra a varredura rápida ("Time to scan packages: 0.245 seconds", 16 de 18 do cache), `read user settings` 248 ms, `write settings` 123 ms e uma lacuna silenciosa de cerca de 550 ms antes da política de permissões (AppIdPermissionPolicy).
- **Perfil da CPU do SystemServer** ([guest_profile.py](evidencias/134/guest_profile.py)): `sample` do macOS no worker `dex-high-heap`, com os endereços do convidado atribuídos às ELF pelo `vmmap` e símbolos de `.dynsym` e MiniDebugInfo. Counter, 9 s desde o spawn, cerca de 6,0 s de CPU ocupada. Interpretador C++ 18,5%. Abertura e verificação de DEX 14,0%, com `adler32_simd_` (soma de verificação do DEX) sozinho em 9,6%. Espera de mutex no host 10,6%. Memória do convidado na camada Linux 9,4%, com `AddressSpace::accessible` sozinho em 7,2%. Verificação de bytecode 6,9%. Ligação de classes 4,7%.
- **Fato de configuração:** o SystemServer e os processos de app rodam com `-Xint -Xusejit:false` e imagem vazia (`no-boot.art`), segundo m03.rs. As classes do framework são carregadas, verificadas e inicializadas em cada processo, pelo interpretador C++ (não o Nterp), sem vdex. Interpretador, soma de verificação e verificação pertencem ao ART e dependem de imagem de boot, vdex ou Nterp compatíveis com a convenção de heap alto ([art-high-heap.md](../docs/research/art-high-heap.md)). São frentes estruturais grandes, fora deste lote.
- **Leitura de código (camada Linux):** `AddressSpace::accessible` (memory/mod.rs) valida cada ponteiro de syscall página a página. Para cada página, `owns_page` percorre linearmente todos os mapeamentos (`self.owned.iter().any`), centenas a milhares com as 310 bibliotecas mapeadas, e consulta a proteção no Mach. `atomic_word` (futex) e `shared_file_word` fazem a mesma varredura linear. `remove` reconstrói o vetor inteiro a cada munmap. Tudo isso roda sob o mutex global `SPACE`, que 87 pontos tomam. No perfil, as esperas de mutex vêm sobretudo de `clock_gettime` (159 amostras) e `nanosleep` (107), que tomam `SPACE` só para validar e escrever o argumento.
- **Invariante:** `owned` fica ordenado por início e sem sobreposição. `insert` remove a faixa antes de inserir na posição de `partition_point`, e `remove` preserva a ordem ao dividir. Nenhum outro ponto muda faixas (`syscalls.rs:509` só muda a `backing` do RELRO selado). Uma consulta já usa busca binária (`mod.rs:159`).

## Plano do build 44

Comportamento esperado igual ao atual em todos os casos. Só muda o custo das consultas.

- [x] `mapping_at(page)`: busca binária em `owned` (`partition_point` pelo fim), O(log n). `owns_page`, `atomic_word` e `shared_file_word` passam a usá-la.
- [x] `remove`: tocar só a janela de mapeamentos que cruzam a faixa (`partition_point` nos dois lados e `splice`), sem reconstruir o vetor.
- [x] Invariante verificada nos testes: depois de cada `insert` e `remove`, `owned` ordenado e sem sobreposição.
- [x] Teste de equivalência: sequência pseudoaleatória determinística de inserções e remoções, comparando `mapping_at` e `owns_page` com a varredura linear de referência em todas as páginas da faixa, inclusive lacunas, antes do primeiro e depois do último mapeamento.
- [x] Controles negativos mantidos: página não mapeada, faixa parcialmente mapeada, palavra atômica em mapeamento de arquivo e endereço depois do último mapeamento continuam recusados.
- [x] Microbenchmark local (`#[ignore]`): `owns_page` com 4096 mapeamentos, antes e depois.
- [x] Medição integrada: `guest_profile.py` no mesmo cenário (Counter, 9 s), comparando a fatia de `accessible` e das esperas de mutex. Árvore do SystemServer em pelo menos 10 sessões por regime, intercaladas no mesmo Mac, publicando mediana, dispersão e p95, como pede a [consolidação](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06).

Fora do lote: a consulta Mach por página dentro de `accessible` (mantida, porque a proteção efetiva do host é a fonte da verdade), o tempo do relógio lido sob o mutex e as frentes do ART (vdex, imagem de boot, Nterp).

**Riscos e reversão.** Uma busca binária errada aceitaria ou recusaria um ponteiro indevidamente. A equivalência é testada contra a varredura linear e o invariante é conferido nos testes. A reversão é o commit do build 44, sem mudança de formato nem de contrato.

**Critério de aceite.** Matriz da AET-148 integral sem regressão. Fatia de `accessible` no perfil reduzida a menos de 1%. StartServices e a abertura do Counter sem piora na mediana e no p95 com 10 sessões por regime. Um ganho de tempo só é declarado com essa comparação.

## Resultado do build 44

18/12/2026, Mac ARM64, macOS 27, 8 GB, versão 0.6.4+44. Os sete itens do plano foram concluídos. O comportamento observável não mudou, e só o custo das consultas caiu.

**Implementação.** `AddressSpace::mapping_at` (memory/mod.rs) acha o mapeamento que contém um endereço por `partition_point` sobre os fins, em O(log n). `owns_page`, `shared_file_word` e `atomic_word` passaram a usá-la. `AddressSpace::remove` (memory/mapping.rs) localiza a janela de mapeamentos que cruzam a faixa, retira só ela com `drain`, divide as sobras e as devolve com `splice`, sem reconstruir o vetor.

**Testes locais** (`lookup_tests`, junto ao código):

- `binary_lookup_matches_the_linear_scan_through_inserts_and_removes`: 4000 inserções e remoções pseudoaleatórias e determinísticas (xorshift), com o invariante conferido a cada passo. A cada 50 passos, `mapping_at`, `owns_page` e `shared_file_word` são comparadas com a varredura linear em todas as páginas da faixa, inclusive lacunas, duas páginas antes do primeiro mapeamento e duas depois do último.
- `remove_splits_only_the_mappings_it_meets`: faixa que corta mapeamentos nas duas pontas, remoção numa lacuna, remoção depois do último e remoção total.
- `lookups_still_refuse_gaps_partial_ranges_file_words_and_the_tail`: controles negativos em endereços que o host não mapeia. Lacuna entre mapeamentos, endereço depois do último, faixa que entra numa lacuna, palavra de futex em mapeamento de arquivo e palavra depois do fim continuam recusados.
- `owned_lookup_cost` (`#[ignore]`, release): com 4096 mapeamentos, 26,3 ns por consulta com a busca binária contra 3039,8 ns com a varredura linear. Em 21/12 a medição saiu do `cargo test`, porque um teste ignorado reprova a contagem da M00. A igualdade entre as duas buscas virou o teste comum `owned_lookup_agrees_with_a_linear_scan`. Para medir de novo, usar a função no commit 12fc0ed1.

**Matriz 44a: 52/52** (`tasks/evidencias/148/matrix.sh`, o passo `recovery` roda os testes novos). **Auditorias 44a: 11/11** (`tasks/evidencias/148/*44a.jsonl`). Confinamento de 11,8 a 14,7 ms, na faixa do 43a (uma amostra por sessão, só observação).

**Medição integrada.** [interleave.py](evidencias/150/interleave.py) roda o Counter (`run dev.aether.probes.counter -l --hold 1`) alternando dois binários na ordem ABBA por rodada, pelo executor de lotes (grupo `aet118`). Os binários são `mem43`, com o código de memória do commit dfe2ec6, e `mem44`, deste build. Os dois têm a mesma versão 0.6.4+44, para que nenhum cache favoreça um deles. O build 44 recompilado é idêntico byte a byte ao da matriz. O relatório só conta casos aprovados e exclui, nomeando, a sessão em que o Mac dormiu. Nesse caso, StartServices, medido pelo `elapsedRealtime` do convidado (BOOTTIME, que conta o sono), passa da duração monotônica do caso inteiro.

- **Lote 1** (`aet118/20261218-144528-8ce6d3f664`), 10 rodadas. Uma sessão do mem44 foi bloqueada porque a tela travou às 11h48. Outra foi excluída porque o Mac entrou em sono ocioso de 392 s, das 11h49 às 11h55, segundo `pmset -g log`, e o guest registrou StartServices de 398 353 ms. Ficaram mem43 n=10 e mem44 n=8.
- **Lote 2** (`aet118/20261218-145910-62e129e4f5`), 10 rodadas sob `caffeinate -di`, sem exclusões.
- Uma tentativa anterior (`aet118/20261218-144448-ccc4933945`) tinha posto os 20 casos numa só coorte. O executor os rodou em paralelo e o bloqueio exclusivo recusou corretamente 19 com "aplicativo já aberto neste ambiente". Era erro do instrumento, que foi corrigido para um caso por coorte e não entra na comparação.

Lote 2 (10 contra 10), em ms:

| Métrica | mem43 mediana | mem43 p95 | mem44 mediana | mem44 p95 |
|---|---|---|---|---|
| StartServices | 4926 | 5252 | 4127 | 4564 |
| preparação até o primeiro quadro | 9299 | 11 056 | 8216 | 9315 |

Os dois lotes juntos (mem43 n=20, mem44 n=18, [interleave-b44.jsonl](evidencias/150/interleave-b44.jsonl)), em ms. A dispersão é o desvio absoluto mediano.

| Métrica | mem43 mediana | mem43 p95 | mem43 dispersão | mem44 mediana | mem44 p95 | mem44 dispersão |
|---|---|---|---|---|---|---|
| StartServices | 4939,5 | 5252 | 32,5 | 4139 | 4564 | 39 |
| startBootstrapServices | 2015 | 2084 | 10 | 1794 | 1938 | 20,5 |
| startOtherServices | 2844 | 3083 | 23 | 2281 | 2641 | 14,5 |
| InitBeforeStartServices | 984,5 | 1019 | 11 | 828 | 862 | 3,5 |
| StartPackageManagerService | 1355,5 | 1382 | 7 | 1276 | 1412 | 15,5 |
| preparação até o primeiro quadro | 9423,7 | 9981,5 | 183,2 | 8161,1 | 9315,3 | 138,5 |
| SystemServer até as ofertas | 4469 | 5271,5 | 151,2 | 3985,7 | 4475,7 | 44,8 |

`package_binder` teve mediana igual (1233 e 1245 ms) e p95 maior no mem44 (1708 e 2198 ms). É uma espera de binder com dispersão alta nos dois regimes (desvio absoluto mediano de cerca de 150 ms). Fica registrada como observação, sem atribuição ao build.

**Perfil** (`aet118/20261218-150546-2dff268e4e`, Counter, 9 s desde o spawn do worker `dex-high-heap`, [mem43](evidencias/150/profile-b44-mem43.txt) e [mem44](evidencias/150/profile-b44-mem44.txt)), em fatia da CPU ocupada:

| Medida | mem43 | mem44 |
|---|---|---|
| Amostras ocupadas | 6234 | 5790 |
| `AddressSpace::accessible` | 7,3% | 0,1% |
| `AddressSpace::remove` | 1,3% | menos de 0,1% |
| Categoria aether-memory | 9,6% | 1,1% |
| `__psynch_mutexwait` (espera de mutex) | 10,6% | 8,7% |

A primeira captura falhou no instrumento: o `llvm-objcopy` grava a cópia com o modo somente leitura da biblioteca instalada. A MiniDebugInfo descomprimida passou a ir para um arquivo próprio ([guest_profile.py](evidencias/134/guest_profile.py)). O [services_tree.py](evidencias/140/services_tree.py) também foi corrigido: uma etapa interna sem fechamento escondia o pai (StartServices faltava em 2 de 20 sessões). Agora o fechamento desempilha até a própria abertura.

**Critério de aceite atendido.** Matriz integral sem regressão. Fatia de `accessible` em 0,1%. StartServices e a abertura do Counter melhoraram na mediana (−16% e −13%) e no p95, com 10 sessões por regime no lote limpo e 18 a 20 no conjunto.

**Observações para os próximos lotes.**

- `AddressSpace::outside` (mod.rs) ainda percorre `owned` linearmente (0,4%). É a mesma técnica, em lote futuro.
- As linhas do lançador nativo do ART (`aether-system-server-launch`) saem no fuso local do host, e as do logger Java em UTC. O fuso do convidado muda durante o boot. Isso é só observação de diagnóstico, sem efeito nos contratos medidos.
- Restam a interpretação (23,7%), a abertura e verificação de DEX (13,0%, `adler32_simd_` sozinho com cerca de 12%) e a verificação de métodos (7,9%). São as frentes estruturais do ART: vdex, imagem de boot e Nterp.

## Build 45 · `outside` por janela

18/12/2026, versão 0.6.4+45. `AddressSpace::outside` passou a usar `gaps()`, que começa no primeiro mapeamento que termina depois do início da faixa (`partition_point`) e para no primeiro que começa no fim dela ou depois. Antes, percorria `owned` inteiro. `windowed_gaps_match_the_linear_scan` compara `gaps()` com a varredura anterior em 3000 passos pseudoaleatórios, com faixas que começam e terminam em lacunas, dentro de mapeamentos, nas bordas, antes do primeiro e depois do último, além de faixas vazias.

Validação:

- matriz 45a 52/52 e auditorias 11/11, com o aviso de leitura da [AET-151](151-leitura-antecipada-classpath.md) ainda no build;
- depois da retirada do aviso, repetição seletiva dos afetados 11/11: fmt, `recovery`, testes de memória, clippy keystore e nativo, build, versão, v6-public, v6-temporary, Counter, diff-check e marcos.

Nenhum ganho de tempo é declarado para esta mudança: a fatia de `outside` era de 0,4%.
