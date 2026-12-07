# AET-027 — Preparar o primeiro APK de Activity

**Estado** — Concluída em 7 dez. 2026.

**Dependências** — [AET-020](020-inventario-apk.md).

## Entrega

Criar o Activity Probe, um APK Android mínimo que registra Application, Context, Intent e callbacks da Activity.

## Critérios de conclusão

- [x] Fixar nível de API, hash, comportamento esperado e sequência mínima de eventos.
- [x] Registrar no Android a ordem observável de inicialização e encerramento e as dependências usadas. Conteúdo interativo pertence ao [Visual Probe](069-fixture-visual-probe.md).

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

## Referência funcional

O Activity Probe usa SDK 35 para compilação, mínimo e alvo. O APK reproduzível sem assinatura tem SHA-256 `cb669a1bbbe7d8b9d90abe5591e6dc56d387cf95c09b7081e7c65fda44c871d3`. O pacote instalado nesta execução foi assinado com uma chave de teste descartável, validado pelo `apksigner` e teve SHA-256 `3a0f96faf32169d8efa0efa029499f75d23010a327123d15ee023440686b8a89`. O pacote foi removido após a prova.

O Android 15 de referência em ARM64 e com páginas de 16 KiB resolveu o pacote e a Activity do manifesto pela chamada explícita via `am start -W`. A aplicação leu o recurso `activity-probe-v1` e observou `Build.VERSION.SDK_INT=35`. A Activity recebeu ação, URI e extra, confirmou que seu contexto de aplicação era a própria instância de `ProbeApplication` e agendou `finish()` no looper principal. A ordem registrada foi Application, Create, Start, Resume, Pause, Stop, Destroy. `isFinishing()` era verdadeiro no último evento.

A capacidade do Aether para esse ciclo permanece pendente da AET-031. A AET-028 recebe a sequência de referência e o inventário inicial. [Build e prova](../tests/differential/activity-probe.sh) · [Oráculo](../tests/fixtures/activity-probe/events.expected) · [Logs](evidencias/027-activity.tsv)

O APK e o log de referência também servem como oráculo independente da plataforma para avaliar o reuso de processo, recursos, entrega de Intent e encerramento no M05. O recorte verificado continua sendo o da execução no Android. [Host Native First](../docs/compatibility/host-native-first.md)
