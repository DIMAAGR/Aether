# Counter instalado · consumidores, contratos e efeitos

Recorte das [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md), [AET-130](../../tasks/130-consolidacao-qgk.md) e [AET-056](../../tasks/056-audio-dispositivos.md). Esta leitura é offline. A mesma geração instrumentada fornece os resultados de referência, sem abrir a aplicação outra vez. Nenhuma classificação autoriza desativar um serviço.

## Matriz de validação preparada

| Caso | Insumo e dependências | Esperado | Reprovação |
|---|---|---|---|
| Proveniência | Teste unitário independente, sessão sintética com dois PIDs | Separar oferta, metadado e código operacional | Proprietário externo, papel trocado, atraso inválido, repetição ou consumidor divergente |
| Ciclo e relógio | Callback isolado, pontos do supervisor | Aceitar callback sem atribuir construção, medir desde session.prepare | Marco obrigatório ausente, invertido ou duplicado |
| Efeito | Amostras mínimas de stdout | Extrair linhas permitidas na ordem do mesmo arquivo | Componente, UID, destruição, repetição ou ordem divergente |
| Reprodução | Counter instalado, sessão 08fe22a14a, logs finais completos, um APK e término supervisionado | Extrair classes, ofertas, consumidores e fatos independentes de PM, CE, firewall, Activity e periféricos | Interromper relatório incompleto, manter o diagnóstico e os demais casos |
| Futuro candidato | Rodadas A/B pareadas, ART, OS, APK, assinatura e estado idênticos, controle upstream | Invariantes funcionais, controle sem coleta e métricas por operação | Reverter ao controle em nova sessão se mudar semântica, isolamento ou limpeza |

Executar `python3 tests/differential/service_consumers_test.py` e separadamente `python3 tests/differential/service_consumers.py "$session"`, onde `session` indica o diretório activity da execução v6-public. O segundo lê os logs originais com [service_inventory](../../tests/differential/service_inventory.py) e produz apenas dados estruturados e linhas permitidas. Dependências de integração e diferenciais das tarefas continuam abertas.

## Evidência e limites

[Consumidores, efeitos e tempos](../../tasks/evidencias/125/consumers-08fe22a14a.json) · [inventário por classe, thread e oferta](../../tasks/evidencias/125/inventory-08fe22a14a.jsonl) · [fecho estático](../../tasks/evidencias/125/closure.tsv) · [etapas da sessão](../../tasks/evidencias/125/counter-08fe22a14a.jsonl). O fecho é hipótese sobre dependências. A execução cobre uma configuração, um pacote instalado e uma abertura.

Reprodução em Python 3.11.6 com evidence-run em 16/12/2026. Primeiro lote eBYyUXNH encontrou KeyError no controle de papel sem worker, KGQifN25 leu a sessão. Após rejeitar explicitamente a origem sem worker, fnxjydoA passou os cinco testes e maQta6TE reproduziu a sessão, ambos com saída 0. O [analisador](../../tests/differential/service_consumers.py) não mede desempenho do runtime.

**SystemServer**. Há 133 nomes de classe. 126 têm registro Starting, sete aparecem somente por callbacks, inclusive PackageInstallerService$Lifecycle e OverlayManagerService. Foram observados 1.367 callbacks concluídos. Em services, first_line ordena a primeira evidência no managed.stderr, starts guarda linha e TID, callbacks agrupa por fase ou evento de usuário com linha, TID e ms. Nenhuma dessas contagens mede construtores. Durações de callbacks são inclusivas e arredondadas. DisplayManagerService acumula 63 ms e PowerManagerService 46 ms. Não somar com o pai, nem interpretar como economia possível. A inicialização local e os acessos via LocalServices podem ocorrer sem IPC.

**Binder**. Das 181 ofertas observadas, 167 partiram do PID de SystemServer. Há 23 ofertas com despacho e 158 sem despacho observado. As 113 chaves de primeira utilização incluem quatro sondagens de interface ou versão. Uma oferta é evidência de envio do registro. Não demonstra publicação concluída, prontidão ou autorização. A coluna de consumidor indica o processo de origem, que também executa código do framework.

| Origem | Chaves incluindo metadados | Destinos com código operacional |
|---|---:|---|
| Counter | 37, duas de metadados | SurfaceFlinger, SurfaceFlingerAIDL, activity, activity_task, package, window, display, allocator, input_method, accessibility, voiceinteraction, connectivity, network_management |
| system_server | 69 | SurfaceFlinger, SurfaceFlingerAIDL, apexservice, installd, vold, keystore2, netd, dnsresolver, health, media.audio_policy, media.audio_flinger |
| shell | 6, duas de metadados | activity, package |
| surfaceflinger | 1 | inputflinger |

A classificação é uma fila de revisão estática e observacional. Cada item mantém sua origem, alvo e classe de revisão. Não emparelhar classes e nomes Binder por igualdade textual. Priorizar segurança e pré-condições já conhecidas antes de hipóteses de host ou demanda. Uma operação observada pode coexistir com uma hipótese de migração.

