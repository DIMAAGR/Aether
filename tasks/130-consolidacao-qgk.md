# AET-130 — Consolidação operacional do Core ao M06

**Marco de aceite** · [M16](../docs/roadmap/roadmap.md#provas-incrementais)

[Critérios de consolidação](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06) · Integrar AET-119, 125 e 132 com todas as AET-134 a 147. O controle de AET-133 permanece obrigatório.

[ADR 077](../docs/decisions/decisoes.md#adr-077--autoridade-do-quickcore-por-operação) · Consolidar a seleção do Core, as concessões por consumidor e a retirada por geração. [Cortes e pendências](evidencias/125/README.md).

[Medições de referência](evidencias/043/README.md) · Segunda campanha em execução. Retirada de produtores, esperas e identidade integram a primeira frente. Consolidar os demais consumidores e repetir as regressões na composição final.

[AET-132 · caminho de abertura](132-caminho-run.md) · Medir sessões públicas separadas do laboratório. Manter a prova de autorização, revogação e limpeza por consumidor ao adiar serviços e reutilizar artefatos.

**Dependências** — M06, AET-043, 116, 119 e 125. Incluir decisões e resultados aplicáveis das AET-044 e 129. Usar os cenários iniciais da AET-118.

**[Consolidação pós-M06](../docs/research/consolidacao-pos-m06.md)** — Consolidar Core, M05 e M06 juntos. Detectar transferência de custo entre processos e estado residual entre apps. Comparar os recortes individualmente e a composição completa contra a referência preservada.

**Aceite e reversão** — Exigir resultados por cenário e geração, consumo total, prova de último OUT, ausência de concessão obsoleta, reativação e compatibilidade após mudança de backend. Entregar composição reproduzível para o aceite final da AET-118. Reverter em ordem inversa e provar a recuperação. Aplicar os controles comuns de segurança, lote e evidência do plano.

[ADR 073](../docs/decisions/decisoes.md#adr-073--execução-por-aplicativo) · Medir a retirada de cada acoplamento ao modelo de dispositivo com apps gráficos, incluindo recursos residuais após o último consumidor.

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · Segunda campanha após M06. Exigir AET-119 e AET-125 para concluir antes do M07.

[Série final](evidencias/130-lab/README.md#comparação-final-sem-home) · 20/20 sessões. O primeiro uso de codecs locais reduz a mediana em 2,65 s. O servidor ainda ocupa 7,12 s entre criação e preparação do cliente. Resolver a aquisição antecipada do snapshot que excede o limite de 256 descritores no LaunchServices.

**[Abertura direta](evidencias/130-lab/README.md#perfil-direto)** · Abertura direta pelo diferencial, sem HOME instalada. IVold ordenado no perfil direto e guarda de persistência para pacotes. Ainda exigimos boot global, WMS e o supervisor da suíte. O apksim foi executado isoladamente.

**[Segundo ciclo da AET-130](evidencias/130-lab/README.md)** · O maior trecho consecutivo na janela mínima está entre criação do servidor e preparação do cliente, 8,422 s. Priorizar a restauração de armazenamento antes de promover a variante. A fila de custos, os experimentos e os limites de cada medida estão no laboratório. A decisão do ADR 066 continua em implementação. Investigar o [apksim](../docs/research/apksim.md) somente pelas interfaces disponíveis. A auditoria integral e a rota pública independente da HOME permanecem abertas.

**Estado** — Primeira campanha encerrada. Consolidação integral pendente entre M06 e M07 pelo [ADR 069](../docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha). Manter a organização física. Usar checkpoints por responsabilidade e preservar tentativas reprovadas.

## Segunda campanha após M06

- [ ] Comparar Core, Activity Probe e apps com interface, incluindo dois consumidores, cancelamento independente, dormência, reativação e retirada final. Separar instalação, abertura fria, quente, primeiro frame e repouso.
- [ ] Desacoplar trabalho dispensável de SystemServer e PackageManager. Medir primeira utilização e dependências internas antes de adquirir subgates recursivamente.
- [ ] Reduzir trabalho do ART, processos, threads, descritores, latência, memória residual e wakeups. Perseguir CPU ociosa próxima de zero e memória residual mínima. Registrar custos, regressões e reversão no laboratório existente.

## Ordem e saída

- [ ] Auditar por dono todos os componentes do Core, interfaces, shared, platforms e subsistemas M00–M05. Para cada desvio registrar teste, correção ou justificativa verificável. Um inventário não encerra a auditoria.
- [ ] Verificar o [QGK operacional](125-qgk-servicos-sob-demanda.md#auditoria-por-nível) com aquisição, preparação concorrente, prontidão, referência direta, retirada por consumidor e liberação física. Justificar a escolha de índice, resolução, roteamento, ciclo e política pelo contrato real.
- [x] [Fechar AET-030, 031 e 128](evidencias/030-lote.md) com a sessão integral, sete eventos, identidade, autorização, negativa, persistência e saída. Manter [49 observações](evidencias/030-identidade.tsv) como controle.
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

**21/12/2026.** A espera por evento passou a valer para todo leitor Linux. O `artd` tinha ficado na consulta de 5 ms, e isso travava instalações. [Causa, correções e medidas](evidencias/130/espera-artd.md).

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
| Core | Supervisor possui Child e consulta try_wait antes de aguardar NOTE_EXIT. | Checkpoint 1 mede a espera. Consultar saída imediata não concede uma capacidade. Os [leitores agrupados](evidencias/130-pipes.tsv) dispensam duas threads. |
| Ambiente | Domain.install_context serializa posse exclusiva com política e last_uid. A revogação retira prontidão. | Verificar concorrência entre substituição e revogação. Separar disponibilidade do ambiente e boot Android. |
| Serviço | HostClient pede entrega e dorme sem reter a trava de RPC. | Checkpoint 2 mede espera. Testar contenção e encerramento com clientes simultâneos. |
| Subgate | O observador de energia serve assinantes de IHealth. | Testar aquisição agrupada de observador, leitura e referência Binder, falha parcial, compartilhamento e liberação final. |
| Recurso | A fila compartilha o sinal entre esperas elegíveis. NodeHold separa posse e confirmações pendentes. | Teste de cancelamento de uma cópia e fechamento. Medir FDs retidos quando todos desistem sem chegar mensagem. |
| Consumidor | Callback identificado por handle mantido até retirada ou morte. APK observado até destroy. | Provar revogação e restituição por geração de sessão, janela e display. Destroy isolado não comprova Free. |

Retain, Trim, Suspend, Resume e Reset exigem demonstração de necessidade por dono. Não reter um observador sem assinantes apenas para exercitar a política. Inspect deve observar inclusive ausência de recursos sem provocar ativação. Considerar custo da coleta na comparação com a campanha sem instrumentação. Revisar os demais componentes antes de encerrar esta tabela.

## Checkpoint 3 · Observador de energia sob demanda

O [HAL de bateria](124-hal-bateria-rust.md) fazia cerca de 16 mil chamadas Unix por sessão mesmo recebendo poucas mensagens. Substituir a consulta periódica por um descritor privado de libnotify usando a mesma implementação do relógio. O primeiro assinante prepara a observação antes de ler a fonte. A aquisição de referência e o aviso de morte devem ter êxito antes da publicação local. Falha descarta a preparação por RAII. Consultas avulsas continuam diretas ao IOKit. A fila Binder e o descritor podem ficar prontos juntos. O serviço consome a notificação e volta ao broker sem perder a entrega. Sair ou morrer retira um assinante. A última saída libera registro e amostra.

[Ensaios](evidencias/130-health.tsv) e [processos](evidencias/130-health-workers.tsv) no perfil do checkpoint 2. Comparar o processo health entre início e before_stop. Nos controles c8043eef e 6b0aa719 foram 15.936 e 16.504 chamadas Unix, 8.537 e 8.792 trocas de contexto, 177,31 e 154,43 ms de CPU. Em cfb94011 foram 551 chamadas, 121 trocas e 9,84 ms de CPU com uma thread. Zero wakeups de interrupção atribuídos diretamente a health nos três. Os intervalos do broker incluem outros serviços. Um único ciclo completo após a mudança não demonstra ganho estável de latência. A referência das 14 respostas preserva as três diferenças já conhecidas. Sete eventos, saída supervisionada e erro global por 34 chamadas de áudio.

A primeira tentativa aac6f6b0 só observou application, create, start e resume. Não houve arquivo de ciclo validado nem amostra final comparável. A coluna observed_callbacks distingue o prefixo das linhas validadas em events. O timeout da transição acionou TaskSnapshotController e ScreenCapture.getNativeListenerFinalizer sem JNI antes de application. Esse caminho não ocorreu nos controles. Não atribuir causalidade ao HAL. Manter o prazo e investigar o registro original. A tentativa de compilação 120630.sCgyG6PZ falhou por sintaxe e nome ausente no teste. Corrigida em 120649.QqCv5cpn. Extração 121048.fsOU8Evw falhou pela ausência do fim de ciclo, preservado como ausente em 121102.LPlVnBAk. Testes com duas fontes prontas, falha de aquisição, saída individual e morte final em 120838.zSy8PTzQ (292 aprovados). Clippy 120858.MNlyPxp8.
Baseline M00 aprovada em 121049.f4vhcyp2.

## Checkpoint 4 · Inspect e política de áudio

No [domínio Binder de áudio](../src/subsystems/android/audio/mod.rs) cada sessão já possuía a política e um único consumidor da fila. Usar a mesma serialização. O SystemServer autenticado substitui listas de usos de sistema e UIDs de acessibilidade somente após validar todo o Parcel. Manter assistentes, acessibilidade e usos separados. Descartar com a sessão. Não há nova autorização de rota, gravação ou captura. O perfil limita as listas a 1.024 entradas e recusa excedentes. O upstream pode truncar. Não alegar paridade nesse limite.

A segunda mudança é Inspect. A consulta de contagem de portas e conexões aceita apenas a forma sem filtro e sem capacidade de saída usada no JNI r1. A topologia do domínio é imutável porque não há HAL conectado, mixes ativos, criação de patch ou operação de hotplug. Não confundir índices de volume com dispositivos. As duas respostas usam a geração inicial comum de AudioPolicyManager. Ao introduzir uma mutação, substituir a constante por geração do inventário real e testar a corrida entre consultas. Não há nova thread, registro, sessão de reprodução nem vetor de portas. O resultado contém status, geração, Int com zero e vetor vazio.

**Referência de código.** Android 15 r1, IAudioPolicyService.aidl, AudioPolicyInterfaceImpl.cpp (isSystemUsage, setSupportedSystemUsages, setA11yServicesUids, listAudioPorts), AudioPolicyManager.cpp (listAudioPorts, listAudioPatches, mAudioPortGeneration) e android_media_AudioSystem.cpp (consulta de contagem). O teste hospedado usa os clientes originais. Não houve nova captura das respostas de um HAL de referência.

[Resultados](evidencias/130-audio.tsv) e [processos](evidencias/130-audio-workers.tsv) com os mesmos controles de identidade, contador e ciclo do checkpoint 2. A primeira extração 121835.lKxSckyZ exigia marca de aplicativo na rejeição do ELF. Corrigida em 121840.k5usYHDw e repetida em 121937.xjBP3TUg. Ausência de serviço aparece como traço nas contagens de rejeição. Para reproduzir, usar session-companions.sh no perfil window do checkpoint 2. Contar mensagens audio: rejected por código e os pares de consultas no audio.stderr. Revalidar o traço com home_results.py e environment_identity.py. As colunas gate e exit são independentes.

| Ensaio | Mudança acumulada | Rejeições | Sessão até application |
|---|---|---:|---:|
| 2f206493 | Inventário desatualizado, execução recusada | sem serviço | ausente |
| 7b4ab2c2 | JNI do WMS admitido | 34 | 53.485,08 ms |
| 8dbe055f | Listas de política | 31 | 52.166,15 ms |
| 2012cc40 | Consulta de topologia | 27 | 52.100,85 ms |
| 83624c26 | Mesma implementação e verificação adicional do cliente | 27 | 51.436,75 ms |

As quatro rejeições de listAudioPorts deram lugar a uma consulta de portas e uma de patches. Duas transações a menos nesse trecho. O cliente deixou de registrar erro de atualização. Nenhum ganho de tempo atribuído isoladamente a Inspect. As quatro execuções admitidas tiveram sete eventos, cinco negativas, seis verificações de revogação e 45 filhos recolhidos sem SIGKILL. Todas falharam no critério global. Restam 4 chamadas de código 17, 12 de 19, 9 de 68, uma de 82 e uma de 54 no segundo nó. Preservar as negativas e investigar individualmente. Persistem as lacunas de Keystore, composição e espera do WMS.

Verificação conjunta dos checkpoints de JNI e áudio. 294 testes com keystore em 121658.tjEB1eHm, Clippy em 121941.t70Z64Sc e M00 em 121949.mbhDqLcO aprovados.

### Curvas de volume

Em seguida o cliente consultou a atenuação antes de qualquer reprodução. Reaproveitar os limites registrados por grupo no domínio. Calcular localmente com a curva r1 sem adquirir dispositivo, criar callback ou copiar a política inteira. A consulta recebe stream, índice e descrição nessa ordem. O setter existente recebe a descrição antes do índice. Manter o parser estrito para ambos.

Fontes AOSP android-15.0.0_r1 em frameworks/av, sob Apache-2.0. AudioPolicyInterfaceImpl.cpp, AudioPolicyManager::getStreamVolumeDB, computeVolume, VolumeCurve::volIndexToDb e Volume::getDeviceCategory. Tabelas audio_policy_volumes.xml do gerador e default_volume_tables.xml (700b3e3979801bc09875e948bfae489d4c488e8b17911e8dcc2eebbfd17bb4ec, 121913.8IoJrUju). Volume.h (222545b6253a2c2dcad7d43ea30b12668fdf33318f477898b87b41f8e22bc296, 122039.FAVgsgBc) classifica SPEAKER_SAFE como SPEAKER. Recorte com mídia nas categorias da curva padrão, exceto hearing aid, e alarme no alto-falante local. Sem chamadas ativas ou controle de volume absoluto. Nova rota ou driver exige rever a interação entre curvas.

f996cc23 teve 19 rejeições, uma por não reconhecer SPEAKER_SAFE. Clippy 122311.jR6ZfqUP detectou array_windows posterior ao Rust 1.85. A troca por iteradores zip preserva a versão mínima. 295 testes em 122328.IijnkhAO e Clippy em 122340.beWjcS6I aprovados.
Na repetição 83d6c768 o cliente aceitou as 12 consultas de atenuação, quatro de mídia e oito de alarme. Restaram 18 rejeições globais. Não há prova de reprodução física nem comparação numérica com uma saída real.

### Grupos, notificações e posse do AudioManager

O [gerador](../tests/fixtures/system-server/audio_strategies.py) deriva os 15 grupos da mesma configuração r1, preserva a ordem de EngineBase::listAudioVolumeGroups e os atributos da estratégia. Execução 122358.qJXHJD5x. AIDL AudioVolumeGroup em 122253.6AfAlteZ. A primeira entrega 1cef744d tornou visível a inicialização dos grupos pelo cliente e elevou as recusas de 18 a 95. O código 21 passou a resolver atributos pela tabela existente. Em 7ce6ca46 restaram 52 recusas, incluindo 47 com tipo zero e conexão vazia.

Em TF_ONE_WAY o [broker](../src/subsystems/android/binder/context_transport.rs) mantém UID e SID e suprime PID. Só o transporte escolhe a entrada assíncrona. Manter as exigências síncronas, validar também nó, interface e forma integral. A notificação legítima de systemReady em AudioFlinger.cpp chama getOrCreateAudioManager. No recorte sem threads de reprodução, gravação ou mmap, adquirir a referência Java via checkService após a notificação autenticada, uma vez, com slot separado e posse RAII. Liberar com o cliente. Não promover essa notificação a desbloqueio ou prontidão do ambiente. Controladores absolutos pertencem à política. Atenuação em dispositivo sob controle absoluto continua fora do perfil. Fontes Android 15 r1 AudioFlinger.cpp e AudioDevice/AudioDeviceAddress.aidl em 122544.VDAtYWhq.

Em 7439d167 a nova entrada interceptou indevidamente o método assíncrono do nó filho SoundDose. O teste do ciclo reprovou. Restaurado o caminho específico com validação da geração e dono. Em 8bee8c63 houve um acoplamento e uma liberação de AudioManager, quatro controladores, retirada do callback e 47 negativas. Mantido o exit 1 original. Em 123027.qmzljPkW passaram 298 testes e em 123034.atgUGyWQ passou Clippy.

### Diferencial sem saída de áudio

O controle anterior reprovava toda negativa de áudio. No recorte sem HAL essa regra exigiria aceitar um dispositivo inválido para obter sucesso. Em vez disso, preservar as recusas como resultados obrigatórios e diferenciá-las de operações desconhecidas. O código Java r1 AudioService.selectOneAudioDevice devolve DEVICE_NONE quando o conjunto está vazio. Os dois setters chegam a AudioPolicyManager.setVolumeCurveIndex, que recusa um dispositivo sem saída. O Aether devolve EX_ILLEGAL_ARGUMENT e o JNI original registra BAD_VALUE. Fontes AudioService.java e AudioSystem.java obtidas em 122914.sAwkfuS1.

A [fixture](../../tests/fixtures/system-server/AudioPolicyProbe.java) executou as duas APIs na referência API 35 de 16 KiB, com o dispositivo zero, pelos 12 streams públicos e pelos atributos dos 15 grupos reais. Primeira execução 123225.Zkl0pPC5. A tentativa de colher o log após a saída do emulador ficou sem dispositivo e foi encerrada em 123241.9zbl2VKH. Repetição 123333.JSiAzIh5 com coleta filtrada pelo PID da própria fixture, sem mudar a política da referência. [Saída original do AVD](evidencias/130-audio-reference.log). Todas as 27 entradas distintas retornaram erro Java 1 e -22 no JNI. O AVD exercitou as entradas, sem reproduzir a topologia do Mac nem a frequência de chamadas do framework hospedado.

Em 8bee8c63 foram 32 pedidos por stream e 15 por atributos. A multiplicidade é uma regressão congelada do perfil hospedado. O [verificador](../../tests/differential/binder-domain.py) exige cada entrada da referência com a multiplicidade local, erro -3 adjacente no mesmo código e nó e 32 + 15 erros -22 no cliente. Qualquer recusa extra, alteração de parâmetro, sucesso ou ausência reprova. Fora do lançamento com parâmetros de áudio a validação antiga continua ativa. [Nove mutações](../../tests/differential/audio-none-test.py) reprovadas em 123441.oZ4L0MWq. O retorno zero de uma sessão comprova o contrato testado. O total de negativas permanece no TSV, inclusive nos ensaios com retorno zero. Não há suporte declarado a reprodução, mixagem, captura ou hardware de áudio.

[Ensaios no Mac](evidencias/130-audio.tsv) com o mesmo volume e APK. Aether Home window d19fcd5d e HOME original 82b86c3a saíram com zero. Mesmo oráculo para ambas, sete eventos idênticos, cinco negativas de autorização, seis verificações de revogação e 45 ou 44 filhos recolhidos respectivamente sem SIGKILL. Preparação da sessão até application em 53.629,08 e 61.106,03 ms. Esses valores não incluem preparação do comando e não são medianas. O timeout de boot do WMS, avisos de Keystore e dez rejeições de transação gráfica persistem. Os ensaios da campanha anterior mantêm o veredito histórico.

### Controles após o diferencial de áudio

[Sete tentativas no Mac](evidencias/130-controls.tsv), verificadas em 124900.Q5XrwwKD com activity-shutdown.py e as duas verificações de áudio de binder-domain.py. Em locked, original designa o perfil de artefatos com HOME desativada. Sem HOME e com a transitória, 45 s sem desbloqueio, fase 1000, alocador ou autorização do APK. Nos dois lançamentos normais houve sete eventos. A interrupção parcial e o prazo exercitaram retirada da prontidão e coleta sem exigir que o APK terminasse normalmente. O hash de settings_secure.xml permaneceu igual em todas as tentativas.

A primeira tentativa de prazo a79c19f5 falhou antes de control.timeout.started. O cliente reportou 157.233,83 ms de espera dentro de um intervalo monotônico de 49.948,35 ms entre shell.spawn e shell.wait.end. A fase 1000 foi observada sem desbloqueio. A divergência de relógios não comprova a causa. A repetição 858a4bcf passou sem mudar o prazo. Preservar ambos os resultados e investigar suspensão do host antes de inferir latência. Em 130-window, managed.stderr contém somente as linhas de áudio usadas pelo oráculo.

A repetição no AVD com comparação exata das 27 entradas passou em 124938.rkkdQo5L. A baseline tests/verify.sh passou em 125005.cwfn5xgG.

## Core · aquisição agrupada do filho e dos dois leitores

Depois de d488c75, o kqueue da chamada observa também stdout e stderr, sem criar duas threads por filho. O Core possui Child e leitores, Darwin toma descritores emprestados e registra o grupo. Uma falha ao armar a fila fecha os registros por RAII e passa ao caminho de encerramento e coleta. Cada leitor sai ao receber EOF. O fim de um fluxo não encerra o processo. Uma leitura de até 16 KiB por evento permite voltar ao prazo e ao outro fluxo, inclusive ao descartar excesso sobre 1 MiB por saída. Após recolher o filho, aproveitar os bytes disponíveis até o limite, sem esperar escritores herdados. Essa escolha restringe a captura ao filho supervisionado. A política anterior podia esperar descendentes indefinidamente.

[Dez pares AB/BA](evidencias/130-pipes.tsv), mesmo driver e unidades do checkpoint 1, macOS arm64, builds 124926.QZBMMOM3 e 125115.TpiAXmAE, coleta 125120.NJYkqXhy. Mediana em µs e desvio absoluto mediano entre parênteses. As duas categorias de wakeups tiveram mediana zero nas quatro séries.

| Lote | CPU pai com threads | CPU pai com fila | Parede com threads | Parede com fila |
|---|---:|---:|---:|---:|
| 20 true | 6139,5 (130,5) | 4466 (328) | 29944,5 (544,5) | 29677,5 (1542) |
| sleep 400 ms | 703,5 (49) | 348,5 (26,5) | 407442 (135) | 407288 (59,5) |

Manter pela economia de CPU e threads. Sem ganho demonstrado na latência do APK. O driver não mede vazão sob carga de saída. Os quatro testes em 125106.PkH8ca9C cobrem filho curto, duas saídas simultâneas de 2 MiB, EOF antecipado e timeout com coleta. Passaram 300 testes com keystore em 125136.ph0Og4ii, Clippy em 125137.fg4YQy1L e M00 em 125143.tcTSC1Uh.

## Binder · substituição do contexto e cancelamento

Em domain.rs, duas tentativas de posse do contexto disputam a mesma trava com a revogação. O teste admite Busy seguido de aquisição ou aquisição direta se a retirada já terminou. A nova posse exclui o endpoint anterior. A terceira consulta de política nega a restituição. Contagem exigida de três consultas no canal de teste, nenhuma nas tentativas Busy. O avaliador de teste verifica o enquadramento e a ordem. A política real continua exigida na sessão.

Em parcel.rs, 1.024 cancelamentos consecutivos deixam um par de descritores no inbox vivo, com uma referência local ao leitor. O mesmo par atende à próxima espera. Acordar leitores ou fechar a fila retira o par. A contagem é estrutural e não inclui duplicatas enviadas a outros processos. O broker não pode inferir o último leitor remoto pela contagem local de Arc. Exigir uma RPC por desistência para liberar esse par mudaria o protocolo. Manter o limite por fila e medir o total em sessões grandes antes de introduzir esse custo.

302 testes com keystore em 125330.yaU5bmqK, Clippy em 125342.JVtsY7lM e M00 em 125347.sEoRLpbN passaram.

## Compositor · espera por revogação

SurfaceFlinger era o serviço nativo que ainda exigia receber a cada 5 ms para observar a vida do display. A configuração é imutável sob a concessão. O dono já fecha o único escritor ao retirar o display. Reutilizar o leitor na espera por Binder com poll de Darwin. A entrega de Binder continua na fila se a retirada ocorrer simultaneamente. Observar HUP só como evento do display. Em Health o mesmo sinal continua sendo erro. Preservar a espera limitada em falha de atualização e no intervalo entre revogação e morte do dono. A espera de 10 ms pela escuta inicial do Service Manager em context_transport.rs é outra dependência e continua aberta.

[Quatro sessões](evidencias/130-compositor.tsv) e [processos observados](evidencias/130-compositor-workers.tsv) com o volume de reabertura da campanha, traço e mesmo APK. Extração em 125857.B9nanCNT com home_results.py e environment_identity.py. Cada linha contém um único par histórico e novo. CPU e wakeups de interrupção abrangem todo o processo authority entre início e before_stop. Não isolar o ganho como tempo exclusivo da thread do compositor. O supervisor da CLI foi alterado entre revisões e a composição hospedada usa o harness.

| HOME | CPU de authority em ms | Wakeups de interrupção | Chamadas Unix | session.prepare até application em ms |
|---|---:|---:|---:|---:|
| Aether com janela | 1487,62 → 918,65 | 19534 → 13171 | 287113 → 242049 | 53629,08 → 51128,92 |
| Original | 1762,54 → 1216,24 | 22718 → 16728 | 310887 → 265341 | 61106,03 → 61413,37 |

Em 313b1d9c e 1138273b passaram o ciclo de sete eventos, retirada do serviço, controles de identidade da sessão e oráculo de áudio. O processo do SystemServer terminou por SIGTERM supervisionado. Permanecem dez transações gráficas recusadas por sessão, alocador, timeout de 30 s e mais 9,63 s na original. A janela mínima ainda usa processo próprio. Sem conclusão estatística sobre latência ou substituição do WMS.

A primeira compilação 125547.cMsSpFA6 reprovou o empréstimo mutável no teste de Health. Corrigida a duração do empréstimo no teste. Passaram 302 testes com keystore em 125604.kKqgpx5U e Clippy em 125617.5KvcB4Qh.

Em 125919.M03aM3QK a fixture surface-layers.py confirmou, com o AVD API 35 e o Aether, criação, geometria e liberação de pai e filho. Em paralelo, outra sessão hospedada retirou as duas camadas por revogação do display. A shell não obteve conexão. A prova não inclui apresentação de pixels.

A baseline M00 passou em 130030.Sgh44htY.

### Separação das dez recusas de cena

[Registros filtrados por sessão](evidencias/130-scene-denials.log) extraídos de authority.stderr e dos PIDs em activation.jsonl. [Sessões](evidencias/130-scene.tsv) e [processos](evidencias/130-scene-workers.tsv) em 130357.SZavzXIW e 130358.xct0yjJL. O diagnóstico registra a verificação que falhou antes de devolver o mesmo status, sem copiar o conteúdo do Parcel. As linhas preexistentes denied app transaction da original descrevem as mesmas quatro negativas de caller.

| Motivo | Aether Home 5693194e | Original ff9c895a |
|---|---|---|
| Chamador HOME sem identidade de SystemServer | 4 com UID 10010 | 4 com UID 1000 e contexto system_app |
| Chamador Activity Probe | 4 com UID 10009 | 4 com UID 10009 |
| Posse em Scene.apply | 1 | 1 |
| InputSink sem canal, tipo 2, config 157, occlusion 1 | 1, UID 10010 | 1, UID 1000 |

PID zero no transporte assíncrono não indica o dono. A mesma UID do SystemServer não satisfaz o controle de identidade. As oito negativas ocorrem antes da decodificação. Portanto os tamanhos de Parcel não provam quais operações seriam autorizáveis. O erro Owner ainda agrupa camada, produtor, recorte e ancestralidade. Não converter nenhum desses retornos em sucesso. Antes de ampliar o contrato, separar os casos de Owner e comparar com o controle upstream a concessão por produtor e por referência, o escopo da janela sem canal e a retirada durante uso. Preservar a transação integral em falha.

Abertura desde session.prepare em 51.163,31 ms e 60.881,29 ms, sete eventos em cada uma, cinco negativas, seis verificações de revogação, 45 e 44 processos recolhidos sem SIGKILL. Em authority a CPU foi 997,60 e 1218,87 ms com 13307 e 16599 wakeups de interrupção. Essas repetições têm diagnóstico adicional. Não misturá-las com o controle anterior para afirmar significância.

Passaram os 302 testes com keystore em 130348.dAN7Gl1W, Clippy em 130355.tEpz9M18 e M00 em 130400.qJFppskS. Em 130431.0CCti7GZ passaram 20 testes de análise, identidade, eventos, encerramento e campanha. A invocação adicional de audio-none-test.py falhou por omissão do diretório. Repetida sobre tasks/evidencias/130-window em 130439.mxCYXej4 com sucesso.

## Áudio · por que 34 virou 47 e 21 virou 56

[Contagem por operação e status](evidencias/130-audio-delta.tsv) a partir dos logs completos, inclusive ensaios que reprovaram. [Extrator](../tests/differential/audio_accounting.py) em 132834.qO7Wn9P6. Um traço filtrado de managed.stderr não é entrada adequada para essa soma.

| Fronteira | 7b4ab2c2 | d19fcd5d e 5b5e6f5f |
|---|---:|---:|
| Recusas de política fora de DEVICE_NONE e notificação do AudioFlinger | 22 | 0 |
| DEVICE_NONE por fluxo | 12 | 32 |
| DEVICE_NONE por atributos | 0 | 15 |
| Total no serviço | 34 | 47 |
| JNI BAD_VALUE para os mesmos pedidos de volume | 12 | 47 |
| JNI NO_INIT por muteMicrophone, balanço e parâmetros globais | 2 + 2 + 3 | 2 + 2 + 3 |
| JNI INVALID_OPERATION em setParameters | 2 | 2 |
| Total no JNI | 21 | 56 |

As 22 negativas antigas pertenciam aos códigos 17, 40, 44, 68, 75 e 82 do nó 1 e 54 do nó 2. Os ensaios intermediários separam a ampliação da política, a inspeção da topologia vazia e as curvas. Com os 15 grupos e a aplicação de índices, surgiram 15 operações por atributos e mais 20 operações por stream. O acréscimo bruto de 35 menos as 22 recusas eliminadas explica as 13 adicionais no serviço. O JNI também registra essas 35. Somar ambos os contadores duplicaria a mesma operação. As repetições custam IPC e ainda exigem investigação antes de qualquer deduplicação. A prova no AVD verifica os 27 valores distintos, sem provar a multiplicidade no perfil sem HAL.

O estado lógico, grupos e curvas não exigem abrir hardware. Neste produto não há porta física, thread de reprodução, fluxo real de gravação ou concessão ao Core Audio. Consultar a política não ativa o microfone. Tratar o backend do host como dependência de uso autorizado de entrada ou saída. As duas negativas de parâmetros ainda precisam ser atribuídas a chaves concretas.

[Diagnóstico de decoração e campanha intercalada](evidencias/130-wallpaper.md). O produto headless retirou a espera de 30 s do WMS. No controle sem HOME continuou faltando a transição do usuário. AET-030 e 031 seguem abertas.

## Preparação concorrente do controle de propriedades

A sessão agora inicia a conexão de prova incompleta após a inicialização das áreas pelo broker. Os clientes autorizados, o manager e os serviços independentes podem avançar enquanto o próprio serviço aplica o prazo original de 2 s. O teste consome o erro 0x0008 e EOF antes de seguir com a prova do servidor, com um orçamento conjunto de 3 s contado a partir do fim dos demais controles de propriedades. O descritor continua no ExitStack para falhas. Nenhum worker adicional. A operação não é um requisito do aplicativo e permanece no harness.

[Intervalos](evidencias/130-properties.tsv) em 134227.94A77ZYA e [controles funcionais](evidencias/130-lookup.tsv) em 134228.13W36UQn. Da preparação até managed.spawn, 4004–4071 ms antes e 2758–2804 ms depois. A resposta foi conferida até 0,35 ms após a criação do servidor. A diferença local de cerca de 1,25 s não é uma promessa de redução equivalente na abertura. A área de status também mudou entre as duas séries.

Em 132620.6bsHcstr a política real permitiu leitura, abertura, atributos e mapeamento e negou escrita em init_service_status_private_prop. O SystemServer recebeu um trie Bionic vazio e imutável para o produto sem processo bootanimation. Não criar init.svc.bootanim nem informar estado stopped. Em 9bdf4ca9, ae51d86f e edf9fcd3 não houve negativa de leitura nem timeout. Em 9e6e2e91 restaurar o serviço de papel de parede trouxe o timeout de volta. Quando o WMS força a tela, pode nem consultar a propriedade, logo a ausência de mensagem de negativa não prova uma leitura. Os quatro ciclos preservaram as verificações funcionais.

## Tela e política de áudio sem HAL

[Contabilidade](evidencias/130-audio-screen.tsv) · [Sessões](evidencias/130-headless.tsv) · [Estatísticas](evidencias/130-headless-stats.tsv) · [Processos](evidencias/130-headless-workers.tsv) · [Timeline e seis flamegraphs](evidencias/130-headless.html).

A hipótese de rotação/dobra falhou em 4025fdd0. A captura e72759fc também reprovou e identificou duas chamadas globais screen_state=on. Em [AudioFlinger::setParameters](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/services/audioflinger/AudioFlinger.cpp#1802) o estado da tela muda localmente mesmo quando nenhum dispositivo recebe o parâmetro. O serviço serializado possui um u32 por sessão, inicialmente zero. Apenas uma transição altera o contador. Sem dispositivo o status continua NO_INIT. Entrada estranha, identificador de saída específico e chamador sem direito não alteram o estado. Testes locais incluem repetição e isolamento. Sem processo, thread ou abertura de hardware adicionais.

Em 014cce93 e nas quatro reaberturas seguintes, as duas respostas -38 passaram a -19. Permaneceram as 47 recusas de volume e 56 falhas JNI. O verificador exige os dois parâmetros de tela, os três de Bluetooth e os cinco status no percurso do APK. Referência de fonte e prova hospedada, sem diferencial com dispositivo sem HAL. Controles de mutação do volume em 140444.8Fa5qYDA.

Mesmo Mac e volume da série headless, em ordem janela simples, janela instrumentada, original instrumentada e original simples. Quatro ciclos completos, sete eventos cada, sem timeout de 30 s ou mudança do hash de configurações. SystemServer consumiu 10,96 de 16,15 s de CPU observada com janela e 11,43 de 17,41 s com a original. O intervalo de áudio foi de 1094 a 1122 ms. Uma observação por célula não estima overhead. Amostras de pilha podem incluir espera. Não somar processos ou intervalos aninhados como latência exclusiva.

## Política de áudio e reposição de armazenamento

[A/B inicial](evidencias/130-policy-before.tsv) · [Segunda série](evidencias/130-policy-next.tsv) · [Repetição](evidencias/130-policy-repeat.tsv) · [Ordem na thread de armazenamento](evidencias/130-storage.tsv) · [Reprodução](../tests/differential/README.md#registro-da-política-lógica-em-paralelo-ao-display).

O supervisor aguardava explicitamente a falta de media.audio_policy. Na thread principal do SystemServer, [AudioSystem::getService](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/media/libaudioclient/AudioSystem.cpp#114) faz checkService e, sem referência, aguarda até um segundo em variável de condição. O registro remoto não chama setLocalService nem setBinder. Não contar esse intervalo como CPU. Iniciar a preparação ao observar StartAudioService falhou em ffb6e7b4. A consulta ocorreu em 34 ms e o supervisor observou o registro 76,64 ms após iniciar os controles. A espera reapareceu e a prova reprovou em 140539.GFCKczsW.

No perfil de Activity que demanda as duas interfaces, iniciar após a conclusão real de StartWindowManagerService ao entrar em SetWindowManagerService. Sobrepor o registro da política e os controles ao trabalho do servidor. O ensaio a55decc7 passou com 98 ms. Nenhuma mudança do timeout, AudioSystem, APK, verificação de registro por terceiro, visibilidade, ordem de liberação dos clientes ou negativa após morte. A janela de posse pode começar mais cedo. registration_ms inclui o controle negativo e a observação pelo supervisor. Sem custo isolado do audioserver. O opt-in continua no harness e a falta inicial continua testável.

Três séries ABBA no mesmo volume da campanha headless, com janela mínima, contadores, media.metrics desligado e sem amostragem de pilha. Cada tabela tem arquivos irmãos -stats, -workers e -spans. first_ms começa no comando. O relatório de cada série mantém as falhas, separa recompilação e verifica os eventos antes de comparar. A série inicial reprovou em 141100.kaMneRer. Em 5bf03ef3 a compilação levou 20,37 s e a linha permanece fora da estatística temporal. A segunda série passou em 141153.mfwECXc4. O replay da campanha wallpaper em 141101.BaQkNJfb preservou os quatro TSV byte a byte, inclusive a reprovação de relógio.

### Corrida com a descoberta de codecs

Na thread de armazenamento, [configureTranscoding](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/StorageManagerService.java#1000) consulta HEVC antes de ler a opção de transcodificação. O JNI chama [MediaCodecList::getInstance](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/media/libstagefright/MediaCodecList.cpp#183). Sem media.player, [ServiceManagerShim::getService](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/binder/IServiceManager.cpp#301) repete checkService por cerca de 5 s antes da descoberta local OMX e Codec2. Esse tempo se sobrepõe à inicialização de outros serviços. O registro identifica a espera no mesmo PID e TID do reset, sem atribuir toda a espera ao caminho crítico.

Em d4aa94b5 e 36a851fe o reset ocorreu 149 e 470 ms após RUNNING_UNLOCKING. O framework registrou UNLOCK_USER lost from vold reset, enviou IVold.onUserStarted e recebeu -2. Ambas as sessões reprovaram apesar dos sete eventos. A [classificação da recusa](126-vold-rust.md#reposição-após-reset-durante-desbloqueio) mudou depois da primeira série. A lacuna de volume emulado e de storaged permanece. O aviso de KeyStoreAuthorization nas tabelas limita a prova de identidade. Nem autorização completa de chaves nem Direct Boot geral estão demonstrados.

Avaliar descoberta local upstream para produto sem serviço remoto, com inventário e invalidação diferenciais antes de trocar a consulta. Um parâmetro de transcodificação não evita a chamada prévia. Descartados lista fixa de codecs, publicação fictícia de media.player, atraso forçado do desbloqueio e resposta vazia de sucesso ao IVold. Medir o custo da nova rota separadamente e exercitar as duas ordens mesmo se a corrida deixar de ocorrer espontaneamente.

### Impacto observado e limites

Na repetição 141325.2cICnvRX as quatro sessões passaram. No total, dez de doze passaram, cinco em cada variante. As doze entregaram sete eventos, 47 negativas de volume e 56 erros JNI. A primeira consulta aguardou a política em 6/6 controles e 0/6 registros concorrentes. A falha de armazenamento ocorreu uma vez de cada lado. A segunda série e a repetição nunca solicitaram a transação 8, portanto não validam a reposição. O [extrator](../tests/differential/storage_overlap.py) verificou 16 sessões em 141326.MJT2xEAx, incluindo as quatro do perfil com as duas HOMEs.

Mediana e desvio absoluto mediano entre sessões com exit 0, gate normal e sem recompilação ou lacuna de relógio. Mesma ordem de execução e contadores nas três séries. A única mudança de IVold entre as séries afeta uma chamada ausente nas linhas aceitas.

| Medida | Controle n=4 | Concorrente n=5 |
|---|---:|---:|
| StartAudioService, ms | 1097 ± 0 | 79 ± 1 |
| Preparação até registro observado, ms | 42,36 ± 0,32 | 44,89 ± 2,57 |
| Criação de SystemServer até preparar o cliente, ms | 9358 ± 25 | 8071 ± 42 |
| Comando até Application, ms | 21224 ± 457 | 19573 ± 381 |
| Processo do APK até Application, ms | 1891 ± 29 | 1887 ± 20 |
| CPU observada, ms | 16375 ± 125 | 16438 ± 95 |
| Wakeups ociosos | 134 ± 8,5 | 131 ± 17 |
| Wakeups de interrupção | 9374,5 ± 174 | 8956 ± 145 |
| Soma de footprints, MB decimais | 438 ± 20 | 458 ± 4 |
| Soma de threads | 198 ± 0 | 198 ± 0 |

A intervenção retirou o ciclo de consulta de aproximadamente um segundo. A diferença de 1,65 s até Application inclui outros custos variáveis. Os contadores dos nove processos observados foram lidos em fronteiras distintas. As somas não representam pico simultâneo, memória física exclusiva, toda a árvore de processos ou repouso. Sem evidência de economia de CPU ou memória. Os cerca de 1,89 s entre criar o processo do APK e observar Application já excedem sozinhos a meta fria. Investigar ART, page-ins e custo de vinculação antes de escolher retenção. O ambiente ainda não foi medido quente com dois consumidores.

Regressão após os dois recortes em 15 dez. 2026. cargo test --locked --features keystore --lib passou 303 testes em 141330.idOUzMSX. Clippy com todos os alvos e avisos como erro em 141332.nBbRUUGP e baseline M00 tests/verify.sh em 141338.Oih435E8 passaram. Dois controles offline de ordem em 141148.nlQelMEQ e sete verificadores de sessão, identidade, contabilidade e ciclo em 141400–141401 passaram. A referência de sete eventos veio dos artefatos Android fixados. Nenhum novo ensaio em AVD foi contado.

## Verificação do classpath no worker

Em [m03.rs](../tests/differential/m03.rs) o worker lia cada arquivo inteiro para SHA-256, descartava o buffer e reabria o caminho para publicação. Framework, DEX de prova, Conscrypt, Mainline, services, service-art e configuração agora passam um File verificado e reposicionado ao consumidor. A abertura continua por processo e os hashes fixados não mudaram. O arquivo é descartado por RAII no erro. A troca de nome depois da verificação não troca o objeto publicado. A imutabilidade do conteúdo durante a sessão continua sob responsabilidade do dono do staging. Isso não protege contra escrita concorrente no mesmo inode.

[Dez pares intercalados](evidencias/130-classpath.tsv) em 142145.MuzWnHWE. rustc -O, sha2 0.11, framework.jar fixado de 43.302.820 bytes em assets-clock, cache local aquecido com um par fora da amostra. Reproduzir no mesmo processo com Instant, alternando 1→0 nos pares ímpares e 0→1 nos pares pares. Medir de antes de abrir até receber o File. Controle 0 usa sha256 sobre fs::read, valida o digest e faz File::open. Variante 1 chama verified_classpath_file. Conferir o tamanho e largar o descritor fora do relógio. Mediana e MAD de 42,59 ± 0,93 para 36,58 ± 0,11 ms. O buffer de entrada passa de um arquivo completo para até 262.144 bytes. Não extrapolar para economia de RSS ou multiplicar pela quantidade de workers como ganho no caminho crítico.

A tentativa de compilação 142049.gvHV8iSq falhou por LowerHex ausente. Reaproveitada a conversão hexadecimal do comparador. 16 testes passaram em 142114.hUSUe5Zn, incluindo troca de nome, digest incorreto, último byte além de um bloco e leitura desde o início pelo mesmo descritor.

[Campanha ABBA após a mudança](evidencias/130-policy-classpath.tsv) · [Reset e controle manual](evidencias/130-classpath-storage.tsv). O primeiro teste hospedado c3756548 entregou os sete eventos e reprovou com -7. Na série seguinte passaram três de quatro, sete eventos nas quatro. b573a2f1 também reprovou com -7 e o relatório 142321.9diMHCMb retornou 1. Os dois resets falhos ocorreram 163 e 166 ms após RUNNING_UNLOCKING. A chamada bem formada agora foi exercitada no Mac, sem confundir recusa correta com atendimento do contrato. O ciclo mais curto de 18.837 ms está reprovado. Os oito resultados positivos das duas séries anteriores não eliminam essa falha. O agregado anterior de áudio permanece fechado naquelas três séries.

### Do processo a Application

[Contadores e intervalos](evidencias/130-application.tsv) · [Extrator](../tests/differential/application_profile.py) · [Controles](../tests/differential/application_profile_test.py). Nos 10 casos com exit 0 da primeira coleta de áudio e nos três seguintes aprovados, medir desde a criação observada do worker, sem incluir a build. Os limites do log usam somente PID e TID principais do aplicativo, na mesma data e ordem. O supervisor usa seu relógio monotônico e os contadores Mach do mesmo processo e geração. Não subtrair timestamps absolutos entre esses relógios.

| Medianas em ms, exceto contagens | Antes, n=10 | Depois, n=3 |
|---|---:|---:|
| Worker até Application observado | 1897 | 1953 |
| CPU do processo no intervalo | 1841 | 1830 |
| Entrada no heap até InitDefaultPublicLibraries | 212 | 215 |
| Dali até a mensagem de carga da ponte Binder | 307 | 311 |
| Dali até o primeiro transact Java registrado | 282 | 284 |
| Primeiro transact até Application no log | 592 | 644 |
| Maior intervalo entre registros transact, incluído na linha acima | 431 | 424 |
| Chamadas Java registradas antes de Application | 20 | 20 |
| Page-ins | 8 | 16 |
| Chamadas Mach | 204614 | 202280 |
| Chamadas Unix | 27002 | 26395 |

Os pontos de log delimitam trechos, sem identificar a duração exclusiva de uma função. O início do heap não inclui toda a preparação do processo. O contador de CPU soma threads, os page-ins não contam todas as faltas e os bytes de leitura não isolam os JARs. O ganho do microbenchmark não demonstrou redução de ponta a ponta. O processo do APK ainda consome mais de um segundo de CPU. Separar o vínculo de ActivityThread, callbacks, ART e execução entre as transações com spans de entrada e saída e amostras do scheduler antes de atribuir o maior intervalo ao Binder.

Validação local em 142322.H5tAveqs, 142324.D8UQ7oWi e 142326.GI7gYHq0. Passaram os 303 testes com keystore, Clippy com avisos como erros e tests/verify.sh. Extrator em 142340.MMxImBbY, controles em 142300.CrIwloHy e análise de armazenamento em 142342.4THOBZ2r.

## Espera concorrente pelo resultado de propriedades

[Controle com join tardio](evidencias/130-classpath-controls.tsv). A tentativa sem HOME 5adefb27 reprovou antes de chegar ao controle de usuário. Sob carga, a criação do SystemServer ocorreu 7,86 s depois do envio incompleto. O dono só tentou ler a resposta nesse momento e já havia esgotado o orçamento. Não há evidência de que a resposta do broker estivesse atrasada. O controle NoDisplay 3f1d751c permaneceu bloqueado e a HOME original 511690c6 entregou sete eventos. A série como um todo falhou em 142603.IFrhUx22.

No [supervisor](../tests/differential/binder-domain.py), a mesma thread que atenderá os pedidos de lançamento recebe primeiro a prova pendente. O controle usa um canal próprio. O prazo de 3 s continua contado a partir do fim dos controles de propriedades e o serviço continua com o timeout original de 2 s. Conferir 0x0008 e EOF antes do limite, inclusive após cada leitura. O resultado do Future é exigido pelo supervisor e o recebimento já pode ter terminado. Nenhuma thread adicional. Uma falha fecha os descritores e continua reprovando o ensaio.

[Quatro testes](../tests/differential/property_timeout_test.py) em 142627.OoIA4GLI exercem join tardio, ausência de EOF, erro divergente e bytes excedentes. A verificação pode anteceder managed.spawn, portanto a diferença entre esses marcadores é assinada. A leitura continua obrigatória antes de shell.spawn. Em a9176a64 a validação terminou em 2001,15 ms, antes de managed.spawn. O controle sem HOME observou 48 consultas durante 45 s, nenhum desbloqueio e nenhum evento. Esse polling pertence ao oráculo de indisponibilidade.

[Três controles posteriores](evidencias/130-reader-controls.tsv) · [Intervalos](evidencias/130-reader-overlap.tsv). O erro e EOF foram verificados entre 2001,096 e 2002,295 ms após o envio. Em 9b3c1363 a leitura acabou 2118,407 ms antes de managed.spawn. Os sete eventos ocorreram, mas o reset voltou a pedir a transação 8, recusada com -7. A HOME original f68626c0 passou com sete eventos, android:ui e alocador presentes. Assim, 142810.UJFXtirv reprova a série. Não agregar tempos entre produtos ou descontar os períodos de carga do Mac. A baseline M00 em 142812.4UznglXw, 303 testes em 142810.G70zOqG2 e Clippy em 142811.GPfsc8Js passaram.

## Topologia de processos após o M06

Avaliar um processo de aplicação por APK na abertura e na reabertura, com serviços isolados compartilhados sob demanda. Distinguir trabalhadores da aplicação, serviços do ambiente e controles do laboratório por PID e tempo de vida. Verificar a liberação após o último consumidor sem fundir domínios de autorização. A revisão permanece na segunda campanha.

## Pedido visual com autoridade do QuickCore

O processo Rust possui a reserva da instalação, fixa a imagem por descritor e associa o pedido ao canal privado da geração. O seletor anterior à inicialização não concede execução. A resposta final só ocorre após a comprovação do armazenamento pelo serviço, da identidade protegida, do alvo do Zygote, da sequência, do código instalado e dos diretórios CE e DE. Abertura por pacote e por arquivo usam a mesma admissão após provisionamento. O perfil de controle sem interface mantém seu protocolo original.

Matriz da frente antes de rodar o lote:

| Recorte | Controle e critério |
|---|---|
| Instalação | Código divergente, link, duplicidade ou origem trocada recusados antes do supervisor |
| Geração e pedido | Os quatro digests têm seletores distintos. Recusar geração, modo ou digest alheio e cancelamento |
| Liberação do worker | Recusar CE e DE trocados, sequência zero, código substituído e identidade divergente. A reserva e o canal são de uso único |
| Adaptador | Canal truncado, seletor inválido e desligamento não iniciam o APK |
| WMS | A ordem de criação e ligação do display, watchdog e fim dos serviços continua sob controle diferencial na CLI |
| Sessão real | Counter assinado. Planejamento anterior aos workers, autorização anterior ao processo, foco, apresentação e recolhimento sem força |
| Consolidação | M05 e M06, incluindo duas janelas, isolamento, revogação e reabertura, depois M00 |

[Counter 052897132e](evidencias/125/counter-052897132e.jsonl) passou com o observador Binder na abertura gráfica com log integral. A seleção do QuickCore precedeu o primeiro worker. Os oito testes Rust do recorte de Activity passaram, assim como os dois grupos locais 84805cfec2 e os dois casos CLI. A sessão obteve sete apresentações, um descarte e 17 processos recolhidos sem força. A primeira apresentação ocorreu em 25,12 s desde session.prepare com carga elevada. Não usar como amostra controlada. O perfil anterior à incorporação do observador tem custo de diagnóstico distinto. O conjunto completo continua pendente.

### Referências Binder por consumidor e validade da concessão

[Auditoria técnica e matriz](../docs/research/auditoria-servicos.md) · [Controle 08fe22a14a](evidencias/125/consumers-08fe22a14a.json). FirstUse.dispatched em binder/first_use.rs:22–60 registrou 113 primeiras chaves e quatro sondagens de metadados. O cliente visual já reutiliza package e activity. A coleta atual não informa frequência de lookup, fila ou contenção. AET-029 e AET-039 preservam IPC e autoridade. Compartilhar a fixture de AET-125 e coordenar AET-119 para canais de janela.

**Decisão experimental**. Comparar referência por consumidor com nova consulta explícita. Evitar cache global, novo dispatcher ou remoção de verificações de política. Uma referência obsoleta pode alcançar outro proprietário ou sobreviver à autorização. Usar a tabela de referências existente e invalidar por morte, republicação, sessão e mudança de política. Escopo limitado a proxies medidos. Nenhuma substituição do protocolo.

- [x] Reproduzir oferta → primeira chave operacional → evidência independente. Distinguir metadados de operações, erro de proveniência e ausência de evidência.
- [ ] Nos pontos linux/binder.rs:490, context_transport.rs:258 e domain.rs:804/1023, correlacionar por geração, TID e chamada pai as consultas, JNI, bytes, FDs, espera por lock, enqueue, retirada e reply. Medir oneway até entrega. Excluir payloads e descontar spans filhos por união no mesmo relógio.
- [ ] Microbenchmark síncrono, oneway, callback reentrante, FD e morte com e sem coleta, variando tamanho e concorrência. Só experimentar retenção se lookup repetido explicar custo mensurável. Validar Cancel antes de Couple, revogação em voo, morte e Free após o último consumidor em parcel.rs:513,599,783.
- [ ] Unitários de handle expirado, identidade trocada e descritor não autorizado. Integração com dois consumidores e um cancelado, sobrevivente e reabertura. Diferencial Binder Android 15, Activity Probe, Counter e Input. Comparar ordenação, erros, isolamento, número de chamadas, p50/p95, CPU e FDs finais.

Aceitar apenas se o consumidor autorizado observar o mesmo contrato e o custo líquido diminuir sem retenção residual. Reverter ao lookup normal em nova geração diante de divergência, sem repetir operação pendente. Medição de repetição e ganho ainda pendentes.

## Consolidação parcial em 16/12/2026

Counter instalado, Apple Silicon, perfil público com coleta. [Antes da validação APEX integrada](evidencias/125/counter-bd062a92ed.jsonl) e [depois](evidencias/125/counter-de553a3d8e.jsonl), 6589,867 e 6843,936 ms de preparo a spawn, 8436,248 e 8906,458 ms do comando até Metal. O segundo caso levou 845,618 ms até managed.spawn, 3183,044 ms adicionais até as ofertas, 1973,383 ms adicionais até o handler aceitar pedidos de armazenamento e 841,891 ms até o processo do app. O cliente já tinha ambos os proxies 1091,566 ms antes da disponibilidade do armazenamento. [Ofertas, fases e despachos](evidencias/125/inventory-de553a3d8e.jsonl). Dezesseis filhos recolhidos sem força, uma apresentação descartada e oito confirmadas. Duas observações, sem inferência de ganho global. A redução isolada de leitura da [AET-141](141-reuso.md) não demonstra melhora da abertura. SystemServer, PM, confirmação do usuário e ART auxiliar ainda participam.
