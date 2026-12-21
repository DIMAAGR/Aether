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

## Segunda etapa · plano de 20/12/2026

- [x] S1. Sessões, regimes e ausência de medida iguais aos do Studio.
- [x] S2. Aba Runtime com serviços publicados e usados e com processos vivos sem diário.
- [x] S3. Aba Performance com resultados do `--bench` e quadros da sessão.
- [x] S4. Aba Tasks com subtarefas parciais e com implementação, validação e aceite separados.
- [x] S5. Falhas por causa em Logs.
- [x] S6. Terminal de 40 a 200 colunas, modos compacto, inline e textual, e PTY.

### Resultado de 21/12/2026

- Performance mostra as aberturas medidas por regime, com amostras recusadas fora da estatística. Runtime mostra serviços usados, não usados e procurados sem oferta. Tasks separa Implementação, Validação e Aceite e marca o que falta em cada subtarefa parcial.
- Em Logs, `g` agrupa as falhas por causa, `l` abre o log de origem e Esc volta.
- Runtime mostra também o heap e as coletas que o ART registrou por processo. `--run` aceita o código do lote ou o nome inteiro da pasta.
- 16 + 27 testes e Clippy sem avisos depois da fusão com o build 95. O ensaio em PTY passou nos modos normal, compacto e inline, no encerramento do terminal e na atualização ao vivo. `terminal_test.py --cli` escolhe o painel do worktree, porque `aether dashboard` abre o do checkout que compilou a CLI.
- M00 pendente do encerramento.
