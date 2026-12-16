# Redimensionamento de Layout · 16/12/2026

[Quadrado](layout-1200x1200.png) · [Paisagem](layout-1200x750.png) · [Retorno](layout-1200x2667.png) · [Métricas](layout-resize.json) · [Decisão](../../../docs/decisions/decisoes.md#adr-074--redimensionamento-da-janela-e-cota-gráfica-por-concessão)

No Mac M3 de 8 GB, macOS 27.0, Rust 1.100.1 e SDK 35, o APK [assinado](../../../tests/fixtures/visual-probes/signed.lock) continua usando a Activity original. O DEX do adaptador visual foi recompilado com javac 25 e d8 36.1.0. A compilação e a carga conferem seu novo SHA-256. O servidor e o instalador conservaram os hashes anteriores. Reproduzir com `sh tests/fixtures/framework-probe/build-direct.sh visual` e `target/release/aether test visual m06-layout-5a03477127` no laboratório provisionado.

## Sequência e conteúdo

O lote b3f8785748 (081820.eX5xoPcy) agendou 21 tamanhos de conteúdo AppKit com intervalo nominal de 50 ms. Houve 15 apresentações com novo tamanho antes do fim da sequência, 64 quadros principais confirmados no total e uma tentativa descartada. Foram recolhidos 44 de 44 filhos, sem retirada forçada. As imagens acima vêm dos drawables confirmados. A leitura do título e das linhas exige que o conteúdo caiba de forma diferente em cada superfície. O controle volta a 13 linhas no retrato antes de enviar o arraste. O título permanece, a primeira linha visível avança e a lista alcança linhas que não estavam à vista.

A janela começa em 300 × 667 pontos. O teste passa por 480 × 480 e 720 × 450 e retorna a 252 × 560. A resolução do Canvas depende do aspecto e fica dentro de 1200 × 2667, com arredondamento para a escala Android de 0,9. A janela aceita maximização e tela cheia pelo AppKit. A bateria usou mudanças programáticas de tamanho, sem arraste físico da borda ou transição de Spaces. Não mede fluidez em 60/120 Hz. Não há troca global de densidade ou de orientação do dispositivo. O perfil não cobre múltiplas janelas Android pertencentes à mesma Activity ou proporções extremas fora dos limites de 240 pixels mínimos por eixo.

## Falhas que orientaram a correção

- 966ab0d745 perdeu uma referência em cache ao voltar ao retrato. 8909c12bb3 recusou a substituição de uma alocação. A fila reconhece o layout de cada ID no escopo do produtor e processa a transação de descarte da [SurfaceComposerClient do Android 15](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/SurfaceComposerClient.cpp). Mantém até três quadros pendentes e até três conjuntos recentes de dimensões com três entradas cada, todos sujeitos ao orçamento.
- 1d336a6baa registrou a recusa de alocação pelo limite cumulativo com retorno -12. A retirada da imagem do cache não libera sozinha a cota. No lote b3f8785748 o alocador observou 26 liberações durante novas aquisições.
- 98ca2a56eb passou nos três formatos e na rolagem. A ampliação do teste para tamanhos consecutivos reproduz a diferença entre esperar a última mudança e processar a janela durante o gesto.

O lote 26a0e14aab aprovou Input, Hello, Counter e Layout. Na repetição foram 16 apresentações durante a sequência de tamanhos. A bateria d3b102318b passou em 23/23 com Clippy, sandbox e M00 (397 testes Rust). Coleta via evidence-run com restauração do umask do chamador. O auxiliar Regression executou os lotes sem mudança de permissões do Mac.
