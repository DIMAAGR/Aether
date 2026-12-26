# AET-224 — Zephyr Z15: ponto mais alto de integração por tecnologia

**Estado:** Em andamento, em investigação · **Depende de:** [AET-219](219-zephyr-benchmarks.md).
**Trilha:** Zephyr (`Z15`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Estudo:** [as outras tecnologias](../docs/research/zephyr-por-tecnologia.md#7-as-outras-tecnologias)

## Objetivo

Para cada tecnologia gráfica, demonstrar o ponto mais alto em que o Zephyr pode assumir o desenho com o APK intacto. GLES e Vulkan ficam como compatibilidade. O Flutter tem frente própria, a [AET-223](223-zephyr-flutter.md).

## Para cada tecnologia

1. Mapear o contrato mais alto e quem é o dono dele: sistema ou APK.
2. Medir quanto ele muda entre versões.
3. Provar o encaixe com fixture própria, incluindo os casos que devem falhar.
4. Estimar o teto do ganho antes de escrever o adaptador.
5. Registrar a escolha e o que fica em GLES ou Vulkan.

## Ordem

- [ ] Vídeo do Android: buffer do decodificador direto no compositor ([AET-213](213-zephyr-compositor.md)).
- [ ] Interface do Android ([AET-215](215-zephyr-hwui-shaders.md)).
- [ ] WebView: provedor do sistema e camada própria, fora do HWUI.
- [ ] VLC: caminho do vídeo até a superfície.
- [ ] Unity: existe contrato acima de Vulkan?
- [ ] MapLibre e Rive.

## Aceite

- [ ] Uma linha por tecnologia com ponto escolhido, prova, custo por versão e caminho de compatibilidade.
- [ ] Nenhum limite declarado sem demonstração.
- [ ] Interface comum de adaptadores só depois de dois adaptadores reais.
