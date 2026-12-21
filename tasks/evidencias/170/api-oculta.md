# API oculta no domínio de aplicação

21/12/2026 · AET-170 passo 6. Mac ARM64, macOS 27, Android de referência API 35 de 16 KiB (AVD sem janela). Mesmo DEX, `libart.so` e `dalvikvm64` (variante 0004) nos dois ambientes. Sem sessão Android completa e sem janela.

## Leitura do código (ART `android-15.0.0_r1`)

- `hidden_api.cc:577–654`. Com a política ligada, `blocked` e `max-target-o` só são negados se o target SDK estiver definido e for maior que o da lista. Sem target, um membro `blocked` continua acessível. `max-target-p` e `max-target-q` seguem a mudança de compatibilidade, não o target.
- Consequência: a política (`-Xhidden-api-policy:enabled`) e o `VMRuntime.setTargetSdkVersion` do primeiro recorte são necessários juntos.

## Fixture

[HiddenApiProbe.java](../../../tests/fixtures/hidden-api/HiddenApiProbe.java), carregado por `-cp`, no domínio de aplicação. DEX df1c10ce…, igual em dois builds. Lê por reflexão um membro do `core-libart` de cada lista. Os flags foram conferidos com `dexdump` no jar 43ccd4e2…, o mesmo das sessões.

| Lista | Membro |
| --- | --- |
| `unsupported` | `VMRuntime.getCurrentInstructionSet()` |
| `max-target-o` | `CloseGuard.isEnabled()` |
| `max-target-q` | `EmptyArray.BYTE` |
| `blocked` | `VMRuntime.getSdkVersion()` |

## Resultado

Lote `aet-170/20261221-031644-hidden-api` (fixado), pasta `run2`, evidência bruta `run-20261221-001844.MDRADMZ7`, saída 0.

| Caso | `unsupported` | `max-target-o` | `max-target-q` | `blocked` | Aether |
| --- | --- | --- | --- | --- | --- |
| `off` | permitido | permitido | permitido | permitido | igual |
| `policy` (sem target) | permitido | permitido | negado | permitido | igual |
| `target-26` | permitido | permitido | negado | negado | igual |
| `target-28` | permitido | negado | negado | negado | igual |
| `target-36` | permitido | negado | negado | negado | **divergência conhecida**, saída 3 |

O caso `off` usa as opções que o worker tinha antes do passo 6: um app de terceiros alcançava as quatro listas.

## Divergência do `target-36`

Não vem da API oculta. A partir do target 29, `OatFileManager::RunBackgroundVerification` (`oat_file_manager.cc:789–866`) verifica em segundo plano os DEX que ficam no diretório de dados do processo. Neste laboratório esse diretório é vazio, e o prefixo vazio casa com qualquer DEX. O ART cria então `oat/` ao lado do DEX. A referência aceita (`oat/arm64/m03-hidden-api.vdex`). O perfil do laboratório não admite essa escrita e para antes do `main`. A primeira execução reprovou por isso (`run-20261221-001644.UdfsA8Tk`, saída 1, pasta `run`). A escrita não foi liberada. O caso fica na suíte com a parada declarada.

Em um app real, esse caminho só vale para DEX secundário carregado do próprio diretório de dados. Não foi exercitado em sessão. A conferir quando houver um consumidor.

## Sessões arquivadas com a especialização ativa

Releitura de 21/12 dos lotes ainda retidos. Em 14 sessões, 11 da calculadora (target 36) e três do Counter (target 35), o worker registrou o target e `disabled=[166236554]`. Nenhuma tem linha `hidden_api.cc … Accessing hidden`: os dois apps não tocaram em membro negado. Isso mostra que a política não causou regressão visível neles, e não que a negação ocorre na sessão. Só uma delas não tem linha fatal pelo ADR 084 (`20261221-022731-1429cf12cc/priority-after`, calculadora em QuickCore).

## O que falta

- O `target-36` do app real na sessão, que hoje só tem a linha `visual: art target=36`, e a lista de mudanças desabilitadas entregue por `setDisabledCompatChanges`.
- O controle de um app de sistema (`android:ui`), que continua sem a política.
- Os roteiros da calculadora e o Counter, com a tela livre e desbloqueada.

Reprodução, com a referência ativa (`tests/differential/reference.sh start`):

```sh
python3 -B tests/differential/managed-probes.py hidden-api --logs target/differential/suites/aet-170/<UTC>-hidden-api/run
```

