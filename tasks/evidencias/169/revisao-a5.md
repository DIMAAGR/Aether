# AET-169 A5 — Revisão dirigida das áreas sensíveis

19/12/2026. Fontes:

- leitura do r1 (árvores da A4);
- logs da baseline `suites/aet-169/20261219-084249-baseline-b55`, sessão `launch-00`, nos arquivos `managed.stderr` e `authority.stderr`;
- volume do Counter instalado.

As contagens são de uma abertura pública do Counter. Os padrões se repetem nas outras cinco.

Nesta revisão, "contrato de recusa limpa" quer dizer: a ausência é comunicada pelo erro que o Android trata como "não suportado", sem laço de nova tentativa e sem pilha de exceção no log. Hoje, várias ausências legítimas aparecem como erro ou como laço, e isso tem custo (AET-168) e mascara falhas reais (ADR 084).

## 1. Permissões

- **Donos r1:**
  - `PermissionManagerService`, no grupo do PMS;
  - `AccessCheckingService` (Kotlin, novo subsistema de acesso);
  - `PermissionPolicyService`;
  - `RoleService` (Mainline);
  - AppOps, no grupo do AMS.
- **Estado persistido:** `misc_de/0/apexdata/com.android.permission/{runtime-permissions.xml,roles.xml,access.abx}` e `appops_accesses.xml`.
- **O que a baseline mostra:**
  - o AMS tenta iniciar o PermissionController (UID 10006) seis vezes, e o zygote do Aether recusa (`zygote: refused … --setuid=10006`);
  - a concessão de permissões em tempo de execução, que no Android passa pela UI e pela lógica de papéis do PermissionController, não tem caminho na sessão;
  - `runtime-permissions` e `roles` falham ao ativar fs-verity (ver integridade).
- **O que o Aether já tem:** política Binder por domínio e autorização do Core por app admitido.
- **Risco:** é a área com mais dependentes (10 das 20 classes do domínio são chamadas no boot, A4). Um dono duplo aqui quebra o isolamento.
- **Proposta para a B:**
  - o estado de permissões dos apps admitidos fica no QuickCore e é derivado do catálogo assinado: concessões de instalação e permissões declaradas aceitas na admissão;
  - um pedido de permissão em tempo de execução vira uma decisão do QuickCore: política do catálogo, ou consentimento do hospedeiro quando houver equivalente TCC;
  - o PermissionController não sobe;
  - **questão aberta para a B:** a forma da decisão em tempo de execução (catálogo, diálogo do hospedeiro ou modo Developer).

## 2. Integridade

- **Donos r1:**
  - `FileIntegrityService` e `VerityUtils` (fs-verity dos arquivos de estado);
  - `AppIntegrityManagerService`;
  - `BinaryTransparencyService`;
  - `PackageWatchdog`;
  - verificação de assinatura no PackageInstaller.
- **O que a baseline mostra:** a ativação de fs-verity em `runtime-permissions` (3 vezes) e em `roles` falha com `Permission denied` (EACCES), e a pilha de exceção vai para o log.
- **O que o Aether já tem:**
  - objetos verity no armazenamento do volume (`linux/verity`);
  - digests de todos os artefatos (A0, build 28);
  - catálogo assinado e admissão por registro revisado (build 40).
- **Proposta:**
  - a integridade é do Aether: verity e digests. A integridade de arquivo do Android vira contrato. No r1, `VerityUtils.setUpFsverity` transforma qualquer errno em `IOException`, sem tratar "sem suporte" de forma especial. O suporte é presumido por `isFsVeritySupported()`, verdadeiro quando `DEVICE_INITIAL_SDK_INT` ≥ R ou `ro.apk_verity.mode` = 2. Há dois caminhos limpos: atender o `FS_IOC_ENABLE_VERITY` sobre o verity do volume, ou declarar um produto sem suporte, se os chamadores consultarem `isFsVeritySupported()`. Isso precisa ser conferido por chamador na B. Hoje a recusa com EACCES gera uma pilha a cada gravação.
  - AppIntegrity, BinaryTransparency e PackageWatchdog ficam com omissão por contrato. O catálogo já é a prova de integridade dos apps.

## 3. Concessões de URI

- **Dono r1:** `UriGrantsManagerService`, com cinco dependentes no boot (AMS, ATMS, Clipboard, Notification e Shortcut, segundo a A4). Persiste `urigrants.xml` só quando há concessão persistente; não há nenhuma no volume.
- **O que a baseline mostra:** só os ganchos de ciclo de vida do usuário (`onUnlockingUser`, `onUnlockedUser`). O Counter não concede URIs.
- **Risco:** é contrato público. Apps fora do catálogo que compartilham arquivos (`FileProvider`, `Intent.FLAG_GRANT_*`) dependem dele (A6).
- **Proposta:** núcleo de permissões do QuickCore, com estado em memória por geração, revogação na morte do processo e persistência só para concessões persistentes. As concessões cruzam a autoridade de processos, então o dono precisa ser o mesmo que acompanha a vida dos processos.

## 4. Identidade (usuários, credenciais e UIDs)

- **Donos r1:** `UserManagerService`, `UserController`, `LockSettingsService` (spblob, `locksettings.db`, `recoverablekeystore.db`) e `AccountManagerService`.
- **O que a baseline mostra:**
  - existe um único usuário 0;
  - `userlist.xml` e `0.xml` são gravados por vistas privadas da sessão (`protected.rs`);
  - o zygote do Aether só aceita UIDs de apps admitidos e recusa 10000, 10006, 10008 e 2000 (shell).
