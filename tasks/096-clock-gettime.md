# AET-096 — Investigar e otimizar `clock_gettime` do convidado

**Estado** — Adiada. O identificador inválido foi corrigido. A comparação sob carga estável e a decisão final sobre as alternativas permanecem abertas.

**Dependências** — [AET-019](019-syscall-direta.md), [AET-095](095-trace-configuravel.md).

Retomar após M06 conforme a causa atribuída pela [AET-116](116-coordenacao-otimizacoes.md) a partir dos cenários da AET-043. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Identificar quem consulta o relógio, quais relógios e com que frequência. Medir o custo por chamada e escolher, com evidência, o caminho que preserva a semântica Linux e reduz esse custo.

## Fatos medidos

- Das 20.729 syscalls registradas numa execução de `references`, 17.163 são `clock_gettime` (nr 113). [Evidência](evidencias/023-apex-0004.txt)
- No Android de referência, essas consultas passam pelo vDSO e não entram no kernel. No Aether, o auxv sem `AT_SYSINFO_EHDR` leva o Bionic ao wrapper `svc`, mediado pela ponte. [AET-019](019-syscall-direta.md) · [ADR 014](../docs/decisions/decisoes.md#adr-014--mediação-localizada-de-syscalls-linux)
- A AET-019 validou só `CLOCK_PROCESS_CPUTIME_ID`. Os relógios dessas 17 mil chamadas ainda não foram identificados.

## Hipótese

A mediação de `clock_gettime` explica a maior parte dos cerca de 60 ms que separam o convidado do Android depois de descontar o trace. A hipótese depende da contagem por relógio e do custo por chamada.

## Investigação

1. Contar por `clockid` e por sítio chamador: Bionic, ART, logger e `-verbose`. Repetir com as opções de log mínimas para separar o diagnóstico do runtime.
2. Medir o custo por chamada no caminho atual, num laço de fixture própria, com o piso do laço de controle.
3. Comparar as alternativas:
   - caminho rápido no despacho existente, sem mudar a fronteira;
   - adaptação localizada do sítio do Bionic, como no TLS da [AET-090](090-otimizacao-tls.md);
   - vDSO fornecido pelo Aether via `AT_SYSINFO_EHDR`, que muda o ABI exposto e exige ADR.

## Restrições

- Mesma semântica por relógio: monotonicidade, resolução, `EINVAL` para relógio inválido, `EFAULT` e retomada de sinal entre chamadas. Os relógios de CPU por processo e por thread mantêm sua fonte.
- Valores em cache ou granularidade grossa só para relógios com essa semântica no Linux, como `*_COARSE`.
- Sem ABI privada do Darwin no caminho de produção. W^X e publicação única em RX.

## Critérios de conclusão

- [x] Registrar contagem por relógio e por chamador, e o custo por chamada no caminho atual.
- [x] Acrescentar à suíte diferencial casos para cada relógio observado, com os mesmos oráculos no Android e no Aether.
- [ ] Registrar alternativas, custo medido e decisão. Adotar só se o ganho superar a dispersão da baseline no harness do ART e no laço isolado.
- [x] Verificar a baseline do M00. O mecanismo do ADR 014 segue em uso.


## Custo e atribuição observados

A fixture `clock_bench.c` registrou sete pares por relógio alternando um laço de 200 mil consultas com um controle sem chamada. Foi o mesmo ELF nos dois ambientes. O Aether executou sem trace. A mediana abaixo desconta o controle em cada par. O diferencial validou os valores, as sentinelas e `EFAULT` pela syscall direta para os seis IDs, além de monotonicidade onde aplicável. Para o identificador inválido da fixture, o Android devolveu `EINVAL` e o Aether registrou a syscall pendente e encerrou com status 3 nos dois modos de trace. Essa foi a divergência observada na primeira medição. A correção e o novo controle estão registrados abaixo. A prova anterior de relógio de CPU repetiu a retomada de sinal. [Harness](../tests/differential/clock-bench.sh) · [Evidências](evidencias/095-097-medicoes.tsv)

| ID Linux | Relógio | Aether, ns mediana (mín–máx) | Android, ns mediana (mín–máx) |
| ---: | --- | ---: | ---: |
| 0 | Realtime | 1.074,35 (1.052,77–1.138,97) | 13,52 (13,22–13,70) |
| 1 | Monotonic | 1.071,27 (1.061,16–1.089,88) | 13,50 (13,25–13,76) |
| 2 | Process CPU | 1.222,93 (1.220,30–1.229,72) | 168,45 (168,25–169,30) |
| 3 | Thread CPU | 1.149,82 (1.134,12–1.183,80) | 160,69 (160,47–162,10) |
| 6 | Monotonic coarse | 1.091,79 (1.066,74–1.125,81) | 2,34 (2,31–2,60) |
| 7 | Boottime | 1.066,61 (1.060,69–1.369,72) | 13,40 (13,31–13,60) |

Uma build diagnóstica em árvore separada contou o relógio e atribuiu a origem pelo LR convidado salvo pelo stub. A captura ficou fora dos tempos e da mudança de produção. Com a fixture `references`, o perfil verboso registrou 17.163 consultas e o perfil com apenas log de GC registrou 17.153. Ambos tiveram 17.089 chamadas monotônicas em `libartbase.so`, dentre elas 12.570 em `art::NanoTime` e 4.516 em `art::MicroTime`. O relógio grosseiro veio de `libc.so` (36 e 35). O tempo real veio de `libbase.so` (27 e 18) e `liblog.so` (3 em ambos). As seis consultas de CPU do processo e as duas de CPU da thread vieram de `libartbase.so` nos dois perfis.

Multiplicar as contagens pelo custo marginal do laço estima cerca de 18 ms para as consultas monotônicas no Aether. É uma projeção, pois a fixture isolada e o ART têm comportamento de cache e concorrência diferentes. A ordem de grandeza fica abaixo de metade da diferença de cerca de 60 ms usada na hipótese. Mantive o despacho atual. O caminho rápido, a adaptação localizada do Bionic e um vDSO exposto pelo Aether ainda não tinham benchmark comparável naquela rodada. Nenhuma justificou mudar o contrato ou o ADR 014 nesta rodada. A M00 e a suíte contra o Android passaram. [Manifesto](evidencias/095-097-medicoes.tsv)


## Contrato do identificador inválido

A entrada usa `clockid_t` de 32 bits com sinal. IDs inequivocamente inválidos no recorte Android 15 retornam `-EINVAL` antes de consultar o endereço de saída. Os relógios válidos fora do perfil e as codificações dinâmicas que exigem resolução continuam com diagnóstico de pendência. O novo ELF conferiu três IDs inválidos (10, `INT32_MAX` e −1) com um endereço inválido de saída. No Android de 16 KiB e no Aether, a fixture observou `EINVAL` e terminou com status 0. Um número de syscall fora do contrato (1023) serviu de controle independente. O Android retornou `ENOSYS` e o Aether preservou o diagnóstico e o status 3 com e sem trace. [Implementação de referência](https://android.googlesource.com/kernel/common/+/034b4b4f1ba6b6ae48cf39927514af394614d350/kernel/time/posix-timers.c) · [Resultados e controles no Mac](evidencias/096-097-fronteira.tsv)

Os controles nativos mediram 525 ns para a consulta Mach e 457 ns para a cópia de 16 bytes. A diferença pareada do despacho genérico foi de 5 ns e cruzou zero. Os protótipos release do Bionic e do vDSO passaram pelo contrato do relógio no Mac. Em 21 pares por relógio e por rota, as medianas monotônicas foram 1.075 ns pelo caminho atual, 1.088 ns pela adaptação e 1.071 ns pelo vDSO. O protótipo vDSO conserva o handler e a validação Mach. Os ganhos observados não justificam mudar o ADR 014. As seis rodadas pareadas no ART preservaram os oráculos e não mostraram ganho acima da dispersão. A comparação sob condições mais estáveis permanece aberta. [Controles e resultados](../docs/engineering/backend-memoria-convidada.md) · [Controles nativos](../docs/engineering/fronteira-mediacao-art.md)

## Extensão pós-M06 condicional · relógios por consumidor

A [auditoria do Counter](../docs/research/auditoria-workers.md) mediu cinco cargas de intérprete. Não há contagem da syscall 113 por thread no perfil público. A frequência de references não justifica otimização do Counter. Depende de atribuição na AET-095 e AET-043.

- [ ] Correlacionar pilhas quentes com IDs e consumidores em `src/subsystems/linux/dispatch.rs:152`, `clock.rs:5` (clock_gettime) e `mod.rs:838`. Manter fora desta extensão a mudança geral de ABI ou de timers.
- [ ] Apenas se houver custo crítico, reutilizar `diagnostics.rs:235` para comparar ponte atual e handler direto controlado com a distribuição medida, distinguindo custo do observador. Testar relógio inválido, ponteiro inválido no harness isolado, concorrência, monotonicidade e limites de representação. Comparar retornos, erros e semântica com Bionic Android para o mesmo conjunto.
- [ ] Exigir equivalência e redução reproduzível além da dispersão em pares alternados isolados e no Counter integrado. Descartar pares com alteração de carga, horário ou versão. Manter a ponte atual se houver regressão, exposição de memória ou ausência de ganho. Nenhum ganho novo medido.
