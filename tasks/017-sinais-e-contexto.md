# AET-017 — Validar sinais e retomada de contexto

**Estado** — Concluída para a falha síncrona do System Probe.
**Dependências** — [AET-014](014-tls-e-registros.md).

## Entrega

Provar o caminho de uma falha tratada que deva retomar a execução do convidado.

## Critérios de conclusão

- [x] Comparar entrega, máscara, contexto observado e resultado após retomada com a referência.
- [x] Confirmar que uma falha sem tratamento continua visível ao supervisor.

[Referência de escopo](../docs/research/art.md)

## Evidência

O linker original instalou a pilha alternativa sobre 32 KiB após criar a guarda, registrou as disposições usadas na inicialização e preservou a máscara ao trocar o TLS. A reserva da pilha ativa é protegida contra alterações da memória convidada até a restauração da pilha anterior.

`signal_context` executa a mesma leitura ARM64 de endereço nulo nos dois sistemas. O handler observa SIGSEGV, endereço de falha, PC, pilha alternativa e a máscara efetiva. A edição do PC e de x0 no contexto retorna 42. A máscara anterior é restaurada e um filho sem handler termina por SIGSEGV observado por `waitpid`. O Aether traduz GPR, SP, PC, NZCV e FPSIMD para a ABI AArch64 Linux. A retomada da prova preserva SP e valida o PC dentro da janela de código admitida. O valor de x18 vem da célula lógica da thread. [Diferencial M02](../tests/differential/resultados/m02-bootstrap-android15-16k.json)

A divergência histórica SIGBUS/SIGSEGV permanece na baseline. O perfil não promete entrega durante uma ponte, sinais Linux sem contraparte Darwin, `rt_sigreturn` arbitrário ou retomada fora da janela RX validada. [ADR 013](../docs/decisions/decisoes.md#adr-013--x18-auditado-e-sinais-no-processo-de-prova)
