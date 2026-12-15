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

## Checkpoint 2 · Espera compartilhada do Binder

[Resultados](evidencias/130-binder.tsv) e [por processo](evidencias/130-binder-workers.tsv). Mesmo Mac, volume, cliente, APK e perfil window da [campanha](evidencias/119-ab.md), contadores ligados e métricas de mídia sem destino desativadas. Controle 69c66e8 e duas repetições com espera por evento. Reusar home_results.results e environment_identity.observe com activation.jsonl, saída original e hashes de settings_secure.xml antes e depois. O tempo session_ms começa em session.prepare e termina em activity.application.observed. Não inclui compilação. CPU somada somente nos intervalos dos processos instrumentados. A extração inicial tentou ler a última amostra incompleta e falhou em 120224.LIctTEV7. Reprocessamento após saída em 120239.7SYm5DjZ.

O broker acordava a cada 5 ms por recepção ociosa. O [cliente nativo](../src/subsystems/android/binder/domain.rs) passa a esperar fora da trava do transporte pelo fechamento do escritor associado à fila. Cada entrega ou encerramento acorda os leitores para nova decisão do broker. Mesmo caminho de autorização e nenhum processo ou thread extra. Health e SurfaceFlinger mantiveram a consulta limitada neste ensaio por possuírem eventos próprios.

| Observação | Controle | Evento 1 | Evento 2 |
|---|---:|---:|---:|
| Wakeups de interrupção do broker | 80.172 | 29.225 | 30.142 |
| CPU do broker em ms | 3.164,58 | 1.531,62 | 1.363,66 |
| Chamadas Unix de netd | 16.442 | 502 | 501 |
| Sessão até aplicativo em ms | 52.845,25 | 51.846,16 | 54.381,52 |

Amostra exploratória sem ganho demonstrado de latência. Nas três sessões, sete eventos, CE observado, cinco negativas, seis verificações de revogação, 45 filhos recolhidos e zero SIGKILL. Todas reprovadas com 34 chamadas de áudio rejeitadas. Persistem aviso de autorização do Keystore, 10 rejeições gráficas e timeout de 30 s. Não promover a AET-030. Testes de cancelamento de uma espera, entrega e encerramento em parcel.rs. 290 testes com keystore em 120316.4PLEM9pR, Clippy em 120328.f1Be9HEi e M00 em 120338.vk19vr1p aprovados.

## Aplicação por dono

Parte da mesma revisão da [AET-125](125-qgk-servicos-sob-demanda.md). As linhas abaixo delimitam a prova atual e o que falta verificar.

| Nível | Mecanismo observado | Prova ou lacuna |
|---|---|---|
| Core | Supervisor possui Child e consulta try_wait antes de aguardar NOTE_EXIT. | Checkpoint 1 mede a espera. Consultar saída imediata não concede uma capacidade. Medir também os leitores de saída. |
| Ambiente | Domain.install_context serializa posse exclusiva com política e last_uid. A revogação retira prontidão. | Verificar concorrência entre substituição e revogação. Separar disponibilidade do ambiente e boot Android. |
| Serviço | HostClient pede entrega e dorme sem reter a trava de RPC. | Checkpoint 2 mede espera. Testar contenção e encerramento com clientes simultâneos. |
| Subgate | O observador de energia serve assinantes de IHealth. | Testar aquisição agrupada de observador, leitura e referência Binder, falha parcial, compartilhamento e liberação final. |
| Recurso | A fila compartilha o sinal entre esperas elegíveis. NodeHold separa posse e confirmações pendentes. | Teste de cancelamento de uma cópia e fechamento. Medir FDs retidos quando todos desistem sem chegar mensagem. |
| Consumidor | Callback identificado por handle mantido até retirada ou morte. APK observado até destroy. | Provar revogação e restituição por geração de sessão, janela e display. Destroy isolado não comprova Free. |

Retain, Trim, Suspend, Resume e Reset exigem demonstração de necessidade por dono. Não reter um observador sem assinantes apenas para exercitar a política. Inspect deve observar inclusive ausência de recursos sem provocar ativação. Considerar custo da coleta na comparação com a campanha sem instrumentação. Revisar os demais componentes antes de encerrar esta tabela.
