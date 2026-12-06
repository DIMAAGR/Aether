# AET-094 — Medir o throughput sustentado do ART interpretado

**Estado** — Planejada.  
**Dependências** — [AET-023](023-dex-interpretado.md), [AET-092](092-trace-configuravel.md).

Tarefa técnica de desempenho e prioridade imediata da trilha. Ela fornece a baseline das tarefas posteriores. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Medir o ART interpretado separando a preparação do runner, a inicialização do runtime, a primeira execução de bytecode, o regime sustentado e o encerramento. Comparar com a mesma variante no emulador e com o ART original.

## Contexto

As fixtures da AET-023 duram de 50 a 200 ms. Nesse intervalo, a inicialização e o encerramento dominam, e a medição não mostra o custo por operação em regime. O harness `art-high-heap-bench.py` já alterna o `aether`, o `android-ss` e o `android-cmc` com os mesmos DEX e opções.

## Escopo

- Uma fixture DEX própria com cargas determinísticas e soma de verificação comum aos três ambientes:
  - alocação e coleta;
  - laço aritmético;
  - campos e arrays;
  - chamadas virtuais e de interface;
  - strings;
  - `synchronized`.
- Marcas de fase com poucas leituras de relógio. Elas não podem distorcer o caso medido na [AET-093](093-clock-gettime.md).
- Aquecimento descartado, iterações em regime e duração fixa ou contagem fixa registradas.
- Extensão do harness existente, sem script paralelo.

## Fora de escopo

JIT, imagem de boot e AOT, que ficam fora do perfil da AET-023 e na [AET-026](026-jit-memoria-executavel.md). Comparação entre runtimes diferentes do ART, que fica na [AET-064](064-bench-comparativo.md).

## Critérios de conclusão

- [ ] Publicar por ambiente e por fase a mediana, a dispersão e as amostras brutas, com somas de verificação iguais.
- [ ] Separar o tempo do processo do host, o tempo do convidado e o tempo de cada fase. As métricas sem equivalência direta, como já feito na AET-023, ficam à parte.
- [ ] Registrar o throughput em regime e as coletas por ambiente e indicar qual fase concentra a diferença.
- [ ] Verificar a baseline do M00.
