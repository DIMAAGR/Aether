# AET-050 — Executar o primeiro APK Flutter próprio em release

**Estado** — Condicional.  
**Dependências** — [AET-025](025-jni-minimo.md), [AET-033](033-entrada-e-foco.md), [AET-130](130-consolidacao-qgk.md), [AET-118](118-android-native-stabilization.md).

## Entrega

Usar como Flutter Probe o APK Android ARM64 em release do Flutter Counter App. Provar o carregamento do engine e a execução do Dart AOT empacotado.

## Critérios de conclusão

- [ ] O APK produz o frame inicial do contador. Um clique altera seu valor e gera outro frame. Fechar a janela encerra a sessão.
- [ ] Registrar ABI, engine, carregamento JNI e comportamento de plugin ou FFI quando a fixture os exigir.

[Referência de escopo](../docs/research/ferramentas-android.md)