## Segundo recorte do passo 6 · planejamento de 21/12

Os dois APKs próprios históricos `tests/fixtures/{activity-probe,home-probe}/build.sh` fixam target 35. `probe_code` na AET-062 3E.1 (commit `264458a1`) separa o digest do Activity Probe dos pins de Home/visuais, antes da admissão de código. `m03::launch` já constrói `ui_start` somente para ActivityThread supervisionado, recusa papéis concorrentes e escolhe Home, probe, visual ou `android:ui`. O boot class path para os três perfis históricos contém `m05-framework.dex`; o `FrameworkProbe.java:379–419` verifica UID e sequência, aplica as políticas atuais de renderer e chama ActivityThread. O APK e o seu DEX seguem o domínio de aplicação. O SystemServer direto e o instalador têm outros caminhos e não recebem a política de usuário. A referência do target 35 do sistema está nos `packages.list` e pedidos zygote do passo 3. O perfil visual mantém os alvos de `AdmittedApp`.

Para preservar bytes de `FrameworkProbe` usados em fixtures anteriores e no SystemServer (`883146fa…`, `c8329180…`), o novo entrypoint Java próprio `HistoricalAppProbe` delega às mesmas quatro entradas já existentes após especializar o ART. Compilado separadamente com a toolchain pinada, somente seu DEX é acrescentado ao boot class path do worker histórico (Home, Activity Probe, android:ui) e com SHA explícito no driver. Validar UID, perfil, sequência, target 35 e lista de compat do r1 antes da inicialização. Policy 2 em Home e Activity Probe desde a partida, policy padrão r1 0 preservada em android:ui. O alvo 35 e as mudanças desabilitadas são aplicados aos três antes de ActivityThread. O worker visual permanece com seu entrypoint atual. Não modificar o DEX comum, as assinaturas dos APKs, os perfis de confinamento ou a seleção de processos. O build normal do FrameworkProbe e o direto produzem a nova fixture, com verificação dos pins históricos. Reversão remove apenas o entrypoint, a opção e o argumento de especialização do recorte histórico.

Matriz: build Java reproduzido duas vezes, SHA dos DEXs anteriores idêntico, novo entrypoint com perfil e argumentos estritos, teste Rust do target e dos IDs, check bin e Clippy. Prova headless seletiva do Activity Probe e, se o roteiro existente disponibilizar, Home e android:ui com logs `art: historical profile=… target=35 disabled=[166236554]` antes de `framework: entering upstream ActivityThread.main`. Variantes sem sessão, systemserver e instalador continuam sem argumentos, nenhuma alteração de permissões. Validar a sequência própria e o oráculo de encerramento com ADR 084. A negação real de API oculta foi medida no primeiro recorte headless, e a sessão deste segundo deve conservar a política. Não declarar aprovação da sessão por presença de uma linha de diagnóstico.

### Bloqueio encontrado no LAB histórico

Primeiro executável com entrypoint novo: build Java normal `013359.KDR6fNXU`, direto visual `013445.povo3YjO`, preservam SHA dos DEXs comuns (`883146fa…`, `c8329180…`, client `9c0cfcf6…`), novo `5643b9f102c6aedfd2185120b877c21b43b34f23e084c70ff1a0d816435f9f56`. Seletor binário e Clippy (`013450.7AGbZHvP`, `013544.Khcc6yur`) exit 0. O primeiro lote do runner falhou antes da sessão (`013705.8CFVEtXj`) por compilação sem feature audit: `counter_load` cfg ausente (diagnóstico raw `013759.X8dwpAVT`), guardada a chamada, build release keystore `013816.2nbvvxu5` exit 0. Lote histórico `013959.aTEX8F6E` (`20261221-043959-33e20d130d`) 0/3, antes do worker: direct recusou criação de Activity Probe, event recusou android:ui, window recusou Home. Authority registra flags 21047296/21039104 e seinfo target10000 para usuário, do perfil anterior ao passo 3. O Rust `system_profile::stage` já projeta os XML fixados em `compat_config.lock` no produto; `tools/android_session/session.py::stage_aosp_profile` exclusivo do LAB ainda não os lê. Verificado `direct/logs/session/manifest.txt` sem compatconfig. A validação de zygote atual exige flags 23144448/18941952 e target real. Corrigir a montagem do LAB com as mesmas nove entradas e digests da imagem, sem mudar o zygote. No sistema, reaproveitar `Store.materialize` e as linhas de metadata do perfil; no ART, manter UID:GID 1000:1000 arquivo 0644 e diretório 0:2000 0755, geometria de libart.so. Não tocar a composição Core. Se houver outros bloqueios, preservar o próximo lote e corrigir pelo contrato observado. A leitura original e o build sem audit corrigido serão registrados em AET-169 também.

