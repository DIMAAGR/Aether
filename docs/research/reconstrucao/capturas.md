# Evidência de tela e comparabilidade

[66 imagens](capturas.tsv) de tasks/evidencias na árvore inicial. Decodificação completa de 60.840.520 pixels, inspeção visual por miniaturas e comparação de quadros de mesma dimensão. Checagem dos limites e CRC de cada bloco PNG e dos delimitadores JPEG. Os originais não mudaram.

Há 42 PNG (41 RGBA, um RGB) e 24 JPEG com subamostragem de cor. Os 42 PNG se distribuem entre 15 com gAMA e cHRM, 17 com iCCP e cICP, nove com sRGB e um com pHYs sem esses marcadores. No conjunto decodificado, 43 imagens inteiramente opacas, 15 com algum ponto transparente e oito com mínimo de alfa 251. O prefixo no inventário é o da sequência RGBA produzida pelo FFmpeg local. Não é o hash dos bytes originais em base.tsv nem uma conversão canônica de perfil de cor para comparação com o Swift.

## Variação no conteúdo

| Par em ordem de uso | Dimensões | Pixels RGBA distintos | Limites inclusivos da diferença em x e y |
|---|---|---:|---|
| 043 · Count 0 → 1 | 1200 × 144 | 1811 | 297–338, 48–116 |
| 043 · Count 1 → 2 | 1200 × 144 | 1443 | 296–340, 48–115 |
| 118 · Counter first → close | 252 × 560 | 151 | 61–72, 257–274 |
| 118 · Hello first → close | 252 × 560 | 0 | Nenhuma |
| 118 · Input first → close | 252 × 560 | 1529 | 1–250, 288–305 |
| 118 · Layout first → close | 252 × 560 | 27102 | 9–242, 40–553 |

O par Hello explica os 65 hashes distintos tanto do arquivo como dos pixels decodificados. Manter as duas posições do roteiro. A repetição do conteúdo não comprova que o produtor entregou quadro novo. Os recortes de 043 mostram a mudança do algarismo. O par Counter de 118 mostra zero e três. São geometrias diferentes e nenhum dos pares mede tempo de resposta. A lista de Layout mostra rolagem no fechamento e alturas diferentes nas três imagens de largura 1200. Uma comparação por redimensionamento global poderia confundir corte com relayout.

## O que cada família permite concluir

- Em 161, quinze imagens iniciais e nove de etapa2 documentam a evolução do Studio. A primeira tela de testes está vazia. O segundo painel de benchmarks identifica dados sintéticos no nome. As telas de erro, atividade e prontidão representam estados a distinguir ao projetar a instrumentação. Nenhum número foi transferido para a baseline.
- Em 172, converter-drawer-back junta duas vistas e sweepy-flag-resize três. As dimensões dessas montagens não definem a janela de referência. A calculadora escura tem contraste visual baixo. Verificar os pixels do renderizador antes de atribuir o efeito ao tema.
- Em 182, clockyou-alarm-allowed mostra o pedido seguinte, de notificações, como descreve a [tarefa de Settings](../../../tasks/182-configuracoes-android.md). A mudança de tela sozinha não confere a política efetiva. O par de temas de fotos documenta aparência. A confirmação de limpeza não comprova remoção nem persistência posterior.
- As telas de autodiagnóstico de 187 mostram verificações positivas e permissões desmarcadas. Em 192, BODY está visível e a entrega do extra depende do registro de intenção. As duas páginas de 226 mostram formulários em idiomas e superfícies diferentes. Não houve envio de conta ou autenticação nesta análise.

Em 28/12/2026, a tentativa 145815.OQ19FsT6 ficou sem exit.txt quando o sistema recusou escrita. Descartada como prova, preservada em disco. Após a verificação 145916.gf30lVU7, separei decodificação e visualização com uma thread por filtro. 145936.nlGYvjcd cobre todas as imagens, 145953.ukdQg7QU as miniaturas privadas e 150204.6AbxkbMb a classificação. Para reprodução, usar a ordem de base.tsv, decodificar o primeiro e único quadro de cada arquivo em rgba sem escala, comparar grupos de quatro bytes e calcular as coordenadas pelo índice e largura. As miniaturas foram usadas apenas para identificar conteúdo e composição.
