# AET-223 — Zephyr Z14: desenho do Flutter antes do Impeller

**Estado:** Em andamento, em investigação · **Depende de:** [AET-219](219-zephyr-benchmarks.md) para as medidas. O adaptador depende de [AET-222](222-zephyr-motor-2d.md).
**Trilha:** Zephyr (`Z14`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Estudo:** [Zephyr por tecnologia](../docs/research/zephyr-por-tecnologia.md)

## Objetivo

Descobrir, com provas, se o Zephyr deve receber a `DisplayList` do Flutter e desenhar direto no Metal, com o APK intacto. A resposta pode ser não.

## Provado em 26/12/2026

- [x] A superfície do Flutter recebe a `DisplayList` pronta antes do Impeller (leitura da 3.47.9).
- [x] A engine do APK não oferece ponto externo de encaixe. Só exporta `JNI_OnLoad`, dados do ICU e o Flutter GPU.
- [x] Engine alterada, da mesma versão, funciona sem recompilar o app. As de outra versão e o hash trocado são recusados. [Teste](../tests/differential/flutter_engine_swap.py), 5 de 5, `run-20261226-100743.wlrWanlr`.
- [x] A interface de desenho mudou no máximo 21 linhas por salto de versão, da 3.29.3 à 3.50.0. O Impeller muda milhares.
- [x] Tamanho das listas por quadro, de 1 KB a 560 KB. [Teste](../tests/fixtures/flutter-scenes/test/volume_test.dart).

## A provar, nesta ordem

- [x] Onde está o tempo de um quadro Flutter no Aether: na espera pela tela, com um quadro por vez. O Dart leva de 0,2 a 1 ms. [Medição](evidencias/213/README.md).
- [ ] Bytes e chamadas GLES das mesmas cenas, para comparar com as listas.
- [ ] Teto do ganho com o Impeller avulso sobre Metal (arquivo oficial de 237 MB, baixar só com autorização).
- [ ] As mesmas cenas por Vulkan com KosmicKrisp ([AET-217](217-zephyr-vulkan.md)).
- [ ] Mudança entre versões também em imagens, texto, shaders e capturas.
- [ ] Custo de compilar uma engine: disco, tempo e reprodução.
- [ ] Carregar a substituta no Aether, escolhida por digest, com o APK intacto em disco e a troca registrada.

## Regra de decisão

O adaptador só entra se ganhar do caminho Vulkan em latência ou memória, acima da dispersão, com imagem igual. Senão, o Flutter fica no caminho Vulkan ou GLES e o motivo é registrado.

## Limites fixos

- APK sem alteração. Nada de mudar código na memória. W^X e conferência de `svc` valem para a engine substituta.
- Nenhuma escolha pelo nome do app.
- Engine sem versão idêntica nunca é usada.
- App que confere a própria biblioteca fica com a original. A troca não é disfarçada.
- Flutter GPU continua na engine original.
- Se virar opção do usuário, passa pelo [Aether Settings](182-configuracoes-android.md).
