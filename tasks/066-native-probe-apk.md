# AET-066 — Extrair e executar o Native Probe a partir de um APK

**Estado** — Planejada.

**Dependências** — [AET-065](065-native-probe-42.md) e [AET-020](020-inventario-apk.md).

## Entrega

Um APK controlado que inclua o mesmo ELF já demonstrado de forma isolada, em `lib/arm64-v8a/libprobe.so`, e uma forma pela CLI de executar o símbolo nativo extraído.

## Critérios de conclusão

- [ ] Registrar o build do APK, seu manifesto, ABI e hash da biblioteca incluída. Validar entradas e limites de leitura no caminho de extração.
- [ ] Verificar que o ELF extraído tem o mesmo hash do artefato de referência e usar o runner ELF da prova isolada para obter `42`.
- [ ] Registrar a etapa atingida em caso de ZIP inválido, biblioteca ausente ou ELF rejeitado. A evidência do caso válido identifica execução da biblioteca, com lifecycle e DEX fora do recorte desta prova.

[Native Probe](../docs/engineering/aether-probe.md#native-probe)
