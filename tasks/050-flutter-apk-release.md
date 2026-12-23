# AET-050 — Executar o primeiro APK Flutter próprio em release

**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).  
**Dependências** — [AET-025](025-jni-minimo.md), [AET-033](033-entrada-e-foco.md), [AET-130](130-consolidacao-qgk.md), [AET-118](118-android-native-stabilization.md).

## Entrega

Usar como Flutter Probe o APK Android ARM64 em release do Flutter Counter App. Provar o carregamento do engine e a execução do Dart AOT empacotado.

## Critérios de conclusão

- [x] O APK produz o frame inicial do contador. Um clique altera seu valor e gera outro frame. Fechar a janela encerra a sessão.
- [x] Registrar ABI, engine, carregamento JNI e comportamento de plugin ou FFI quando a fixture os exigir.

## Fixture

[flutter-counter](../tests/fixtures/flutter-counter): contador em Dart, sem plugins. [build.sh](../tests/fixtures/flutter-counter/build.sh) monta o APK sem Gradle, com o Flutter 3.47.9 já instalado e as bibliotecas de [deps.lock](../tests/fixtures/flutter-counter/deps.lock) (5,3 MB, Google Maven e Maven Central, conferidas por SHA-256, guardadas em `essentials/flutter`). O APK sem assinatura se repete byte a byte.

| Item | Valor |
| --- | --- |
| ABI | `arm64-v8a`, bibliotecas sem compressão e alinhadas a 16 KiB |
| Engine | `libflutter.so` do Flutter 3.47.9, revisão `89c39edf`, 11,8 MB sem símbolos |
| Dart | AOT em `libapp.so`, 3,2 MB |
| Gráficos | Impeller sobre OpenGL ES, porque não há Vulkan |
| JNI | Carregamento do engine pela `FlutterActivity`. Sem FFI e sem plugin |

## Resultado

[flutter_campaign.py](../tests/differential/flutter_campaign.py), lote `20261222-200207-1db59e20f3`, run-20261222-170207.3hWef4CG.

| Caso | Observado |
| --- | --- |
| `counter` | Quadro inicial, dois cliques contados pelo Dart (1 e 2), três imagens diferentes, fundo certo em cada uma. Fecha com 0 e reabre do zero com a mesma imagem |
| `shape` | 1080×1400 e volta a 1080×2400, com o contador mantido e a imagem igual à de antes |

**Defeito do Aether encontrado e corrigido.** Depois de redimensionar, o número grande saía invertido. O primeiro quadro de cada superfície nova perdia a limpeza do estêncil, que o Impeller usa para preencher formas. O provedor agora limpa profundidade e estêncil antes do primeiro comando do app, sem mudar o estado dele. O [teste sem Android](../tests/differential/host/gles_stream.c) falha com o provedor anterior nas seis superfícies e passa com o novo.

**Limites.** O shader de textura externa (`samplerExternalOES`) não compila e deixa dois erros de validação no log. Só afeta vídeo, câmera e outras texturas externas. Não houve comparação com um Android de referência.

[Referência de escopo](../docs/research/ferramentas-android.md)
