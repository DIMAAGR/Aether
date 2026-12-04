# AET-017 — Validar sinais e retomada de contexto

**Estado** — Planejada.  
**Dependências** — [AET-014](014-tls-e-registros.md).

## Entrega

Provar o caminho de uma falha tratada que deva retomar a execução do convidado.

## Critérios de conclusão

- [ ] Comparar entrega, máscara, contexto observado e resultado após retomada com a referência.
- [ ] Confirmar que uma falha sem tratamento continua visível ao supervisor.

[Referência de escopo](../docs/research/art.md)

## Fronteira atual do bootstrap

O worker executa a criação da pilha de sinal e aplica a guarda com mprotect. A próxima syscall observada é sigaltstack (132). A conclusão requer a instalação da pilha, o handler, máscara e contexto durante a entrega, a retomada e uma falha sem handler observada pelo supervisor. A validação deve incluir os efeitos sobre x18 quando o modo customizado for usado. [Bootstrap](012-bionic-e-linker.md) · [AET-091](091-x18-e-shadow-call-stack.md)
