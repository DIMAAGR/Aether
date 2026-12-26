# AET-215 — Zephyr Z07: interface do Android no motor próprio (HWUI)

**Estado:** Planejada, com objetivo trocado em 26/12/2026 (etapa 7 da ordem aprovada) · **Depende de:** [AET-222](222-zephyr-motor-2d.md), [AET-216](216-zephyr-frontend-gles.md).
**Trilha:** Zephyr (`Z07`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Plano:** [onde cortar](../docs/architecture/zephyr-motor-proprio.md#3-onde-cortar)

## Objetivo

Levar as telas nativas do Android ao [motor 2D](222-zephyr-motor-2d.md), sem Skia na GPU. O HWUI continua gravando e sincronizando a interface. Um pipeline nosso traduz a lista gravada para a cena do Zephyr. Widgets, layout e texto continuam os do Android.

**O que saiu.** O objetivo anterior era acelerar HWUI e Skia sobre Metal e trocar o descarte do cache de programas da ANGLE por LRU. Os dois aprofundavam peças que vão sair. O cache só volta à pauta se causar falha real.

## Provas que vêm antes

- [ ] Compilar a `libhwui` da mesma versão do Android com uma linha alterada e abrir o Counter. Registrar disco, memória, tempo e divergências. Sem isso, a etapa muda de forma.
- [ ] Mostrar uma WebView como camada separada, sem depender do canvas do HWUI. Ler antes os arquivos do *functor*.

## Implementação

- [ ] Pipeline do Zephyr pela interface `IRenderPipeline`, com as 24 funções.
- [ ] Tradução das 40 operações da lista. Operação sem suporte falha de forma visível no teste, sem recuo silencioso.
- [ ] Propriedades do `RenderNode`: alfa, recorte, sombra, projeção, camadas, desfoque e esticamento.
- [ ] `TextureView`, `PixelCopy`, captura da janela e renderização em `HardwareBuffer`.
- [ ] Shaders do app em AGSL.
- [ ] Transporte da cena com limites e validação no processo gráfico.

## Validação

- [ ] Todas as cenas `canvas` do Graphics Lab, com o Android de referência como esperado.
- [ ] Ganho sobre o HWUI atual com a entrada GLES da AET-216. Sem ganho, a etapa não entra.
- [ ] Apps `Perfect` sem perda, incluindo WebView, TalkBack, lupa e menus.
- [ ] Build da `libhwui` reproduzível, com licença e digest registrados.

**Fora do escopo.** Substituir os tipos do Skia usados pelo Java (951 métodos nativos em 83 classes). Exige decisão própria.

**Reversão.** A `libhwui` original continua disponível, escolhida por sessão.
