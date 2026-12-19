# AET-170 — Configuração de compatibilidade da plataforma na imagem da sessão

**Estado:** em andamento desde 19/12/2026 (passo 1 concluído), Pós-M06. Encontrada pela [AET-169](169-quickcore-autoridade.md) no G9.9, ao decodificar o `IWindowSession` da captura do G9.1. A AET-170 afeta o regime SystemServer, a referência das demais tarefas. A implementação segue a validação em lote ([ADR 075](../docs/decisions/decisoes.md#adr-075--implementação-integral-e-validação-por-lote)) e é publicada num build próprio, sem ampliar outros escopos.

## Fatos medidos

Captura `20261219-160644-capture-g9` da AET-169, Counter, targetSdk 35:

- O `CompatibilityInfo` do `bindApplication` traz as flags `0x24` (`NEVER_NEEDS_COMPAT | HAS_OVERRIDE_SCALING`), `applicationDensity` 178 e as escalas 0,9 / 1,111 / 0,9 / 1,111.
- A lista de mudanças de compatibilidade desabilitadas do `bindApplication` está vazia.
- O `addToDisplayAsUser` e o `relayout` descrevem o display em coordenadas de app: quadro de 1200×2667 (1080×2400 dividido por 0,9) e escala da forma do display 1,111. O `sizeCompatScale` é 1,0.
- O SurfaceFlinger Rust do Aether só aceita canais de entrada com escala 1,1111112 e camadas com matriz 0,9 (`surface_flinger.rs` e `scene.rs`, desde o commit 7c714720 da AET-030).
- A sessão não tem `/system/etc/compatconfig` nem `/system_ext/etc/compatconfig`. O único `compatconfig` presente é o do APEX `com.android.permission` (`session/manifest.txt`). `system_profile.rs` não fixa nenhum arquivo desses diretórios.

## Leitura do código r1 (não é teste diferencial)

- `CompatConfig` (`services/core/java/com/android/server/compat/CompatConfig.java`) lê `etc/compatconfig` da raiz, de `system_ext` e dos APEX. `isChangeEnabled` responde `true` para uma mudança desconhecida: "unknown changes are enabled by default".
- `CompatModePackages.getCompatScale` consulta `DOWNSCALED` e `DOWNSCALED_INVERSE`, que no r1 são `@Disabled`. Com as duas desconhecidas, as duas estão habilitadas. `getScalingFactor` devolve 0,9, pois `DOWNSCALE_90` é a primeira testada e também está habilitada. `DOWNSCALED_INVERSE` tem precedência, então a escala do app é 0,9.
- Sem provedor de escala: o `GameManagerService` só configura jogos, e o Counter não é jogo.

## Consequência

Na referência atual, toda mudança `@Disabled` do framework e dos serviços está **habilitada para todos os apps**, não só a de escala. Num aparelho r1 real, elas ficam desabilitadas até um override. A divergência atinge apps de terceiros (AET-154) e a referência do QuickCore (AET-169). Também explica por que o Aether passou a esperar a escala 0,9 no compositor.

## Plano

- [x] 1. Obter do build r1 os XML de `compatconfig` de `system` e `system_ext`, com a origem e o sha256 de cada um. A geração vem de `platform_compat_config`. Não sintetizar a partir das anotações sem um ADR.
  - Origem (19/12): a própria imagem de referência, fixada em [reference.lock](../tests/differential/reference.lock) (`sha256_system.img` conferido). Ela é a origem dos jars da sessão. Exemplo: o `framework-location.jar` lido da imagem tem o digest `fa815629…` de [activity-system-server-classpath.lock](../tests/differential/activity-system-server-classpath.lock). Logo, os XML correspondem às mudanças compiladas nos jars que a sessão carrega.
  - `/system/etc/compatconfig` tem 8 XML, com 272 mudanças, das quais 64 são `disabled="true"`. `system_ext` não tem nenhum. Os XML confirmam a leitura acima: `DOWNSCALED_INVERSE` (273564678), `DOWNSCALED` (168419799) e `DOWNSCALE_90` (182811243) têm `disabled="true" overridable="true"`.
  - O [script da fixture](../tests/fixtures/aosp-profile/compat_config.sh) lê os arquivos com o `debugfs`, no próprio ext4 da imagem, sem extrair a partição. Ele confere cada arquivo com o [lock](../src/core/app/activity/compat_config.lock), recusa XML fora do lock e põe os arquivos no armazém imutável (`target/store/sha256`).
- [x] 2. Fixar os arquivos em `system_profile.rs`, como as demais permissões, com o digest conferido.
  - Preparado: `compat_config()` lê e valida o lock (teste `the_platform_compat_config_is_pinned`). A publicação entrou depois dos passos 3a–3d (19/12): os 8 arquivos saem do armazém para `/system/etc/compatconfig`, conferidos pelo digest, como os demais pinos do armazém. O `SystemServer` lista o diretório pela permissão de listagem de imagem que já tem.
- [ ] 3. Tornar o SurfaceFlinger Rust e a cena independentes da escala: aceitar a escala do `CompatibilityInfo`, incluindo 1,0, sem um valor fixo. Manter a recusa de matrizes não uniformes.
  - Inventário de 19/12 (leitura de código). A escala 0,9 está fixa em cinco donos, e todos mudam no mesmo lote:
    - `scene_wire.rs`: canal de entrada só com escala 1,1111112, e limites do toque em 1200×2667;
    - `scene.rs`: matriz `[0.9, 0, 0, 0.9]` e recorte `extent * 9 / 10`;
    - `surface_flinger/presentation.rs` e `presentation/panel.rs`: extensão inicial 1200×2667 e mapeamento de coordenadas `/1200`, `/2667`;
    - `platforms/macos/android_window.swift`: Canvas 1200×2667 e amostragem `1080/1200`, `2400/2667`;
    - `tools/android_session/session.py`: verificações de 1200×2667 e do quadro RGBX.
  - Regra: a escala sai do `CompatibilityInfo`, ou da matriz que o WMS aplica, e a extensão sai do buffer. Nenhum valor fixo de 0,9 ou 1,0 fica no lugar.
  - [x] 3a. Cena e `scene_wire`: a escala do `WindowInfo` é 1 ou o inverso de um fator r1 (`DOWNSCALE_90` a `_30`), e a extensão do app sai do display nessa escala, com o arredondamento do r1 (`app_extent`). A matriz só pode ser uniforme e de um fator r1. O recorte do buffer volta ao display pela escala do caminho. Os testes cobrem as escalas 1, 0,9 e 0,5 e recusam matrizes não uniformes, com cisalhamento ou fora dos fatores.
  - [x] 3b. Apresentação no SurfaceFlinger Rust. A fila guarda a extensão inteira do app, que é a do primeiro quadro. Antes de apresentar qualquer quadro, ela é conferida com o `app_extent` da escala da janela na cena. Uma divergência fecha a apresentação. O redimensionamento, o mapeamento do toque e o limite do painel usam essa extensão. 1200×2667 continua só como o padrão que o presenter assume quando o quadro não declara a extensão (`PRESENTER_DEFAULT`). Qualquer outra extensão viaja com o quadro, no bit 61 do protocolo existente.
  - [ ] 3c. Presenter Swift, broker e worker. Presenter feito em 19/12, falta o broker:
    - [x] `android_window.swift`. O primeiro quadro define o Canvas e a extensão inteira, e os seguintes só mudam por redimensionamento pedido. `canvas(for:full:)` limita pela extensão inteira. O shader do painel compõe em pixels do Canvas, e o SF divide a pose pelo fator r1 (`scene::compat_factor`), porque dividir é exato e multiplicar pelo inverso dá 1,0000001, que o presenter recusaria. As duas pontas mudaram juntas. O build compila o presenter com `-warnings-as-errors`. O `frame_reader.h` não muda: seus limites externos (240..1200 × 240..2667) já admitem 1080×2400, e a extensão explícita viaja no caminho interativo.
    - [x] `tools/android_session/session.py`. O instantâneo visual reconhece a extensão pelo tamanho do segmento entre as extensões do display nas escalas r1 (`snapshot_extents`). Os 14 tamanhos arredondados a 16 KiB são distintos, e 1200×2667 dá os 12 801 600 bytes do log de referência. O regex do log do preview aceita a extensão real. O limite externo do redimensionamento (240..1200 × 240..2667) continua contendo toda extensão possível em 1,0 e 0,9, e quem confere exatamente é o SF.
    - [ ] Conferir na etapa D o caminho não interativo. O `frame_reader.h` ainda espera 1200×2667 num quadro sem extensão declarada, e o `preview_visual` lança o presenter com outros argumentos. O SF só declara a extensão quando há canal de eventos. Se esse caminho continuar em uso, a correção é o SF declarar a extensão também nele, e não ampliar o leitor.
    - Sem mudança prevista no worker visual do app: ele recebe a extensão nos pacotes de redimensionamento.
  - [x] 3d. Harnesses diferenciais que fixam 1200×2667 e passam a tirar a extensão do primeiro quadro (`canvas layer=… extent=`). Eles mudam junto com a ativação do passo 2:
    - `visual_frames.py` (tamanho padrão);
    - `visual_cohort.py`, `visual_content.py` e `visual_replay.py` (sequência de redimensionamento `1200x1200`, `1200x750`, `1200x2667`, que em 1,0 passa a ser limitada a 1080 de largura pelo `canvas(for:full:)`);
    - `visual_ownership.py` (limite de extensão);
    - `visual_identity_test.py`, `visual_ownership_test.py` e `counter_clicks_test.py` (registros de exemplo).
    A mudança é de expectativa: a escala 1,0 é o comportamento correto do r1. Os registros de antes e depois ficam na evidência, e nenhum caso é removido ou enfraquecido.
    - Feito em 19/12. `visual_frames.py` expõe `whole_extent` (o display numa escala r1) e `layout_sequence` (quadrado, paisagem e retrato na largura inteira, terminando na extensão inteira). O `visual_cohort.py` expõe `initial_layout`. Quadro sem linha `canvas` mantém o padrão do presenter, como o `PRESENTER_DEFAULT` do SF. O `visual_ownership.py` limita cada canvas pelo primeiro, que precisa ser uma extensão inteira: em 0,9 isso é exatamente o 1200×2667 de antes. O `visual_content.py` lê os três rótulos de evidência do próprio trace. O presenter salva a evidência na largura inteira (quadrado, paisagem ou retrato).
    - Os números da paisagem e da janela inicial não são previstos pelo harness. Eles dependem do aspecto da janela e do arredondamento de 10 px do presenter. A igualdade exata entre o pedido do presenter, o redimensionamento e o quadro apresentado continua sendo conferida.
    - Testes: `visual_layout_test.py` (3, novo), `visual_identity_test.py` (14), `visual_ownership_test.py` (4), `visual_replay_test.py`, `counter_clicks_test.py` e `counter_board_test.py` aprovados. Os registros históricos em 0,9 continuam válidos.
- [ ] 4. Controles: um app com `DOWNSCALED` + `DOWNSCALE_90` por override continua com escala 0,9, e um sem override fica com 1,0. A lista de mudanças desabilitadas do `bindApplication` deixa de estar vazia.
- [x] 4a. Achado da primeira sessão com os XML publicados (19/12, calculadora, `20261219-215325-discover-g10`). O zygote do Aether recusou o processo do app: `--runtime-flags=23144448 … --seinfo=default:targetSdkVersion=36:complete`. Os perfis fixos do zygote, o oráculo do `packages.list` e o `session.py` tinham gravado o que o r1 pede com toda mudança `@Disabled` ativa:
  - `GWP_ASAN` (135634846) ativo dava `GWP_ASAN_LEVEL_ALWAYS` (2<<21). Desabilitado, o `ProcessList.decideGwpAsanLevel` r1 dá `LOTTERY` (1<<21) a app de sistema e `DEFAULT` (3<<21) a app de usuário. As flags passam de 21047296 para 23144448 (usuário) e de 21039104 para 18941952 (`android:ui`, de sistema).
  - `SELINUX_LATEST_CHANGES` (143539591) ativo dava `targetSdkVersion=10000` no seinfo. Desabilitado, o `SELinuxMMAC` r1 escreve o target SDK do pacote: 36 na calculadora e 35 nas fixtures e nos pacotes da imagem.

  O `packages.list` da sessão confirma os valores: `org.fossify.math … default:targetSdkVersion=36` e `targetSdkVersion=35` em todos os pacotes de sistema. Os mesmos pedidos de app de sistema da sessão trazem 18941952. As flags do `android:ui` são derivadas desses e ficam a conferir na bateria. Corrigidos `zygote.rs` (perfis e seinfo pelo target da linha admitida), `package_list.rs` (seinfo pelo target, com recusa explícita de 10000) e `session.py`. O domínio SELinux não muda, porque o `seapp_contexts` r1 dá `untrusted_app` a todo target ≥ 34. A observação do G6 da AET-169 sobre o seinfo 10000 fica explicada.
  - Segunda sessão (`20261219-215726-discover-g10`): o pedido passou a trazer `--disabled-compat-changes=<67 ids>` logo antes da classe, como o `ZygoteProcess.startViaZygote` r1 faz quando a lista não está vazia. O zygote do Aether aceita o argumento só nessa posição, com ids crescentes, sem zeros à esquerda e no máximo 512, e repassa o mesmo pedido de antes (`without_disabled_changes`, teste `disabled_compat_changes_come_sorted_just_before_the_class`).
  - **Lacuna registrada:** na referência, o filho do zygote também entrega a lista ao ART (`VMRuntime.setDisabledCompatChanges`, em `ZygoteInit.zygoteInit`). O worker do Aether recebe só o `bindApplication`, que instala a lista no lado Java (`AppCompatCallbacks`). As consultas de compatibilidade feitas pelo próprio ART veem todas as mudanças ativas. A conferência entra no passo 4, com uma mudança consultada pelo ART.
  - Terceira sessão (lote `20261219-215927-discover-g10`): calculadora e Counter abriram com exit 0, 10 quadros e nenhum log fatal, os dois com `RGBX=1080x2400`. É a primeira observação em sessão da escala 1,0, a do r1 com a configuração da imagem. Os registros de 0,9 continuam como histórico.
  - [x] Roteiros da bateria funcional na escala 1,0. As coordenadas e os digests da calculadora eram do drawable de 1200×2667, e o primeiro roteiro recusou com `malformed`. Medidos de novo no snapshot do próprio instrumento (lote `20261219-220302-calculator-snapshot`, fixado). Novo `calculator-input-1080x2400.script`: 10/10, "7+8" por OCR e `match` d547d649… no visor (0 480 1080 320). O PNG mostra 15 com a conta 7+8. `calculator-reopen.script`: 9/9, `match` 953d5710…, e o PNG mostra 72 com a conta 9×8. Nenhum log fatal nas duas sessões. Os controles `calculator-malformed`, `calculator-unmatched` (999 no visor) e `calculator-mismatch` (digest do 15 sobre o visor em 0) foram ajustados à região nova e recusados pelos motivos declarados (`malformed`, `timeout step=2` e `timeout step=2`; lote `20261219-220756-calculator-controls`). A varredura fatal desse lote achou um abort do apexd no recolhimento, tratado na [AET-149](149-confinamento-hospedado.md#recolhimento-do-domínio-binder-19122026). `calculator-input.script` fica como histórico da escala 0,9. `matrix.sh` (AET-148) e `capture_g10.py` apontam para o roteiro novo.
- [ ] 5. Nova captura de referência do Counter, para a AET-169 (G9.2 e G9.9), e a matriz do M00 no encerramento, com aprovação conforme o ADR 075.

**Reversão:** remover os pinos restaura o comportamento atual. O passo 3 continua válido nos dois casos.

**Risco:** mudanças antes habilitadas por acidente podem ter mascarado outras falhas, que reapareceriam com os XML. Elas serão classificadas na bateria, sem desabilitar mudanças para esconder divergências.

**Dependência para a AET-169:** os codecs e a autoridade de janelas do G9.9 tomam a escala como entrada, a do `CompatibilityInfo`. Eles são conferidos byte a byte contra a captura atual (0,9) e depois contra a nova captura (1,0).