| classification | Classes / ofertas | Como refutar |
|---|---:|---|
| pre-launch | 8 / 10 | Separar a condição obrigatória, como assinatura ou CE, da construção integral do serviço |
| operation | 4 / 13 | Identificar operação, resposta, callback e efeito por consumidor |
| framework-observed | 0 / 4 | Somente system_server chamou no recorte após as regras anteriores. Procurar consumidores indiretos |
| feature-specific | 14 / 16 | Exercitar fixture positiva da função e comparação sem demanda |
| lazy-candidate | 10 / 16 | Verificar efeitos de registro, observadores e primeiro uso concorrente |
| host-candidate | 10 / 16 | Comparar política Android, permissão do Mac, erro e retirada |
| removal-candidate | 7 / 6 | Desativar isoladamente apenas no candidato após cobrir dependências internas |
| unknown | 80 / 100 | Manter o controle e rastrear dependências antes de decidir |

## Binder por operação

1. Em [InstallActivityProbe.java:68–109](../../tests/fixtures/framework-probe/InstallActivityProbe.java), acquire obtém proxies package e activity. A rota visual os reutiliza nos testes de elegibilidade e no pedido. O proxy Java escreve argumentos no Parcel. BinderProxy e JNI chegam ao libbinder para atravessar processos. O atalho Java local pode evitar esse caminho.
2. [linux/binder.rs:361,490–599](../../src/subsystems/linux/binder.rs) recebe BC_TRANSACTION ou BC_REPLY e traduz memória e objetos convidados. Em [context_transport.rs:258–302,738–786,1400](../../src/subsystems/android/binder/context_transport.rs), submit_parcel compõe um Vec com cabeçalho e bytes serializados, exchange_with_file transporta por UnixStream e serve_endpoint atende o endpoint. CLEAR_BUF limpa o quadro sensível. FD e identidade exigem validação própria.
3. [domain.rs:804–1023](../../src/subsystems/android/binder/domain.rs) resolve referências no domínio, restringe principal, alvo, política, flags e transferência, conserva parentesco da chamada síncrona e posta na fila do receptor. [parcel.rs:296,513,599,783,858,916,1050](../../src/subsystems/android/binder/parcel.rs) trata transferência, importação de referências, morte, recepção, flags e cópias do protocolo. O consumidor desserializa no worker nativo ou no stub via Binder/JNI. A resposta síncrona volta ao chamador associado. Oneway dispensa resposta síncrona, preservando ordenação, callbacks e limpeza após morte.
4. [first_use.rs:22–60](../../src/subsystems/android/binder/first_use.rs) observa após enfileirar, sob Mutex opcional da fixture, com limites de 1.024 ofertas e 8.192 chaves. Uma chave usa PID de origem, PID de destino, nó e código. Republicação reinicia a observação daquele nó. Aliases, objetos derivados, lookups, mensagens repetidas, tempo de fila, contenção, resultado, bytes e callbacks locais não são recuperáveis desse registro. delay_us usa exclusivamente o Instant da autoridade. Nunca subtrair de host_ms.

Exemplo de repetição real no código. hasSigningCertificate e getActivityInfo são reavaliados após desbloqueio com os proxies já adquiridos. A segunda decisão cobre mudança de identidade ou elegibilidade. Removê-la por parecer duplicada abre uma janela de troca. Em AET-130, medir lookup separado do custo do contrato antes de reter proxies. Descartar ao mudar geração de sessão, política, principal, publicação ou morte do nó.

## Acoplamento entre display, identidade e lançamento

Na execução 08fe22a14a, managed.stderr:11493–11505, TID 14, mostra a pilha real. WMS.performEnableScreen:3961 → AMS.bootAnimationComplete:5409 → finishBooting:5307 → UserController.onBootComplete:2922 → finishUserBoot:683 → maybeUnlockUser:2105 → LockPatternUtils.unlockUserKeyIfUnsecured:1987 → LockSettingsService.unlockUserKeyIfUnsecured:2241 → unlockKeystore:1518. A remoção da HOME ainda deixa essa dependência da conclusão de boot. O broadcast USER_UNLOCKED aparece nas linhas 12169–12171, TID 21. [HeadlessServer.java:22,91,128,253](../../tests/fixtures/framework-probe/HeadlessServer.java) distingue observação de usuário, idle, storage e drenagem.

