# AET-069 — Preparar o Visual Probe em Kotlin

**Estado** — Planejada.

**Dependências** — [AET-031](031-activity-headless.md).

## Entrega

Um APK com Activity Kotlin simples, texto, botão e contador cujo estado é atualizado pelo código do app Android.

## Critérios de conclusão

- [ ] Registrar fonte, build, hash, nível de API e recursos gráficos usados.
- [ ] No Android de referência, registrar o frame inicial, os valores após cliques e a sequência de encerramento.
- [ ] Definir os sinais observáveis para comparação no Mac, incluindo contador e conteúdo do frame gerado pelo app Android.
- [ ] Fixar oráculos portáveis para pixels e fontes, escala, eventos, contador e sequência de fechamento. A imagem e o contador devem vir da Activity Kotlin, com entradas reproduzíveis para comparar futuros backends. [Host Native First](../docs/compatibility/host-native-first.md)

[Visual Probe e demais fixtures](../docs/engineering/aether-probe.md#provas-seguintes)
