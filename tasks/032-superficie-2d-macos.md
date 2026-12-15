# AET-032 — Apresentar uma superfície 2D em janela no Mac

**Estado** — Planejada.  
**Dependências** — [AET-031](031-activity-headless.md), [preparação da AET-069](069-fixture-visual-probe.md#preparação), [AET-119](119-substituicao-seletiva-componentes.md) e [AET-036](036-buffers-compartilhados.md) quando buffers atravessarem processos.

## Entrega

Exibir conteúdo próprio da Activity em uma janela macOS iniciada pela CLI.

## Critérios de conclusão

- [ ] Correlacionar ID do frame, transação aceita, fence concluída e apresentação real pela janela da CLI. Rejeitar quadro sem origem no produtor Android. A confirmação de transação sozinha é insuficiente.
- [ ] Adquirir a superfície sob demanda por geração e consumidor. AppKit apresenta e entrega eventos. A autoridade de configuração, composição e foco continua no Rust.

- [ ] Apresentar a superfície autorizada pela AET-119, sem recriar autoridade de janela no AppKit nem exigir WMS Java na rota nativa.
- [ ] Conferir o conteúdo exibido com a referência e registrar a configuração de superfície e escala.
- [ ] Confirmar propriedade e limpeza de recursos ao fechar a janela.
- [ ] Avaliar apresentação nativa por AppKit e Core Animation, adicionando IOSurface ou Metal quando o contrato de formato, vida útil e sincronização exigir. Comparar os pixels produzidos pelo app, fronteira de buffers, escala e resize. Validar autorização, isolamento e liberação do último frame. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
