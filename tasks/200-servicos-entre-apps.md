# AET-200 — Serviços e provedores entre apps instalados

**Marco:** M07.5 · **Estado:** Planejada · **Depende de:** AET-187 · **Relacionada:** AET-144 (M11)

**Origem.** [Levantamento do ecossistema Google](../docs/research/ecossistema-google.md). Vale para qualquer app, não só para os do Google.

## Problema

O QuickCore só conhece os serviços do próprio app, no próprio processo. `bindService` para outro pacote responde que o serviço não existe. Serviço em outro processo do mesmo app também.

## Critérios de aceite

Com dois apps próprios de teste, assinados com chaves diferentes:

- [ ] O consumidor vê o outro pacote somente conforme `<queries>` e recebe a assinatura verdadeira dele.
- [ ] `bindService` inicia o provedor uma vez para dois consumidores e entrega o Binder a cada um.
- [ ] Serviço não exportado, permissão ausente e assinatura diferente são recusados como no Android 15 de referência.
- [ ] Um consumidor que sai ou cancela não afeta o outro. O provedor encerra após o último.
- [ ] A morte do provedor chega como `onServiceDisconnected`, e a nova ligação funciona.
- [ ] `ContentProvider` exportado de outro app responde, com concessão de URI revogável.
- [ ] Serviço declarado em outro processo do mesmo app funciona.
- [ ] Dados, permissões e armazenamento continuam separados, com controles negativos.
- [ ] App que não usa o recurso abre sem processo nem custo adicional, medido antes e depois.
- [ ] Settings e CLI mostram os apps em execução a pedido de outro.
- [ ] Casos na suíte diferencial e M00 no encerramento do lote.

## Risco

Um provedor compartilhado amplia o que um app alcança no Mac. Cada concessão vale para um consumidor e termina com ele. Risco [R22](../docs/research/registro.md).
