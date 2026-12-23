# AET-045 — Ampliar o conjunto de APKs de referência

**Estado** — Concluída em 23/12/2026, com a Storage Probe.
**Dependências** — [AET-033](033-entrada-e-foco.md), [AET-041](041-conformance-upstream.md).

## Entrega

Escolher um novo APK controlado por vez a partir dos contratos ainda sem evidência.

## Critérios de conclusão

- [x] Registrar versão, ABI, dependências e o fluxo verificado e comparar com Android.
- [x] Atualizar a matriz com capacidades e limitações observadas nesse caso.

[Referência de escopo](../docs/engineering/validacao.md)

## APK escolhido: Storage Probe

O contrato sem evidência era o armazenamento compartilhado, pedido por Markor, Gallery e File Manager. O [código](../tests/fixtures/storage-probe/src/org/example/storage/StorageProbe.java) e o [build](../tests/fixtures/storage-probe/build.sh) são nossos.

| Campo | Valor |
| --- | --- |
| Pacote e versão | `org.example.storage` 1.0 (1), SDK mínimo e alvo 35 |
| APK antes da assinatura | SHA-256 `7b294ec5b8494104ac8674d524bb12c3e2493a7049e213ac332f8ee7c5c1d85e` |
| ABI | Só DEX, sem código nativo |
| Dependências | Framework público do Android 15. Build Tools 36.1.0 e `javac --release 11` |
| Permissão | `MANAGE_EXTERNAL_STORAGE` |
| Fluxo | Uma linha por contrato, escrita antes da primeira janela, com e sem o acesso a todos os arquivos |

**Comparação com o Android 15.** Com o acesso, 54 linhas iguais e 5 diferentes. Sem o acesso, 42 e 17. As respostas dos dois sistemas estão em [evidencias/188](evidencias/188/), e cada diferença está explicada na [AET-188](188-armazenamento-compartilhado.md#storage-probe-no-android-e-no-aether).

**Fora desta prova.** Provedor de mídia, telas dos apps reais e um segundo volume. Outro contrato sem evidência abre uma tarefa própria.
