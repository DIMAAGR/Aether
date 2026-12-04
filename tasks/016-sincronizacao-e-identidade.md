# AET-016 — Comparar identidade de thread e sincronização

**Estado** — Em andamento. set_tid_address comparado na thread inicial.

**Dependências** — [AET-014](014-tls-e-registros.md).

## Entrega

Validar uma operação de sincronização e os identificadores de thread que o runtime observa.

## Critérios de conclusão

- [ ] Comparar caso de sucesso, erro e timeout e verificar que cada thread observa a identidade prevista.
- [ ] Registrar a condição que exige a operação e o comportamento em caso de encerramento.

[Referência de escopo](../docs/research/art.md)

## Primeiro contrato observado

A syscall 96 registra um endereço por thread e retorna o TID. A fixture compara o retorno com gettid e getpid, confere a célula intacta e testa substituição por outro endereço, um endereço inválido e um nulo. A chamada só registra o endereço. O worker tem um único usuário do espaço de endereços. A limpeza e o futex quando uma thread sai de um espaço compartilhado continuam em aberto. [Linux 6.6](https://github.com/torvalds/linux/blob/v6.6/kernel/fork.c) · [Fixture](../tests/fixtures/linux-memory/tid_address.txt)

No M3, o linker original executou getpid, gettid, mmap, set_tid_address e outro gettid. O próximo contrato é faccessat (48). O trace Android identifica a primeira consulta como /dev/urandom. [AET-067](067-system-probe-recursos.md)

[Evidência do bootstrap](../tests/differential/resultados/aet-016-bootstrap.json) · [Resultado diferencial](../tests/differential/resultados/aet-016-android15-16k.json)
