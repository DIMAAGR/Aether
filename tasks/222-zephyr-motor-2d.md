# AET-222 — Zephyr Z13: motor 2D próprio

**Estado:** Planejada, com investigação e plano escritos em 26/12/2026. Protótipo não iniciado (etapa 5 da ordem aprovada em 26/12/2026) · **Depende de:** [AET-221](221-zephyr-nucleo-metal.md), [AET-220](220-graphics-lab.md).
**Trilha:** Zephyr (`Z13`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Plano:** [o motor por partes](../docs/architecture/zephyr-motor-proprio.md#5-o-motor-por-partes) · **Estudo:** [motor 2D](../docs/research/motor-2d.md)

## Objetivo

Desenhar uma cena 2D direto no Metal: formas, caminhos, texto, imagens, gradientes, sombras, desfoque, transparência e recorte. A cena é nossa, sem objetos do Skia. Quem traduz a interface do Android para ela é a [AET-215](215-zephyr-hwui-shaders.md).

## Investigação antes do código

- [ ] Ler no Skia, na versão do Android 15, como o Ganesh agrupa desenhos e escolhe a técnica de cada caminho. Ler o equivalente no Graphite.
- [ ] Conferir as licenças do código de exemplo do Slug e do Vello. Decidir entre reaproveitar, portar ou escrever.
- [ ] Comparar, em teste isolado, as alternativas de cada linha da tabela do plano. Registrar também a que perder.

**Lido em 26/12/2026.** Ganesh e Graphite na etiqueta `android-15.0.0_r1`, e as licenças do Slug e do Vello. O resultado está no [estudo](../docs/research/motor-2d.md#22-como-o-skia-do-android-escolhe-a-técnica). As caixas seguem abertas até a conferência e até a decisão sobre a dependência. A comparação em teste isolado não começou.

## Proposta

Ainda não é decisão. A F1 pode derrubá-la.

- **Formas simples:** cobertura calculada no pixel.
- **Caminhos:** cobertura calculada na CPU, em faixas esparsas, no mesmo passe.
- **Texto:** máscaras em atlas. Acima de 256 px, como caminho.
- **Sem MSAA.** O HWUI em GLES também não usa na tela.
- **Aberto:** pintura final por desenho ou por computação. A reserva de memória do driver pode decidir.

[Alternativas e fontes](../docs/research/motor-2d.md#3-comparação-das-técnicas) · [O que derruba a proposta](../docs/research/motor-2d.md#34-o-que-derruba-a-recomendação)

## Fatias

| Ordem | Fatia | Depende de | Horas de agente |
| --- | --- | --- | ---: |
| F0 | Juízes: cenas do laboratório, imagem inteira, área exata, contagem de operações | [AET-220](220-graphics-lab.md), emulador livre | 2 a 5 |
| F1 | [Primeira prova](../docs/research/motor-2d.md#4-primeira-prova): seis cenas, três caminhos | F0, Mac livre | 4 a 9 |
| F2 | Cena, validação e formas simples | F1 | 3 a 6 |
| F3 | Caminhos | F2 | 4 a 10 |
| F4 | Imagens, nine patch e malhas | F2 | 3 a 6 |
| F5 | Texto | F3, F4 | 4 a 10 |
| F6 | Recorte, camadas, mistura e filtros | F3, F4 | 4 a 9 |
| F7 | Sombra, desfoque e efeitos do HWUI | F6 | 4 a 9 |
| F8 | Agrupamento, áreas alteradas, orçamento e escala | F5, F7 | 3 a 7 |

A soma é de 31 a 71 horas, sem a espera pelo Mac livre. A [base é fraca](../docs/research/motor-2d.md#6-esforço) e será refeita depois da F1. Riscos, volta atrás, negativos e arquivos estão em [fatias de entrega](../docs/research/motor-2d.md#5-fatias-de-entrega).

**Primeiro passo.** F0. Nenhum código do motor antes de a F1 ter uma decisão escrita.

**Decisões do mantenedor.** Baixar a `vello_common` para o protótipo. Aceitar que as letras venham prontas do convidado. [Lista completa](../docs/research/motor-2d.md#7-questões-abertas).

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

- [ ] Avaliar a exposição no [Aether Settings](182-configuracoes-android.md).
- [ ] [Baseline do M00](../docs/engineering/baseline-m00.md) verificada no fechamento.

**Fora do escopo.** AGSL, `Mesh` do app e WebView, que ficam na [AET-215](215-zephyr-hwui-shaders.md). Remover o Skia exige ADR própria e aprovação do mantenedor.

**Reversão.** O motor só recebe cenas de teste até a AET-215. A feature proposta, `zephyr-2d`, fica desligada por padrão.
