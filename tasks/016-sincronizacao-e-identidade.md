# AET-016 — Comparar identidade de thread e sincronização

**Estado** — Concluída no perfil de threads anexadas ao mesmo espaço convidado.

**Dependências** — [AET-014](014-tls-e-registros.md).

## Entrega

Validar uma operação de sincronização e os identificadores de thread que o runtime observa.

## Critérios de conclusão

- [x] Comparar caso de sucesso, erro e timeout e verificar que cada thread observa a identidade prevista.
- [x] Registrar a condição que exige a operação e o comportamento em caso de encerramento.

[Referência de escopo](../docs/research/art.md)

## Primeiro contrato observado

A syscall 96 registra um endereço por thread e retorna o TID. A fixture compara o retorno com gettid e getpid, confere a célula intacta e testa substituição por outro endereço, um endereço inválido e um nulo. A chamada só registra o endereço. O worker tem um único usuário do espaço de endereços. A prova concorrente abaixo cobre a limpeza e o despertar quando outra thread ainda compartilha o espaço. [Linux 6.6](https://github.com/torvalds/linux/blob/v6.6/kernel/fork.c) · [Fixture](../tests/fixtures/linux-memory/tid_address.txt)

No M3, o linker original executou getpid, gettid, mmap, set_tid_address e outro gettid. O próximo contrato é faccessat (48). O trace Android identifica a primeira consulta como /dev/urandom. [AET-067](067-system-probe-recursos.md)

[Evidência do bootstrap](../tests/differential/resultados/aet-016-bootstrap.json) · [Resultado diferencial](../tests/differential/resultados/aet-016-android15-16k.json)

## Prova concorrente

No M3, duas threads anexadas à sessão exercitam o mesmo dispatcher Linux. Na referência, clone cria a thread que executa as syscalls reais. O roteiro verifica TIDs positivos, distintos e estáveis com um PID comum, wake de um waiter, EAGAIN por valor diferente, EINVAL por desalinhamento, EFAULT por ponteiro de timeout inválido e ETIMEDOUT após 25 ms pelo relógio monotônico. Ao sair, a thread zera a célula registrada e acorda o waiter quando ele já está inscrito. A fixture também exige que a fila esteja vazia depois do término.

A sessão usa futex de comparação e espera relativa em palavras de dados do mesmo processo. O backend usa threads do host com anexação explícita. A criação de threads por syscall clone e sinais que interrompem uma espera entram quando exigidos pelo runtime e pela integração de sinais. [Roteiro](../tests/fixtures/linux-memory/futex.txt) · [Saída da thread no Linux](https://github.com/torvalds/linux/blob/v6.6/kernel/fork.c) · [Consumidor Bionic](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/libc/bionic/pthread_join.cpp)

[Relatório diferencial do M02](../tests/differential/resultados/m02-contratos-android15-16k.json)
