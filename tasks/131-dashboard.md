# AET-131 — Dashboard de engenharia em Rust

**Estado** — Em andamento. Ferramenta de desenvolvimento independente do M06.

## Critérios de aceite

- Seis abas adaptativas com dados verificáveis, histórico, filtros e comandos explícitos.
- Journal incremental, logs limitados, restauração em terminal, reconexão sem controlar a sessão observada.
- Sem enfraquecer admissão, supervisão, dependências ou isolamento.
- Medir impacto em repouso e no benchmark. Validar integração, Clippy e M00.

## Uso no checkout

```sh
cargo build --release --locked --features keystore
cargo build --release --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target
./target/release/aether dashboard
./target/release/aether dashboard --inline --tab Tests
./target/release/aether dashboard --compact --run 26a0e14aab --tab Apps
./target/release/aether task start AET-131 --agent local
./target/release/aether task progress AET-131 --agent local --stage validation --message "PTY"
./target/release/aether task finish AET-131 --agent local
```

O crate separado usa Rust 1.89+, Ratatui 0.29 e Crossterm 0.28. Nenhuma dependência da TUI entra no APK ou no runtime. A CLI localiza o executável release no checkout. Sem TTY a saída é textual e termina após uma leitura. No terminal do VS Code, usar 1–6 para Overview, Tests, Apps, Performance, Tasks e Logs. Tab alterna painéis. Abaixo de 100 colunas ou em modo compacto há um painel por vez. Abaixo de 42 colunas usar números para mudar de aba. O modo inline preserva o histórico do terminal e usa teclado. O modo normal suporta clique e roda. Ctrl+P abre os atalhos e ? a ajuda. Esc volta e q sai.

- O painel acompanha novos lotes pela criação do diário e preserva a aba. A conclusão tardia de uma execução antiga mantém o lote novo em tela. h busca lotes e Enter fixa o escolhido, assim como --run. Use a para retomar o acompanhamento automático. A troca aguarda o fim da edição ou do diálogo aberto. [Retenção e seleção](../tests/differential/README.md). Use / para pesquisar e f para alternar estados ou níveis. Espaço alterna grupo ou acompanhamento de log. + e - controlam todos os grupos.
- Em Tests use b para detalhes e série local, l para índice, [ e ] para stderr e stdout do caso. L mostra o feed. o abre arquivo, c tenta localizar o script, y copia texto e p copia caminho. Em Apps use d para o mapa de pixels diferentes entre first e close de uma sessão com geometria compatível. A diferença por região é contagem absoluta e não indica falha sozinha.
- r e R enviam caso ou falhas após confirmação. O adaptador Python valida a seleção no plano, preserva a cadeia de dependências e separa a sessão do terminal. Repetições visuais usam somente volumes das quatro fixtures reconhecidas pelo executor. AET-062 continua bloqueando terceiros. Não repetir cenários que ainda usam os mesmos volumes. Não há coordenação global entre execuções iniciadas separadamente, pausa, sinalização de PID ou cancelamento externo. O supervisor continua responsável pelo encerramento.
- O journal local target/dashboard/tasks.jsonl registra UTC Unix, agente, etapa e mensagem. A última publicação expira após 300 s para fins de presença. finish encerra a publicação do agente. O quadro continua sendo a fonte de aceite. O painel lê MARCOS.md e tasks/README.md ao abrir.
- Até 96 lotes no seletor, 32 para séries, 16 resultados por caso, 512 mensagens por log e 256 eventos no feed. Janela inicial de log de 256 KiB. Histórico e arquivos brutos permanecem no disco. Eventos parciais aguardam nova linha. A ausência de exit fica explícita. Os limites podem ocultar registros antigos. O painel usa consulta de metadados a cada 350 ms no lote aberto ou 1 s no encerrado, telemetria a cada 5 ou 15 s e desenho incremental.
- Performance usa [guarded](evidencias/130-lab/m05-guarded.jsonl) em ordem de registro e summary.json por volume. A base é a primeira amostra da série local. Não inferir causalidade, mesma revisão ou regressão comprovada de uma variação. O tempo de caso inclui o executor. Primeiro quadro observado não mede input ou VSync. Sem série confiável, GPU, pressão, FPS, latência de entrada, warm, IPC, ART, syscalls e I/O ficam ausentes. A visão de Logs exibe texto e permite navegar stack traces, sem correlação automática por trace ID. O painel não possui ainda todas as visualizações especializadas dos modelos.

## Evidência de 16/12/2026

Mac M3, 8 GB, macOS 27.0. Release, Counter assinado, lote 26a0e14aab. Evidence-run local 083430.H8w8fPZY. [Ensaio PTY](../tests/support/dashboard/terminal_test.py) com 146×36, três modos, q e SIGTERM. Footprint inicial de 5376 KiB em vmmap. CPU acumulada de 0,07 para 0,11 s em cerca de 16 s, aproximadamente 0,25% de um núcleo. Primeira saída em 879,5 / 346,6 / 133,9 ms e 152,3 ms na repetição normal. Medianas do comando inspect 14,07 ms com painel fechado (5 antes e 5 depois) e 15,27 ms aberto (10), diferença de +1,20 ms. Dispersão de 10,74–21,21 e 13,37–55,08 ms. Não extrapolar para inicialização gráfica. Faltam ensaio prolongado e repetição contrabalanceada.

Rust 4/4 incluindo seis abas em sete dimensões, Clippy e formatação. Controles Python 3/3. Lote 4a314a81b2 executou somente panel e runner, 2/2, com IDs 12 e 13. A validação por pseudoterminal não cobre todos os emuladores de terminal nem atalhos físicos do VS Code.

Regressão integrada 4eae237a12, local e baseline 20/20. M00 com 397 testes Rust aprovados. AET-131 permanece aberta para as lacunas registradas.

### Visibilidade por critério · 16/12/2026

Em Tasks, filtrar com / e o ID, confirmar com Enter e abrir os detalhes com Tab. A lista da tarefa selecionada usa as caixas Markdown do arquivo canônico. ✓ identifica uma evidência registrada, ○ um item pendente. O estado de encerramento vem do quadro e exige as regressões. O painel observa o quadro e o arquivo selecionado enquanto a aba está ativa. O diário mostra a etapa e a mensagem mais recentes. Ao navegar no histórico de testes, a retoma o acompanhamento automático.

Validação em terminal local com AET-036, leitura de 2/2 e saída por q em 123854.sNkIzznK. O primeiro controle de saída não drenava o PTY. Corrigida a leitura no controle. Sete testes Rust de Dashboard em 123812.5F1s9Ozf e Clippy com avisos fatais em 123819.gpOAmhXG. A leitura do journal também confirmou troca para 9a45c93418 em um painel que já estava aberto.

Ao digitar um ID completo na aba Tasks, a busca seleciona a própria tarefa. Corrigido o caso em que AET-032 aparecia antes de AET-036 por mencionar essa dependência. Busca por texto continua disponível. Verificação final em 130110.zS4jNoRq com AET-036 concluída, 2/2. Oito testes unitários em 130054.IGoSqG1F e Clippy em 130103.WDpJXAkT passaram.
