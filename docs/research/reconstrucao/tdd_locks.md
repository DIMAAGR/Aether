# AET-251 · E60 · Locks de arquivo Darwin

Revisão e08a3b6c. Consulta exata do plano do host e da tarefa no Context Mode, recorte por arquivo no índice local d96463b6f8f59c6b, contagens via ctx_execute no inventário local e conferência das linhas originais. RTK para estado Git e listagem operacional. O índice e o fechamento ficam com a coordenação.

## Decisão por método e consumidor

- Em `src/platforms/macos/memory/file.rs` 7 e 15, `lock_exclusive` e `lock_shared` tinham cinco chamadas sintáticas cada, sem repetição dentro de cada função. A repetição entre elas era converter o descritor, combinar o modo com LOCK_NB, chamar flock e devolver errno. Um único `try_lock` privado recebe `LockMode`, sem possibilidade de solicitar desbloqueio ou espera. Cada API preserva a seleção explícita. Segue uma chamada de sistema por tentativa, sem cache, nova guarda ou laço.
- `private_files.rs` 474–488. `Held::exclusive` e `shared` (quatro chamadas cada) recebem File por valor e transferem posse após sucesso. `Drop` (duas) libera explicitamente, inclusive quando outro descritor referencia a mesma descrição aberta. O unlock independente continua com LOCK_UN e fechamento como último recurso. Em `core/app/activity/visual/container.rs` 475, 651 e 690 a sessão compartilhada e as mutações exclusivas dependem de erros de contenção. Em `subsystems/android/permissions/decisions.rs` 89–90 o container compartilhado e o escritor exclusivo são recursos diferentes, com política de espera do próprio consumidor. Em `subsystems/linux/verity/store.rs` 134–135 a âncora e os objetos requerem duas aquisições reais. Nenhum desses consumidores precisou mudar.
- `WriterLease::acquire` 32 (cinco chamadas) fixa cópia do volume antes do lock exclusivo. `inode` 40 (duas), `lock_byte` 47 (cinco) e o ramo correspondente de Drop 64 continuam independentes. O contrato de faixa via F_OFD_SETLK é distinto da aquisição do arquivo inteiro e evita mexer nos descritores SQLite. A reversão se limita à junção das duas aquisições em file.rs. Sem alteração de CLI, Settings ou configuração.

## Prova independente

macOS 27.0 arm64, rustc 1.100.1, Python 3. Cada passagem usou o mesmo caso novo exato, com umask 022 restabelecido. O script extrai as funções reais e Held, compila com rustc em diretório temporário privado e vincula flock da libSystem com constantes Darwin declaradas na fixture. Limite externo de dez segundos para detectar espera indevida. O diretório é aberto separadamente para cada tentativa.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 tests/reconstrucao/locks.py two_readers_exclude_writer_until_last_guard_drops'
```

| Etapa | Registro privado | Saída | Duração observada por tentativa de escritor recusada em µs |
|---|---|---|---|
| Red | run-20261228-172556.pZKlDzgG | 101, dois pontos de aquisição onde se esperava um | 1,209 / 0,958 / 1,000 |
| Green | run-20261228-172609.8sK1XR11 | 0, um caso | 3,792 / 2,458 / 1,875 |
| Refactor | run-20261228-172619.fgRa9orz | 0, um caso | 3,667 / 2,125 / 1,417 |

O Red confirmou o contrato concorrente legado antes da asserção estrutural. Dois leitores coexistem. O escritor recebe WouldBlock e errno 35 com ambos e depois com um só. Ao retirar o segundo leitor o escritor entra mesmo com uma cópia do descritor ainda viva. Ele recusa leitor e segundo escritor. Após sua retirada um leitor entra. Green centralizou a aquisição. Refactor explicitou o retorno nos dois ramos e delimitou a extração da função de desbloqueio.

Os tempos incluem a tentativa via Held e o fechamento na recusa. São amostras diagnósticas, sem inferência de ganho. A prova usa descrições abertas concorrentes no mesmo processo. Não exercita fork, herança real, lock de faixa, sinais, procfs, build do produto ou bateria. Os demais critérios da AET-251 seguem pendentes.
