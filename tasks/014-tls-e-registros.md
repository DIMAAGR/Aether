# AET-014 — Validar TLS e registradores do convidado

**Estado** — Concluída para o ponteiro de thread no perfil ARM64 de 16 KiB.

**Dependências** — [AET-009](009-abi-arm64.md), [AET-011](011-entrada-processo-elf.md). O prefixo já observado na [AET-012](012-bionic-e-linker.md) fornece o caso do linker.

## Entrega

Verificar o estado por thread de Bionic e as transições entre código convidado e host.

## Critérios de conclusão

- [x] Demonstrar valores de TLS independentes em duas threads e preservação do contexto necessário nos callbacks.
- [x] Registrar dependências de ponteiro de thread e de x18 separadamente e testar criação e encerramento das threads.

[Referência de escopo](../docs/research/art.md)

## Execução e limites

O mesmo trecho ARM64 leu as células 41 e 73 antes da suspensão das duas threads. O pai confirmou SIGSTOP com waitpid antes de autorizar a retomada. O Android preservou ambos os ponteiros. O controle Darwin perdeu os dois. Com a adaptação do Aether, as leituras após SIGCONT devolveram 41 e 73, os callbacks observaram seus dados pthread e cada destrutor executou uma vez. A prova de regressão também compara GPR, SP, Q0–Q31, NZCV, FPCR e FPSR, exercita x16, LR e XZR e verifica a restauração da sessão anterior. x18 tem contrato separado. O perfil de TLS não fornece um ShadowCallStack. [Observações das threads](../tests/differential/resultados/aet-014-tls.json) · [ADR 011](../docs/decisions/decisoes.md#adr-011--ponteiro-de-thread-android-no-backend-macos)

No linker de referência, 663 leituras e uma escrita receberam desvios. O LLDB conferiu cada destino e cada retorno, o símbolo de destino dos literais e as duas páginas adicionais RX. O ponteiro entregue em x0 em +0xaa6ac estava na célula da thread em +0xb9f24, onde x8 continha 172. O controle original também pode ser reproduzido com `tests/differential/host/bionic-prefix.sh --through-tls`. A observação adaptada faz parte de `tests/verify.sh --android`. A etapa ordinária de preparação só atesta a carga. [Hashes do ELF, texto e trechos auxiliares no caso entry_bionic](../tests/differential/resultados/aet-014-android15-16k.json)

## Custo no M3

Medianas de sete amostras em release. A carga inclui a conferência do perfil, preparação e mapeamento do intérprete. O laço de controle estima o piso de medição. A janela com callback mede o custo conjunto das transições. As amostras brutas permitem avaliar dispersão e repetir a medição com outra carga de máquina.

| Operação | Original | Adaptada |
| --- | ---: | ---: |
| Carga do linker | 0.21 ms | 1.45 ms |
| Laço de controle | 0.32 ns | 0.32 ns |
| Leitura isolada | 0.32 ns | 14.27 ns |
| Par leitura e escrita | 0.32 ns | 28.14 ns |
| Janela com callback | 2.90 ns | 132.60 ns |

A [AET-090](090-otimizacao-tls.md#resultados) adotou o stub da convenção TLV, que custa 1.95 ns por leitura e 3.54 ns por par, e manteve a ponte desta tarefa como referência selecionável no harness. A preservação de x18 e da ShadowCallStack é tratada separadamente, como fidelidade e segurança, na [AET-091](091-x18-e-shadow-call-stack.md).
