# AET-222 — Zephyr Z13: motor 2D próprio

**Estado:** Planejada (etapa 5 da ordem aprovada em 26/12/2026) · **Depende de:** [AET-221](221-zephyr-nucleo-metal.md), [AET-220](220-graphics-lab.md).
**Trilha:** Zephyr (`Z13`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Plano:** [o motor por partes](../docs/architecture/zephyr-motor-proprio.md#5-o-motor-por-partes)

## Objetivo

Desenhar uma cena 2D direto no Metal: formas, caminhos, texto, imagens, gradientes, sombras, desfoque, transparência e recorte. A cena é nossa, sem objetos do Skia. Quem traduz a interface do Android para ela é a [AET-215](215-zephyr-hwui-shaders.md).

## Investigação antes do código

- [ ] Ler no Skia, na versão do Android 15, como o Ganesh agrupa desenhos e escolhe a técnica de cada caminho. Ler o equivalente no Graphite.
- [ ] Conferir as licenças do código de exemplo do Slug e do Vello. Decidir entre reaproveitar, portar ou escrever.
- [ ] Comparar, em teste isolado, as alternativas de cada linha da tabela do plano. Registrar também a que perder.

## Implementação

- [ ] Formato da cena, com ordem, transformações, recorte e camadas.
- [ ] Retângulo, canto arredondado, elipse e linha.
- [ ] Caminhos com curvas, regras de preenchimento e contorno.
- [ ] Texto com letras já posicionadas: atlas, curva direta, cor e emoji.
- [ ] Imagens, malhas, gradientes e modos de mistura.
- [ ] Sombra de elevação, desfoque e filtros de cor.
- [ ] Agrupamento, descarte do que fica coberto e poucos alvos separados.
- [ ] Desenho limitado às áreas alteradas.

## Validação

- [ ] Cada operação do Canvas com cena no [Graphics Lab](220-graphics-lab.md) e tolerância declarada. O Android de referência é o esperado.
- [ ] De 1 a 10.000 elementos, com p50, p95 e p99 por etapa.
- [ ] Negativos: caminho degenerado, valor não finito, textura enorme, recorte vazio, cena acima do orçamento.
- [ ] Nenhuma compilação de shader durante o quadro.

**Reversão.** O motor só recebe cenas de teste até a AET-215.
