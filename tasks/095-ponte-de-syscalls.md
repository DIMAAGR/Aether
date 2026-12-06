# AET-095 — Especializar a ponte de syscalls

**Estado** — Condicional. Ativada se a [AET-094](094-throughput-art.md) atribuir à transição da ponte uma parcela mensurável depois da [AET-093](093-clock-gettime.md).  
**Dependências** — [AET-092](092-trace-configuravel.md), [AET-094](094-throughput-art.md).

Tarefa técnica de desempenho de prioridade posterior. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Medir o custo fixo de cada syscall mediada, separando o quadro da ponte, o despacho Rust e a operação Darwin. Especializar só o que a medição apontar, sem mudar contratos.

## Contexto

Uma execução de `references` media cerca de 20,7 mil syscalls. A ponte salva o estado completo do convidado, inclusive Q0–Q31, NZCV, FPCR e FPSR, e chama `aether_linux_svc`. A [AET-090](090-otimizacao-tls.md) especializou a ponte de TLS escolhendo a estratégia antes da publicação RX, sem dispatcher no caminho quente. Esse é o precedente de método. A [AET-091](091-x18-e-shadow-call-stack.md) define a troca de x18 por ponte. A [AET-017](017-sinais-e-contexto.md) mantém a entrega de sinal dentro da ponte como condição de revisão.

## Restrições

- ABI do convidado preservada depois de cada syscall: GPR, SP, Q0–Q31, NZCV, FPCR e FPSR.
- A escolha da variante por sítio ocorre antes da publicação RX. Nenhum caminho escreve em código executável depois.
- O subsistema Linux continua validando posse e argumentos. Nenhuma syscall passa direto ao Darwin.
- Coordenação com x18, da AET-091, e com sinais, da AET-017.

## Critérios de conclusão

- [ ] Registrar o custo por componente da transição e a distribuição de syscalls por número nas fixtures do ART.
- [ ] Registrar as alternativas, a classificação (produção, requer ADR ou experimento) e a decisão.
- [ ] Adotar só com ganho acima da dispersão, sem regressão nos diferenciais das AET-014 a AET-019 nem na baseline do M00.
- [ ] Atualizar o ADR 014 se a fronteira mudar.
