# AET-162 — Evoluir a TUI sobre o modelo compartilhado

**Em andamento** · Interfaces administrativas · Depende de AET-160 · Continua a [AET-131](131-dashboard.md) e preserva a [AET-147](147-painel.md)

## Critérios de aceite

- Sete abas, com Runtime e QGK. Tests, Apps, Performance, Tasks e Logs com agrupamento, filtros e detalhes legíveis.
- Paleta de comandos, ajuda, rodapé conforme o contexto e painéis que se adaptam de 42 a mais de 160 colunas.
- Laço por eventos de teclado, sinais e arquivos. Sem timer em aba parada.
- Abrir aplicativo somente após confirmação.
- Saída textual, modo inline, modo compacto e restauração do terminal preservados.

## Uso

Teclas 1 a 7 trocam de aba. Ctrl+P abre a paleta. g muda o agrupamento em Tests e Tasks. x pede a abertura do aplicativo selecionado em Apps. Na aba Runtime, Enter mostra os gates e os processos da sessão. As demais teclas da [AET-131](131-dashboard.md#uso-no-checkout) continuam iguais.
