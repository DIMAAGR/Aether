# AET-130 — Consolidação operacional do Core ao M05

**Estado** — Em andamento. Bloqueia o M06 conforme [ADR 068](../docs/decisions/decisoes.md#adr-068--consolidação-operacional-antes-do-m06). Manter a organização física. Usar checkpoints por responsabilidade e preservar tentativas reprovadas.

## Ordem e saída

- [ ] Auditar por dono todos os componentes do Core, interfaces, shared, platforms e subsistemas M00–M05. Para cada desvio registrar teste, correção ou justificativa verificável. Um inventário não encerra a auditoria.
- [ ] Verificar o [QGK operacional](125-qgk-servicos-sob-demanda.md#auditoria-por-nível) com aquisição, preparação concorrente, prontidão, referência direta, retirada por consumidor e liberação física. Justificar a escolha de índice, resolução, roteamento, ciclo e política pelo contrato real.
- [ ] Fechar AET-030, 031 e 128 com a sessão integral, sete eventos, identidade, autorização, negativa, persistência e saída. Manter [49 observações](evidencias/030-identidade.tsv) como controle.
- [ ] Retirar do harness a composição operacional e provar a rota CLI headless sem HOME, boot global ou conta de dispositivo como requisito artificial. Preservar o controle e os contratos reais de Direct Boot e CE.
- [ ] Validar AET-119, autoridade nativa de janelas com gerações e reversão pelo WMS. WindowFocus cobre apenas foco.
- [ ] Com AET-043 e 116 medir e corrigir ELF, ART, runner, JNI, Binder, TLS, syscalls, memória, processos, I/O e caches. Repetir para os gargalos residuais. Avaliar APFS, Darwin e Metal onde aplicáveis ao recorte atual.
- [ ] Aprovar M00, diferenciais e controles de segurança em cada mudança. Demonstrar extensibilidade com uma segunda capacidade sem alterações generalizadas.
- [ ] Publicar custo residual e limites demonstrados. Metas aspiracionais abaixo de 500 ms a frio e 100 ms em ambiente ativo, reativação mínima, nenhum despertar periódico dispensável, repouso próximo de zero e dormência sem processos próprios quando possível. Distinguir provisionamento, frio e reabertura. Não descontar falhas nem alterar o relógio de início.

## Checkpoint 1 · Supervisor de processo

Em 535ca72 a CLI resolvia a chamada e iniciava o filho diretamente, mas consultava try_wait a cada 5 ms. [Supervisor](../src/core/app/supervisor.rs) mantém posse exclusiva do Child. [Darwin](../src/platforms/macos/process.rs) observa NOTE_EXIT em kqueue privado de uso único, com prazo monotônico, tratamento de interrupção e nova consulta após o registro. O status vem do filho recolhido, inclusive se terminou antes do registro. A fila pertence à chamada e é fechada por RAII. Erro do observador não abandona o filho. Mantidos os dois leitores para drenar saídas independentes sem bloquear o processo. Avaliar o custo deles separadamente.

[Dez pares em ordem alternada](evidencias/130-supervisor.tsv), mesmo Mac, build de teste, mesmo [driver](../tests/support/supervision_bench.rs). Medianas por lote. CPU somente do pai e wakeups por proc_pid_rusage V2. Não atribuir os resultados ao caminho de abertura do APK.

| Lote | Parede antes → depois | CPU antes → depois | Wakeups ociosos | Wakeups de interrupção |
|---|---|---|---|---|
| 20 filhos true | 130,915 → 31,344 ms | 7,860 → 6,420 ms | 1 → 0 | 20 → 0 |
| 1 filho sleep 400 ms | 412,379 → 407,019 ms | 1,959 → 0,540 ms | 0,5 → 0 | 66,5 → 0 |

Para reproduzir, compilar o mesmo driver em cada revisão com cargo test --locked --test supervision_bench --no-run, conservar os dois executáveis e alternar AB e BA cinco vezes cada. No controle usar os três arquivos de produção de 535ca72 com o mesmo alvo de Cargo. A ligação rustc avulsa inicial falhou em 115419.VBuu828q. Builds por Cargo 115448.i8w99tUB e 115529.nddvpEJI. Série 115542.owNYOjY5, 289 testes com keystore em 115613.2e7GGa7N e baseline M00 em 115625.tzpGe3IW aprovados. Prefixo local run-20261215-.
