# Evidências da AET-227

Leitura de 27/12/2026, sem instalar nada e sem alterar o ZIP. Resultado no [levantamento](../../../docs/research/distribuicoes-gapps.md).

- Fonte: `open_gapps-arm64-11.0-super-20220215.zip`, 1.430.772.069 bytes, SHA-256 `033a49b4dd7b96628e7eae07a961adbe2ceafef28c5bec6f0a854dae63259c70`.
- [open-gapps-apks.tsv](open-gapps-apks.tsv): os 106 APKs, com hash, versão, assinatura, signatário e a resposta de `aether install --preflight` para os 39 que o verificador aceita. O preflight mostra a primeira recusa, não todas.
- [open-gapps-outros.tsv](open-gapps-outros.tsv): os 85 arquivos que não são APK e os 16 fora dos componentes.
- [ler_open_gapps.py](ler_open_gapps.py): programa que passou os APKs pelo `apksigner` e pelo `aapt2` 36.1.0. Recebe a pasta de trabalho e a do build-tools.

O certificado `3257d599…` que o `apksigner` lista em alguns APKs é o do carimbo de origem (*source stamp*), não o do signatário. Foi omitido da tabela.