### Resultado após projeção dos XML no LAB

No `stage_aosp_profile` só LAB lê o lock do Core. Sistema reutiliza publicação dos objetos pelo CAS, ART usa seus atributos e statfs pinados. `py_compile` 014211.RCXhSOLc, exit 0. `historical_worker.py` lote `20261221-044327-8071929525` (`014327.3TjrVHex`), fixado, 1/3. Os três entrypoints registram `target=35 disabled=[166236554]` antes de ActivityThread:

| Caso | Observação | Resultado |
|---|---|---|
| direct | Activity Probe PID68626, sete eventos, 42 processos recolhidos, 12 SIGTERM, 0 SIGKILL, seis controles revogação e readiness=false. Sem fatal do scanner. | APPROVED |
| event | Activity Probe PID68804, android:ui PID68765, ambos especializados; oráculo de retirada 44 processos, 14 SIGTERM. | FAILED, `android.anim`, `managed.stderr:9525` |
| window | Home Probe PID68904 e Activity Probe especializados. IVold falhou na bootstrap e `android.anim` `managed.stderr:9441`. | FAILED |

O lote anterior 0/3 permanece preservado. O LAB agora chega a executar os três papéis com seus targets e flags esperados e demonstra o direct; event/window exigem a correção da [cena HOME G11.16e](../169/hibrido-g11.md#g1116e--retirada-das-janelas-home-históricas-2112). A captura opt-in permite coletar a transação exata. AppSearch avançou até o [mapper temporário G11.13o](../169/hibrido-g11.md#g1113o--schematypemapper-temporário-2112). Não aprovar as sessões com fatal nem inferir que Home ou android:ui completaram o contrato integral. `python3 -B tasks/evidencias/170/historical_worker.py` repete os três casos sem janela macOS, sobre as duas instalações próprias já provisionadas. Para investigação de cena usar `--case event --case window --capture-scene`.

**Recoleta G11.16f/G11.13q** `021132.sf5oZPVM`, lote fixado `20261221-051132-7f8bac1d68`: direct e event aprovados (2/3), agora android:ui tem especialização e encerramento sem fatal. Home window ainda FAILED. Os dois workers chegam ao ART e não há nova exceção fatal de android.anim; `vold.stderr` mostra `prepareUserStorage`, reset, usuário 0 adicionado, `onUserStarted` code8 recusado com -7, e retirada. `StorageManagerService` registra IVold UnsupportedOperationException; o verificador corretamente reprova. O caminho LAB window não possui media/0 autenticado e `src/subsystems/android/vold.rs::USER_STARTED` exige o descritor e a concessão de armazenamento preparada. `VoldNativeService.cpp:201–205` r1 exige system/root e chama `VolumeManager::onUserStarted`; `VolumeManager.cpp:400–424,452–485` cria EmulatedVolume interno e inclui usuário em mStartedUsers. Não há equivalência por simples sucesso sem volume. Fontes r1 fixadas em `target/aet170-vold-src-JsqT5d`, SHA-256 VoldNativeService `d3f855bcf108055f92babb74ba2c55008d7b6b651a3ec3693e52edbca098328c`, VolumeManager `f506f87302655f4f6c497993232f52fd43af9de2afa7e7ad05dfd994b65c5672`. A prova window precisa de contrato de media próprio em recorte de armazenamento e segurança, ainda não concedido. Preservar essa recusa, sem mudar o volmgr nem observar sucesso pela linha de ART.

O controle `transient` da AET-119 é independente: HOME temporária antes de desbloqueio, sem conceder media. Acrescentar `--case transient` ao runner, mesma fixture própria, mesma prova de especialização do Home. Se o usuário permanecer bloqueado, exigir no oráculo a transição `control.transient.observed` e ausência de Activity/allocator/zygote/user-login. Se o laboratório seguir a abertura normal, exigir também a prova Activity e oráculo normal. O resultado não substituirá a falha window nem esconderá a dependência de armazenamento.

**Controle transient aprovado** (21/12). Lote fixado `20261221-051552-773d50c763` (`021552.RtyeDgZm`), 1/1, 53,697 s. Home registra `home-app target=35 disabled=[166236554]` antes de ActivityThread, `control.transient.observed` e retirada conferidas pelo oráculo original. Sem Activity Probe nem concessão de media. A janela histórica após desbloqueio continua reprovada e o teste transient preserva o contrato de usuário bloqueado.

### Recorte de armazenamento autenticado existente (21/12, planejamento)

Leitura de `tools/android_session/session.py:3417–3421,3804–3823`: o LAB só obtém o FD `media/0` quando RESTORE_RESET está habilitado e exige LATE_RESET, reopen, modo direct, volume descartável m05-close-* e sem controle alternativo. `start_installd` antecede `verified-ce`; `installd/layout.rs:69–86` verifica todos os diretórios CE por identidade e media/0 vazio. `storage_directory:1649–1661` abre componentes com O_DIRECTORY/O_NOFOLLOW, verifica UID real e modo 0700 do host. `m03.rs:510–520` usa descritores herdados distintos para Binder, canal de admissão e media. `DirectoryBoot::with_media_directory` exige CE verificada, launch existente, diretório ainda vinculado e modo 0700. `Vold::volume:373–405` publica objeto emulated;0 *desmontado*, sem caminho externo/FUSE; RESET pós-Prepared com media passa a Restoring e revoga canal da admissão anterior; USER_STARTED exige serial0, preparação/restauração e FD válido. `direct_storage_order:3011–3031` exige bootstrap inicial e, no restore, segundo reset seguido de criação desmontada e keyguard replay. Nenhuma dessas condições autoriza acesso a arquivos de mídia por app. A janela histórica HOME tem perfil e sequência diferentes; ativar RESTORE_RESET nela é expressamente recusado pelo LAB. Não usar esse controle para contornar window.

Recorte independente AET-170/AET-128: executar o contrato já existente de late reset sobre **a própria** fixture m05-close-b, sem ampliar perfis ou descriptors de produção. Estender `historical_worker.py` com casos opt-in `reset-denied` (LATE_RESET, saída 1 e motivo exato) e `restored` (LATE_RESET+RESTORE_RESET, saída0, media existente autenticado apenas por fluxo original), preservando `window`, `transient`, `direct`, `event`. Verificar especialização ART antes de ActivityThread e oráculo original `activity-shutdown.py` reset/restore, custódia de owner e identidade, fatal scan do executor e recolhimento; após ambos, direct já comprovado em nova sessão deve demonstrar nova admissão sem herdar FD anterior. Fixar lote bruto dos três casos. Não mudar autorização de armazenamento nem aceitar window por analogia; evidência informa decisão futura do dono AET-062/149 e contrato de janela. Reversão só retira os dois casos da fixture de validação.

**Resultado:** `042949.gRuhOXjh` exit0, lote fixado `20261221-072949-b22a6b141a`, 3/3 em 50,846 s. reset-denied PID94433 exit1 esperado, motivo de late reset preservado, 42 recolhidos/12 SIGTERM, sem media/start; restored PID94514 exit0, 43 recolhidos/13 SIGTERM, preparação inicial, aposentadoria de admissão, segundo reset+serial0, emulated;0 criado desmontado, onUserStarted e keyguard replay, morte do listener; direct PID94618 exit0, nova admissão, 42 recolhidos/12 SIGTERM e sem media/start. Todos target35 e disabled=[166236554] antes da ActivityThread, zero SIGKILL, cinco recusas e seis verificações de revogação por caso, readiness=false, custódia identidade/owner conservada e nenhum fatal inesperado. O resultado verifica o contrato existente sobre a própria fixture, preservando a falha window e as condições distintas de HOME. Não concede media à janela nem ao app.

**Repetição coordenada G11.17a (21/12)** [custo storaged](../169/hibrido-g11.md#g1117a--medida-do-storaged-existente-no-restore-planejamento-2112). Novo trace fixado 20261221-110238-47750081a5 1/1 restaurado, 43 recolhidos, PID Activity29655, custódia/especialização e oráculo original preservados. Oferta e primeiro dispatch storaged code1 medidos. Primeira coleta 20261221-110142-ee2ef48cbf FAILED por nome novo de marca, corrigido ao formato de before_stop existente, sem relaxar oráculo.
