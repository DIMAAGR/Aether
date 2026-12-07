# AET-102 — Investigar sincronização, locks e o codec de referências

**Estado** — Condicional. Ativada se a [AET-097](097-throughput-art.md) não explicar a diferença de pausa de GC e de tempo de usuário pelos itens das AET-095 a AET-099.  
**Dependências** — [AET-097](097-throughput-art.md).

Tarefa técnica de desempenho de prioridade posterior. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Atribuir a diferença restante entre o Aether e a mesma `libart` no emulador. Os candidatos são `futex` e espera de threads, suspensão para coleta, chamadas Mach dentro da pausa (`mprotect` do from-space e `madvise`) e o codec de referências da variante.

## Fatos medidos

- **Pausas de GC:** no Aether, 1,7 a 1,9 vez as do `android-ss`, com o mesmo binário, as mesmas coletas e o mesmo heap Java. [Evidência](evidencias/023-apex-0004.txt)
- **Tempo de usuário em `references`:** 0,12 s no Aether, contra 0,045 s no `android-ss`. O valor do Aether inclui a preparação do runner.
- **Consulta por página em `MADV_DONTNEED`:** já foi substituída por uma consulta por região. As pausas caíram de cerca de 10 ms para 0,5–0,6 ms.
- **Codec:** a baseline da arena mediu as formas `ADD`, `ORR` e `UXTW` fundido. O codec em execução no ART ainda não foi medido. [Baseline da arena](../docs/engineering/baseline-heap-art.md)

- **Monitor sem disputa:** na nova série da AET-097, oito processos tiveram zero futex nas janelas de `synchronized`. No DEX diagnóstico, o mesmo checksum com e sem monitor mostrou diferença pareada mediana de 2,17 ms por 100 mil iterações no M3. A medida agrega interpretação, acesso à thread e ao objeto e operações do monitor. A atribuição isolada e a comparação com o Android SS continuam pendentes. [Controles](../docs/engineering/backend-memoria-convidada.md)

## Coordenação

A escolha do codec é decisão da [AET-024](024-alternativas-art.md) e do [ADR 015](../docs/decisions/decisoes.md#adr-015--endereços-baixos-do-heap-art). Mudar os patches do ART exige uma nova APEX, com build no Colab, auditoria e admissão por hash. Por isso, a investigação usa perfilamento e a comparação com o `android-ss` antes de qualquer patch.

## Critérios de conclusão

- [ ] Atribuir com perfilamento, no Mac e no emulador, as fases da pausa de GC e do tempo de usuário.
- [ ] Separar o custo do runner do custo do runtime convidado.
- [ ] Registrar cada causa identificada, a correção proposta, o local (runner, Bionic ou patch do ART) e o custo de validação.
- [ ] Adotar só mudanças com ganho acima da dispersão, com as fixtures do ART e a baseline do M00 verificadas.
