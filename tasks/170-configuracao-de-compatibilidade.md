# AET-170 — Configuração de compatibilidade da plataforma na imagem da sessão

**Estado:** planejamento aberto em 19/12/2026, Pós-M06. Encontrada pela [AET-169](169-quickcore-autoridade.md) no G9.9, ao decodificar o `IWindowSession` da captura do G9.1. A AET-170 afeta o regime SystemServer, a referência das demais tarefas. A implementação segue a validação em lote ([ADR 075](../docs/decisions/decisoes.md#adr-075--implementação-integral-e-validação-por-lote)) e é publicada num build próprio, sem ampliar outros escopos.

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

- [ ] 1. Obter do build r1 os XML de `compatconfig` de `system` e `system_ext`, com a origem e o sha256 de cada um. A geração vem de `platform_compat_config`. Não sintetizar a partir das anotações sem um ADR.
- [ ] 2. Fixar os arquivos em `system_profile.rs`, como as demais permissões, com o digest conferido.
- [ ] 3. Tornar o SurfaceFlinger Rust e a cena independentes da escala: aceitar a escala do `CompatibilityInfo`, incluindo 1,0, sem um valor fixo. Manter a recusa de matrizes não uniformes.
- [ ] 4. Controles: um app com `DOWNSCALED` + `DOWNSCALE_90` por override continua com escala 0,9, e um sem override fica com 1,0. A lista de mudanças desabilitadas do `bindApplication` deixa de estar vazia.
- [ ] 5. Nova captura de referência do Counter, para a AET-169 (G9.2 e G9.9), e a matriz do M00 no encerramento, com aprovação conforme o ADR 075.

**Reversão:** remover os pinos restaura o comportamento atual. O passo 3 continua válido nos dois casos.

**Risco:** mudanças antes habilitadas por acidente podem ter mascarado outras falhas, que reapareceriam com os XML. Elas serão classificadas na bateria, sem desabilitar mudanças para esconder divergências.

**Dependência para a AET-169:** os codecs e a autoridade de janelas do G9.9 tomam a escala como entrada, a do `CompatibilityInfo`. Eles são conferidos byte a byte contra a captura atual (0,9) e depois contra a nova captura (1,0).
