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
- [ ] 2. Fixar os arquivos em `system_profile.rs`, como as demais permissões, com o digest conferido.
  - Preparado: `compat_config()` lê e valida o lock (teste `the_platform_compat_config_is_pinned`). **A publicação entra junto com o passo 3**: na escala 1,0, o compositor ainda recusa o canal de entrada do app, e o regime SystemServer, que é a referência, deixaria de receber toques.
- [ ] 3. Tornar o SurfaceFlinger Rust e a cena independentes da escala: aceitar a escala do `CompatibilityInfo`, incluindo 1,0, sem um valor fixo. Manter a recusa de matrizes não uniformes.
  - Inventário de 19/12 (leitura de código). A escala 0,9 está fixa em cinco donos, e todos mudam no mesmo lote:
    - `scene_wire.rs`: canal de entrada só com escala 1,1111112, e limites do toque em 1200×2667;
    - `scene.rs`: matriz `[0.9, 0, 0, 0.9]` e recorte `extent * 9 / 10`;
    - `surface_flinger/presentation.rs` e `presentation/panel.rs`: extensão inicial 1200×2667 e mapeamento de coordenadas `/1200`, `/2667`;
    - `platforms/macos/android_window.swift`: Canvas 1200×2667 e amostragem `1080/1200`, `2400/2667`;
    - `tools/android_session/session.py`: verificações de 1200×2667 e do quadro RGBX.
  - Regra: a escala sai do `CompatibilityInfo`, ou da matriz que o WMS aplica, e a extensão sai do buffer. Nenhum valor fixo de 0,9 ou 1,0 fica no lugar.
  - [x] 3a. Cena e `scene_wire`: a escala do `WindowInfo` é 1 ou o inverso de um fator r1 (`DOWNSCALE_90` a `_30`), e a extensão do app sai do display nessa escala, com o arredondamento do r1 (`app_extent`). A matriz só pode ser uniforme e de um fator r1. O recorte do buffer volta ao display pela escala do caminho. Os testes cobrem as escalas 1, 0,9 e 0,5 e recusam matrizes não uniformes, com cisalhamento ou fora dos fatores.
  - [ ] 3b. Apresentação: `presentation.rs` (extensão inicial, redimensionamento e mapeamento do toque), `presentation/panel.rs`, o presenter Swift e `session.py` recebem a extensão do buffer em vez de 1200×2667.
- [ ] 4. Controles: um app com `DOWNSCALED` + `DOWNSCALE_90` por override continua com escala 0,9, e um sem override fica com 1,0. A lista de mudanças desabilitadas do `bindApplication` deixa de estar vazia.
- [ ] 5. Nova captura de referência do Counter, para a AET-169 (G9.2 e G9.9), e a matriz do M00 no encerramento, com aprovação conforme o ADR 075.

**Reversão:** remover os pinos restaura o comportamento atual. O passo 3 continua válido nos dois casos.

**Risco:** mudanças antes habilitadas por acidente podem ter mascarado outras falhas, que reapareceriam com os XML. Elas serão classificadas na bateria, sem desabilitar mudanças para esconder divergências.

**Dependência para a AET-169:** os codecs e a autoridade de janelas do G9.9 tomam a escala como entrada, a do `CompatibilityInfo`. Eles são conferidos byte a byte contra a captura atual (0,9) e depois contra a nova captura (1,0).
