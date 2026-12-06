# AET-096 — Investigar e otimizar `clock_gettime` do convidado

**Estado** — Planejada.  
**Dependências** — [AET-019](019-syscall-direta.md), [AET-095](095-trace-configuravel.md).

Tarefa técnica de desempenho e prioridade imediata da trilha. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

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

- [ ] Registrar contagem por relógio e por chamador, e o custo por chamada no caminho atual.
- [ ] Acrescentar à suíte diferencial casos para cada relógio observado, com os mesmos oráculos no Android e no Aether.
- [ ] Registrar alternativas, custo medido e decisão. Adotar só se o ganho superar a dispersão da baseline no harness do ART e no laço isolado.
- [ ] Atualizar o ADR 014 ou registrar uma ADR nova se o mecanismo mudar, e verificar a baseline do M00.