Dois limites desta prova merecem reprodução. Em managed.stderr:5822–5824, SQLiteLog 5386 registrou mmap de recoverablekeystore.db-shm com errno 9 e erro de I/O em PRAGMA journal_mode, já observado na [AET-030](../../tasks/030-inicializacao-sessao.md#L790). Em 11493–11495, KeyStoreAuthorization.onDeviceUnlocked encontrou IKeystoreAuthorization nulo. O despacho a IKeystoreService código 2 não cobre a interface de autorização. Não há primeira chamada registrada ao Gatekeeper. Não inferir recuperação de chaves, suporte a credenciais ou concessão de CE a outros usuários.

| Escopo | Evidência atual e condição exigida |
|---|---|
| Instalação | [catalog.rs:18–104](../../src/core/app/activity/catalog.rs) fixa SHA, certificado e componente pelo perfil, inspeciona manifesto, versão e alias na criação ou migração e publica launcher-v1 vinculado a proprietário, dispositivo e inode. Reabrir exige identidade do volume, bytes e registro coerentes. Atualização e remoção precisam invalidar a geração anterior. |
| Sessão | UserManager mantém a identidade Android do ambiente. Vold confirma layout CE interno do usuário 0. StorageManager depende do handler ligado ao Vold. [visual_request.rs:16–79,96–155,192](../../src/core/app/activity/visual_request.rs) valida código, recibo de dispatch e prova de armazenamento CE/DE. Preservar serial, escopo por UID, Direct Boot restrito a DE e revogação. Uma sessão macOS ativa por si só não prova acesso às chaves Android. |
| Pré-voo | [visual.rs:70–169](../../src/core/app/activity/visual.rs) resolve o alvo e separa instalação, abertura e caminho temporário. O shell ART, UID 2000, exige certificado instalado e preflight bloqueado. Os flags Direct Boot de diagnóstico não permitem lançamento. |
| Despacho | [InstallActivityProbe.java:118–212,259–268](../../tests/fixtures/framework-probe/InstallActivityProbe.java) consulta isUserRunning antes da espera e uma vez após o sinal visual, sem polling nessa variante. Confere componente, pacote, UID 10009, assinatura, exportação, habilitação e recibo privado do Core. Solicita startActivityAsUserWithFeature a AMS. A delegação ATMS, seleção da tarefa e preparação de processo continuam upstream. |
| Execução e retirada | O Core autoriza processo, observa attach e vincula finish à geração. ActivityThread, bindApplication e transações de criação e retomada permanecem responsabilidade do framework. O replay comprova entrada, observação, pausa, parada e destruição final pelo stdout, sem spans próprios para cada chamada interna. Após drenagem, login persistido e encerramento supervisionado, retirar storage e prontidão. |

Desde session.prepare, shell.spawn em 5.383,349 ms, proxies adquiridos em 6.280,917 ms, direct.request em 7.377,612 ms, USER_UNLOCKED observado em 8.065,779 ms, dispatch em 8.311,631 ms, autorização em 8.384,511 ms, spawn em 8.420,995 ms e attach do Core em 8.443,992 ms. A espera relatada pelo cliente inclui sinal e reconsulta, 1.807,383 ms. Esses intervalos se sobrepõem. Retirar o ART auxiliar não elimina a espera pelo usuário.

## Subgates e periféricos

| Contrato e proprietário | Evidência e avaliação | Aquisição mínima e retirada proposta |
|---|---|---|
| AudioService e política Rust | Worker preparado em 5.383,511 ms e registrado em 5.394,827 ms. system_server enviou 22 códigos de política e oito de flinger, primeiros usos após 1.189.732 e 1.192.455 µs das ofertas. Dois clientes UID 1000, topologia vazia 44 e 49 e retirada até zero. Nenhum despacho direto do Counter a esses nós. | Manter respostas lógicas, erros e intervalos. Separar consulta, foco, ganho, observação de dispositivos, saída e captura. [Origem e APIs no host](../../tasks/056-audio-dispositivos.md). Nenhum sinal PCM ou sessão física demonstrada. |
| Rede | system_server chama netd e dnsresolver, Counter chama network_management e connectivity. Denylist sem grants IP, último listener retirado. | Política antes de qualquer socket. Descoberta, monitoramento e resolução somente por contrato, revogar listeners e descritores. |
| Saúde e sensores | Health recebeu códigos 1 e 3, callback registrado e retirado. SensorService, privacidade e localização podem ter consumidores internos. | Preservar informação legítima de energia. Comparar fonte nativa somente se houver semântica equivalente. Instalar observador autorizado durante assinatura, interromper imediatamente na revogação. |
| Memória e outros | Worker LMKD anterior ao managed, fora da contagem Binder. Nenhuma inferência sobre ausência de pressão ou serviços locais a partir da tabela de ofertas. | Comparar prioridade de processos e notificações de pressão do host contra a política AMS. Manter isolamento até validar cancelamento e descarte sem vítima errada. |

Gate IN resolve a operação e a identidade e testa autorização antes de preparar dependências compartilháveis. Await acompanha a condição específica. Cancel remove só a espera daquele cliente. Couple revalida a geração e entrega referência de escopo limitado. Execute usa chamada direta. OUT retira o consumidor. Revoke impede novas entregas, cancela callbacks e permite drenar operações em voo. Free libera no último usuário por ownership e RAII. Reusar o domínio, os proprietários e as filas existentes. A tabela de classificação não participa da execução.