- **O que o Aether já tem:** keystore e gatekeeper Rust (chaves, senha sintética em `/keystore/*`), `user_settings` e a identidade do volume.
- **Proposta:**
  - autoridade de usuários no QuickCore: um usuário, sem perfis, com ciclo de vida guiado pelo Gate IN/OUT;
  - credenciais com as autoridades existentes. O LockSettings vira fachada sobre gatekeeper e keystore, sem segunda cópia das credenciais em `locksettings.db` (A7);
  - o mapa de UIDs vem do catálogo (`packages.list` escrito pelo QuickCore);
  - Account fica sob demanda.

## 5. Notificações

- **Dono r1:** `NotificationManagerService` (`onStart` de 78 ms, `notification_policy.xml`).
- **O que a baseline mostra:** o NMS tenta ligar o assistente de notificações (ExtServices). O zygote recusa `android.ext.services` duas vezes, e o binding morre.
- **Proposta:**
  - notificações no hospedeiro, pelo `UNUserNotificationCenter`, com a política (canais, importância, permissão `POST_NOTIFICATIONS`) no QuickCore;
  - o assistente é omitido por contrato, sem tentativa de binding.

## 6. Áudio

- **Donos r1:** `AudioService` (`onStart` de 72 ms), MediaSession e o restante do domínio (A9).
- **O que a baseline mostra:**
  - `AudioSystem` recebe EINVAL (-22) em `setStreamVolumeIndex` (32 vezes) e em `setVolumeIndexForAttributes` (15 vezes);
  - `setParameters` recebe -19 (5 vezes);
  - o `AudioDeviceBroker` não acha dispositivo para a estratégia de telefone.

  O plano de controle Rust (`android/audio`) recusa os índices de volume, e o `AudioService` segue com estado divergente.
- **Proposta:**
  - autoridade de áudio Rust sobre Core Audio (AET-153, Host Native First), dona de volume, foco e roteamento;
  - enquanto o `AudioService` original existir (regimes SystemServer e Híbrido), o plano de controle Rust precisa aceitar e guardar os índices de volume que o r1 envia. Hoje há uma divergência de contrato, registrada para a correção em lote da etapa E.

## 7. Armazenamento

- **Donos r1:** `StorageManagerService` (montagem, desbloqueio por usuário, `last-fstrim`), `DeviceStorageMonitorService` e `StorageStatsService`.
- **O que a baseline mostra:** "storaged not found; trying again", 10 vezes. O `storaged` Rust (`android/storaged.rs`) só sobe no modo de restauração (`session.py`, papel `storaged` com `restore`). Nas sessões comuns, o StorageManager entra no laço de nova tentativa.
- **O que o Aether já tem:** vold, installd, volume trancado e diretórios privados.
- **Proposta:**
  - StorageManager vira fachada sobre vold e volume, com o desbloqueio por usuário guiado pelo Core;
  - `storaged` passa a ser oferecido em toda sessão (contrato `onUserStarted`, já implementado) ou omitido com recusa limpa. A escolha fica para a B, porque a oferta custa um worker;
  - o fstrim é omitido. O APFS cuida do espaço livre.

## 8. Tarefas em segundo plano

- **Donos r1:** `JobSchedulerService`, `AlarmManagerService` e `DeviceIdleController` (este com cinco dependentes, A4).
- **Persistido:** `jobs_1000.xml` com dois jobs do sistema: `WriteFallbackSettingsFilesJobService` (SettingsProvider) e `UsageStatsIdleService`.
- **O que a baseline mostra:**
  - o AMS tenta iniciar processos de fundo que o zygote recusa: PermissionController (6), ExtServices (2), PackageInstaller (1) e shell (1). Cada tentativa gera `ZygoteStartFailedEx` com pilha no log (10 vezes);
  - o laço do statsd e o poll do Tethering (AET-168) também são trabalho de fundo sem consumidor.
- **Proposta:**
  - agendamento no QuickCore sobre temporizadores do host, só para os apps admitidos;
  - os dois jobs de sistema vão com seus donos: o fallback de settings vai para `user_settings` e o UsageStats vai para a omissão de estatísticas;
  - um processo não admitido nunca chega a ser pedido ao zygote. A recusa sai do caminho do AMS, porque a autoridade de processos só conhece apps admitidos;
  - DeviceIdle vira fachada sem doze.

## Achados transversais para a etapa B

- **Recusas sem contrato limpo, com custo em cada sessão:**
  - `dropbox` consultado antes de existir: 126 exceções do `SystemServiceRegistry` na thread 21, em 0,44 s, todas antes de o `DropBoxManagerService` iniciar e publicar `dropbox`. É efeito de ordem do boot;
  - zygote recusando processos não admitidos: 10 pilhas;
  - fs-verity com EACCES;
  - volume de áudio com EINVAL;
  - `storaged` em laço;
  - `NetworkStats` sem mapas BPF (código 95, 8 pilhas);
  - leitores de wakelock e de cpufreq do kernel;
  - Bluetooth nulo;
  - HOME ausente (`No home screen found`, 15 vezes).

  Cada um precisa de um contrato de recusa limpa ou de um dono. No regime QuickCore, quase todos desaparecem junto com o chamador.
- **Lacuna de contrato a corrigir no regime de referência:** os índices de volume de áudio. Os demais itens são indisponibilidade legítima. A correção deles é tornar a recusa limpa, não implementar a função.
