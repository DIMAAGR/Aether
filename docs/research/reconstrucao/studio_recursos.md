# AET-241 · Recursos do Studio

Fase 1, fontes em e4ef3cea sem alteração em interfaces/studio até 98329ff1. O complemento cobre 53 caminhos após os 39 de studio.tsv no diretório. As referências abreviadas do TSV indicam módulos Rust de src e src/pages. No índice local houve pesquisa por caminho nas 92 fontes, com 43 entradas textuais elegíveis e 49 SVG, fontes e imagens fora do índice. A conferência de completude usou arquivos originais e processamento estrutural local com Context Mode. Nenhum aplicativo, build ou teste foi iniciado.

## Ícones durante o uso

src/assets.rs:7–76 inclui os quarenta SVG e a marca no binário. load empresta os bytes por igualdade de nome, com tratamento próprio para a marca. list percorre somente os SVG por prefixo. ui.rs:51–56 compõe o caminho. A consulta linear nesse catálogo pequeno não demonstra gargalo. collect.rs:107–126 liga 17 páginas à barra em studio.rs:1013 e à paleta em overlay.rs:84. Os demais consumidores incluem controles de grade, expansão e estado. Por exemplo, pause em logs.rs:195–196 alterna o desenho da vista congelada com play. O ícone não determina o estado do processo observado.

Os 40 documentos XML somam 26.951 bytes e contêm 40 traçados distintos, cada um com um path, viewBox quadrado e comentário de atribuição Font Awesome Free 6.7.2. Origens negativas centralizam alguns desenhos. Por exemplo, diagram-project e terminal usam 576 × 576 com y inicial −32. Em futura comparação visual manter largura, origem, cor contextual e orientação em escala normal e Retina.

Em 36 nomes foi localizado consumo visual. circle, download, file-lines e github constam da macro sem chamada de desenho identificada. O literal github em settings.rs:198 e prefs.rs:79,95 identifica preferência. Também copy em logs.rs:497 identifica um botão textual, mas releases.rs:471 efetivamente desenha o SVG. Verificar enumeração, referências indiretas e consumidores externos antes de qualquer retirada. Os quatro candidatos somam 3.401 bytes de fontes, valor que não estima redução do executável.


## Tipografia e atribuição

Em main.rs:195–203 a preferência de suavização precede a construção da aplicação e o registro das seis faces. capture.rs:61–66 compartilha Assets e fonts. Em assets.rs:78–121 uma preferência existente prevalece e a falha de add_fonts é descartada. A leitura da fonte e o sucesso de uma captura não garantem que GPUI tenha usado a família pedida. theme.rs:9–10 nomeia as famílias. studio.rs:1289 fornece a padrão e ui.rs:61 seleciona a monoespaçada. tasks.rs:526 combina explicitamente mono e SEMIBOLD. Para Medium monoespaçada verificar a face resolvida após herança. Comparar métricas, acentos, símbolos de atalhos e truncamento com e sem substituição de fonte.

As seis faces totalizam 1.206.432 bytes. Leitura do diretório, das [somas de tabelas OpenType](https://learn.microsoft.com/en-us/typography/opentype/spec/otff#calculating-checksums), do ajuste global e dos campos name, OS/2 e maxp identificou Geist 1.900 com 18 tabelas e 975 glifos por face e JetBrains Mono 2.304 com 17 e 1.743. Ambas oferecem pesos 400, 500 e 600. Os nomes tipográficos das variantes 500 e 600 agrupam os estilos mesmo quando o nome legado inclui o peso. A conferência estrutural não atesta origem upstream de cada arquivo.

Os dois avisos [OFL 1.1](https://openfontlicense.org/open-font-license-official-text/) têm titulares distintos. A [licença Font Awesome Free](https://fontawesome.com/license/free) separa ícones SVG sob CC BY 4.0 de fontes e código. THIRD_PARTY_NOTICES.md:38–56 registra o ajuste de viewBox e a pendência de avisos das dependências em AET-167. settings.rs:276–280 resume as famílias e ícones. bundle.sh:19–22 inclui avisos gerais e copia os três textos com prefixo do diretório. A ausência de uma correspondência no glob pode passar pela condição de arquivo. Conferir presença e legibilidade no pacote final em vez de inferir pelo resumo da UI.

## Marcas e composição do pacote

mark.png é RGBA de oito bits por canal, 56 × 59, com sRGB. studio.rs:1070 pede 28 × 29 e pages/mod.rs:234 pede 64 × 67. Na segunda chamada a altura já excede a origem em escala unitária. Conferir nitidez e proporção separadamente da identidade do Finder. bundle/icon.png é RGBA 1254 × 1254. bundle/icon.swift:1–51 aceita uma imagem por argumento, encontra a região com alfa acima de 0,5 e ajusta a placa a 824 de 1024. O comentário exemplifica essa conversão manual. Não há chamada desse script em bundle.sh.

No ICNS o tamanho declarado coincide com o arquivo. Há dez representações e uma entrada info em plist binário. As duas ARGB compactadas expandem a 16 e 32 px. As oito PNG abrangem 32, 64, 128, 256, 512 e 1024 px. ic13/ic08 e ic14/ic09 têm conteúdo idêntico em escalas de destino diferentes. Preservar as chaves por escala. A inspeção conferiu limites, CRC dos blocos PNG e descompressão dos dados, sem estabelecer se a arte de origem gerou o ICNS versionado.

O [CFBundleIconFile](https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundleiconfile) inicial aponta a icon. bundle.sh:18–26 copia o ICNS antes de invocar interfaces/compile-icon.sh:1–29 com assets/icons/AetherStudio.icon. Sem actool ou com Xcode anterior a 26 o caminho previsto redesenha o ICNS. Com actool há Assets.car, CFBundleIconName e substituição do ICNS somente se vier arquivo correspondente. A ausência desse arquivo mantém o ICNS inicialmente copiado. Comparar as duas rotas e a reserva em sistemas antigos antes de descartar qualquer arte. O ICNS inicial segue obrigatório enquanto o cp for incondicional.

## Resolução de dependências

O Cargo.lock do Studio tem formato 4 e 6.500 linhas. A leitura TOML integral encontrou 630 entradas alcançáveis da raiz por 1.815 referências de dependência, 628 com fonte e checksum e duas locais. Há 47 nomes com várias versões, inclusive objc2-app-kit 0.2.2 e 0.3.2. GPUI e plataformas estão em 0.3.0, resvg e usvg em 0.49.0, png em 0.18.1. O fecho inclui plataformas e desenvolvimento. A contagem não mede o que é ligado no macOS. bundle.sh:9 exige [Cargo --locked](https://doc.rust-lang.org/cargo/commands/cargo-build.html#manifest-options). Preservar a resolução do Studio e cruzar por alvo e recursos habilitados antes de atribuir custo, avisos ou duplicação ao produto final.
